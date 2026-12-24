//! System layer — ported from Nile V4.

use std::collections::HashSet;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::ProcessStatus::{
    EmptyWorkingSet, GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, SetPriorityClass, HIGH_PRIORITY_CLASS,
    NORMAL_PRIORITY_CLASS, PROCESS_QUERY_INFORMATION, PROCESS_SET_INFORMATION, PROCESS_SET_QUOTA,
    PROCESS_SUSPEND_RESUME,
};

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const ROBLOX_NAMES: [&str; 3] = [
    "robloxplayerbeta.exe",
    "robloxplayerlauncher.exe",
    "robloxstudiobeta.exe",
];

const RAM_PROTECTED: [&str; 27] = [
    "system",
    "system idle process",
    "registry",
    "memory compression",
    "secure system",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "services.exe",
    "lsass.exe",
    "svchost.exe",
    "fontdrvhost.exe",
    "dwm.exe",
    "explorer.exe",
    "sihost.exe",
    "taskhostw.exe",
    "ctfmon.exe",
    "audiodg.exe",
    "searchhost.exe",
    "startmenuexperiencehost.exe",
    "shellexperiencehost.exe",
    "runtimebroker.exe",
    "securityhealthservice.exe",
    "securityhealthsystray.exe",
    "niletools.exe",
    "python.exe",
    "pythonw.exe",
];

const BACKGROUND_PAUSE: [&str; 6] = [
    "spotify.exe",
    "slack.exe",
    "teams.exe",
    "ms-teams.exe",
    "whatsapp.exe",
    "telegram.exe",
];

pub fn processes() -> Vec<(String, u32)> {
    let mut out = Vec::new();
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE || snapshot.is_null() {
            return out;
        }

        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;

        if Process32FirstW(snapshot, &mut entry) != 0 {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                out.push((name, entry.th32ProcessID));

                if Process32NextW(snapshot, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snapshot);
    }
    out
}

pub fn name_for_pid(pid: u32) -> Option<String> {
    processes()
        .into_iter()
        .find(|(_, candidate)| *candidate == pid)
        .map(|(name, _)| name)
}

pub fn is_protected_name(lower: &str) -> bool {
    RAM_PROTECTED.contains(&lower)
}

pub fn roblox_pids() -> Vec<u32> {
    let mut pids: Vec<u32> = processes()
        .into_iter()
        .filter(|(name, _)| ROBLOX_NAMES.contains(&name.to_ascii_lowercase().as_str()))
        .map(|(_, pid)| pid)
        .collect();
    pids.sort_unstable();
    pids.dedup();
    pids
}

fn open(pid: u32, access: u32) -> HANDLE {
    unsafe { OpenProcess(access, 0, pid) }
}

fn close(handle: HANDLE) {
    if !handle.is_null() {
        unsafe {
            CloseHandle(handle);
        }
    }
}

pub fn set_roblox_priority(class: u32) -> u32 {
    let mut changed = 0;
    for pid in roblox_pids() {
        let handle = open(pid, PROCESS_SET_INFORMATION | PROCESS_QUERY_INFORMATION);
        if !handle.is_null() {
            unsafe {
                if SetPriorityClass(handle, class) != 0 {
                    changed += 1;
                }
            }
            close(handle);
        }
    }
    changed
}

pub fn high_priority() -> u32 {
    HIGH_PRIORITY_CLASS
}

pub fn normal_priority() -> u32 {
    NORMAL_PRIORITY_CLASS
}

#[derive(Clone, Copy, Default)]
pub struct Memory {
    pub total: u64,
    pub available: u64,
    pub used: u64,
    pub load: u32,
}

pub fn memory() -> Memory {
    let mut m = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    if unsafe { GlobalMemoryStatusEx(&mut m) } == 0 {
        return Memory::default();
    }
    let total = m.ullTotalPhys;
    let available = m.ullAvailPhys;
    Memory {
        total,
        available,
        used: total.saturating_sub(available),
        load: m.dwMemoryLoad,
    }
}

pub fn foreground_pid() -> u32 {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return 0;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        pid
    }
}

fn working_set(handle: HANDLE) -> Option<usize> {
    let mut counters: PROCESS_MEMORY_COUNTERS = unsafe { std::mem::zeroed() };
    counters.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    let ok = unsafe { GetProcessMemoryInfo(handle, &mut counters, counters.cb) };
    if ok == 0 {
        None
    } else {
        Some(counters.WorkingSetSize)
    }
}

pub fn trim_background() -> (u64, u32) {
    let foreground = foreground_pid();
    let me = unsafe { GetCurrentProcessId() };
    let roblox: HashSet<u32> = roblox_pids().into_iter().collect();

    let mut freed = 0u64;
    let mut touched = 0u32;

    for (name, pid) in processes() {
        let lower = name.to_ascii_lowercase();
        if pid == 0
            || roblox.contains(&pid)
            || pid == foreground
            || pid == me
            || RAM_PROTECTED.contains(&lower.as_str())
        {
            continue;
        }

        if lower.ends_with(".exe") && lower.starts_with("conhost") {
            continue;
        }

        let handle = open(pid, PROCESS_SET_QUOTA | PROCESS_QUERY_INFORMATION);
        if handle.is_null() {
            continue;
        }
        let before = working_set(handle);
        if unsafe { EmptyWorkingSet(handle) } != 0 {
            if let (Some(before), Some(after)) = (before, working_set(handle)) {
                let delta = before.saturating_sub(after);
                if delta > 0 {
                    freed += delta as u64;
                    touched += 1;
                }
            }
        }
        close(handle);
    }

    (freed, touched)
}

type ProcessFn = unsafe extern "system" fn(HANDLE) -> i32;

fn ntdll_fn(name: &[u8]) -> Option<ProcessFn> {
    let wide: Vec<u16> = OsStr::new("ntdll.dll")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let module = GetModuleHandleW(wide.as_ptr());
        if module.is_null() {
            return None;
        }
        let proc = GetProcAddress(module, name.as_ptr());
        proc.map(|f| std::mem::transmute::<_, ProcessFn>(f))
    }
}

fn suspend_fn() -> Option<ProcessFn> {
    static FN: OnceLock<Option<ProcessFn>> = OnceLock::new();
    *FN.get_or_init(|| ntdll_fn(b"NtSuspendProcess\0"))
}

fn resume_fn() -> Option<ProcessFn> {
    static FN: OnceLock<Option<ProcessFn>> = OnceLock::new();
    *FN.get_or_init(|| ntdll_fn(b"NtResumeProcess\0"))
}

fn nt_process(func: Option<ProcessFn>, pid: u32) -> bool {
    let Some(func) = func else { return false };
    let handle = open(pid, PROCESS_SUSPEND_RESUME | PROCESS_QUERY_INFORMATION);
    if handle.is_null() {
        return false;
    }
    let status = unsafe { func(handle) };
    close(handle);
    status == 0
}

pub fn suspend(pid: u32) -> bool {
    nt_process(suspend_fn(), pid)
}

pub fn resume(pid: u32) -> bool {
    nt_process(resume_fn(), pid)
}

pub fn pause_idle_apps(already: &HashSet<u32>) -> Vec<u32> {
    let foreground = foreground_pid();
    let mut paused = Vec::new();
    for (name, pid) in processes() {
        let lower = name.to_ascii_lowercase();
        if !BACKGROUND_PAUSE.contains(&lower.as_str())
            || pid == foreground
            || pid == 0
            || already.contains(&pid)
        {
            continue;
        }
        if suspend(pid) {
            paused.push(pid);
        }
    }
    paused
}

fn safe_delete_old(root: &Path, older_than: std::time::Duration) -> u64 {
    let mut removed = 0u64;
    let Ok(entries) = std::fs::read_dir(root) else {
        return 0;
    };

    let mut stack = vec![entries];

    while let Some(entries) = stack.pop() {
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else { continue };
            let path = entry.path();
            if meta.is_dir() {
                let is_link = std::fs::symlink_metadata(&path)
                    .map(|m| m.file_type().is_symlink())
                    .unwrap_or(true);
                if !is_link {
                    if let Ok(child) = std::fs::read_dir(&path) {
                        stack.push(child);
                    }
                }
                continue;
            }

            let stale = meta
                .modified()
                .ok()
                .and_then(|t| t.elapsed().ok())
                .map(|age| age >= older_than)
                .unwrap_or(true);
            if !stale {
                continue;
            }
            let size = meta.len();
            if std::fs::remove_file(&path).is_ok() {
                removed += size;
            }
        }
    }
    removed
}

pub fn clean_temp_files() -> u64 {
    let env = |key: &str| std::env::var(key).ok().filter(|v| !v.is_empty());
    let local = env("LOCALAPPDATA").unwrap_or_default();
    let windir = env("WINDIR").unwrap_or_else(|| r"C:\Windows".to_string());
    let join = |a: &str, b: &str| format!("{a}\\{b}");

    let mut roots: Vec<String> = vec![
        env("TEMP").unwrap_or_default(),
        env("TMP").unwrap_or_default(),
        join(&local, "Temp"),
        join(&windir, "Temp"),
        join(&local, r"Roblox\logs"),
        join(&local, r"Roblox\logs\Player"),
        join(&local, r"Roblox\logs\RobloxPlayerBeta"),
        join(&local, "D3DSCache"),
        join(&local, r"NVIDIA\DXCache"),
        join(&local, r"NVIDIA\GLCache"),
        join(&local, r"AMD\DxCache"),
        join(&local, r"Microsoft\Windows\INetCache"),
        join(&local, r"Microsoft\Windows\WER\ReportArchive"),
        join(&local, r"Microsoft\Windows\WER\ReportQueue"),
    ];
    roots.retain(|r| !r.is_empty());

    let cutoff = std::time::Duration::from_secs(3600);
    let mut removed = 0u64;
    let mut seen: HashSet<String> = HashSet::new();

    for root in roots {
        let path = PathBuf::from(&root);
        if !path.is_dir() {
            continue;
        }
        let key = root.to_ascii_lowercase();
        if !seen.insert(key) {
            continue;
        }
        removed += safe_delete_old(&path, cutoff);
    }

    removed
}

/// Newest `Versions\\<hash>` folder that contains a Roblox player executable.
pub fn roblox_version_dir() -> Option<PathBuf> {
    let local = std::env::var("LOCALAPPDATA").ok()?;
    let versions = Path::new(&local).join("Roblox").join("Versions");
    if !versions.is_dir() {
        return None;
    }

    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for entry in std::fs::read_dir(&versions).ok()?.flatten() {
        let dir = entry.path();
        let exe = dir.join("RobloxPlayerBeta.exe");
        if !exe.is_file() {
            continue;
        }
        let modified = std::fs::metadata(&exe)
            .and_then(|m| m.modified())
            .unwrap_or(std::time::UNIX_EPOCH);
        if best.as_ref().map(|(t, _)| modified > *t).unwrap_or(true) {
            best = Some((modified, dir));
        }
    }
    best.map(|(_, dir)| dir)
}

pub fn client_settings_path(create: bool) -> Option<PathBuf> {
    let folder = roblox_version_dir()?.join("ClientSettings");
    if create {
        let _ = std::fs::create_dir_all(&folder);
    }
    Some(folder.join("ClientAppSettings.json"))
}

/// The FastFlag preset from Nile V4.
fn fflag_preset() -> serde_json::Value {
    serde_json::json!({
        "DFIntTaskSchedulerTargetFps": 240,
        "DFFlagTextureQualityOverrideEnabled": true,
        "DFIntTextureQualityOverride": 0,
        "FIntDebugForceMSAASamples": 0,
        "FIntFRMMinGrassDistance": 0,
        "FIntFRMMaxGrassDistance": 0,
        "FIntRenderGrassDetailStrands": 0,
        "FFlagDebugDisableOTAMaterialTexture": true,
        "FIntDebugTextureManagerSkipMips": -1,
        "FFlagDebugSkyGray": true,
        "FFlagDisablePostFx": true,
        "FIntRenderShadowIntensity": 0,
        "DFIntDebugFRMQualityLevelOverride": 1,
        "DFIntDebugRestrictGCDistance": 1,
        "FIntTerrainArraySliceSize": 4,
        "FFlagFastGPULightCulling3": true,
        "FFlagDebugForceFSMCPULightCulling": true,
        "DFIntMaxFrameBufferSize": 4,
        "FIntRenderShadowmapBias": 75,
        "FIntRenderGrassHeightScaler": 0,
        "FIntCameraMaxZoomDistance": 16384,
        "FIntRobloxGuiBlurIntensity": 0,
        "FIntRomarkStartWithGraphicQualityLevel": 1,
        "FFlagFixGraphicsQuality": true,
        "FFlagCommitToGraphicsQualityFix": true,
        "DFFlagDisableDPIScale": true
    })
}

/// Resolve the FPS cap index (0..3) to a target FPS value.
pub fn fps_cap_value(cap: i64) -> i64 {
    match cap {
        0 => 60,
        1 => 144,
        2 => 240,
        3 => 9999,
        _ => 240,
    }
}

/// Build the FastFlag preset for the given options.
pub fn fflag_preset_opts(cap: i64, low_gfx: bool) -> serde_json::Value {
    let mut merged = serde_json::Map::new();
    merged.insert("DFIntTaskSchedulerTargetFps".to_string(), serde_json::json!(fps_cap_value(cap)));
    if low_gfx {
        if let serde_json::Value::Object(preset) = fflag_preset() {
            for (k, v) in preset {
                if k != "DFIntTaskSchedulerTargetFps" {
                    merged.insert(k, v);
                }
            }
        }
    }
    serde_json::Value::Object(merged)
}

/// Write the preset into the user's `ClientAppSettings.json`, keeping any
/// existing custom flags and backing the file up first.
pub fn apply_fflags(close_if_running: bool, opts: &serde_json::Value) -> (bool, String, Option<String>) {
    let running = !roblox_pids().is_empty();
    if running && !close_if_running {
        return (
            false,
            "Roblox is running. Restart Roblox before applying FastFlags.".to_string(),
            None,
        );
    }
    if running {
        for name in ["RobloxPlayerBeta.exe", "RobloxPlayerLauncher.exe"] {
            let _ = std::process::Command::new("taskkill")
                .args(["/IM", name, "/F"])
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .creation_flags(CREATE_NO_WINDOW)
                .status();
        }
        std::thread::sleep(std::time::Duration::from_millis(800));
    }

    let Some(path) = client_settings_path(true) else {
        return (
            false,
            "Roblox desktop player installation was not found.".to_string(),
            None,
        );
    };
    let shown = path.display().to_string();

    let mut merged = serde_json::Map::new();
    if path.is_file() {
        let backup = PathBuf::from(format!("{shown}.astra-backup"));
        let _ = std::fs::copy(&path, &backup);
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Ok(serde_json::Value::Object(existing)) =
                serde_json::from_str::<serde_json::Value>(&text)
            {
                merged = existing;
            }
        }
    }

    let cap = opts.get("cap").and_then(|v| v.as_i64()).unwrap_or(3);
    let low_gfx = opts.get("low_gfx").and_then(|v| v.as_bool()).unwrap_or(false);
    if let serde_json::Value::Object(preset) = fflag_preset_opts(cap, low_gfx) {
        for (k, v) in preset {
            merged.insert(k, v);
        }
    }

    let body = serde_json::to_string_pretty(&serde_json::Value::Object(merged))
        .unwrap_or_else(|_| "{}".to_string());
    let tmp = PathBuf::from(format!("{shown}.tmp"));
    let write = std::fs::write(&tmp, body).and_then(|_| std::fs::rename(&tmp, &path));
    match write {
        Ok(()) => (
            true,
            "Performance FastFlags applied. Reopen Roblox to use them.".to_string(),
            Some(shown),
        ),
        Err(e) => (false, format!("FastFlags failed: {e}"), Some(shown)),
    }
}

/// Open the ClientSettings folder in Explorer.
pub fn open_client_settings() -> bool {
    let Some(path) = client_settings_path(true) else {
        return false;
    };
    let Some(dir) = path.parent() else {
        return false;
    };
    std::process::Command::new("explorer.exe")
        .arg(dir)
        .spawn()
        .is_ok()
}

pub fn megabytes(bytes: u64) -> f64 {
    bytes as f64 / 1024.0 / 1024.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_reads_plausible_values() {
        let m = memory();
        assert!(m.total > 0, "GlobalMemoryStatusEx should report RAM");
        assert!(m.available <= m.total);
        assert!(m.load <= 100);
    }
}
