//! Processes, memory and the Roblox install on macOS.

use std::collections::HashSet;
use std::ffi::{c_void, CString};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// macOS and desktop processes the user would not want paused or ended.
const PROTECTED: [&str; 14] = [
    "loginwindow", "windowserver", "finder", "dock", "systemuiserver", "controlcenter",
    "notificationcenter", "windowmanager", "launchd", "cfprefsd", "distnoted", "tccd", "pboard",
    "coreaudiod",
];

pub const ROBLOX_NAMES: [&str; 2] = ["robloxplayer", "robloxstudio"];

/// Chat and music apps Game Mode pauses, the same set as on Windows.
const BACKGROUND_PAUSE: [&str; 6] =
    ["spotify", "slack", "msteams", "microsoft teams", "whatsapp", "telegram"];

pub fn sysctl_string(name: &str) -> Option<String> {
    let name = CString::new(name).ok()?;
    let mut buffer = [0u8; 128];
    let mut size = buffer.len();
    let status = unsafe {
        libc::sysctlbyname(name.as_ptr(), buffer.as_mut_ptr().cast(), &mut size, std::ptr::null_mut(), 0)
    };
    (status == 0).then(|| {
        String::from_utf8_lossy(&buffer[..size]).trim_end_matches('\0').to_string()
    })
}

fn pid_info<T>(pid: u32, flavor: i32) -> Option<T> {
    unsafe {
        let mut info: T = std::mem::zeroed();
        let size = std::mem::size_of::<T>() as i32;
        let read = libc::proc_pidinfo(pid as i32, flavor, 0, (&mut info as *mut T).cast(), size);
        (read == size).then_some(info)
    }
}

pub fn name_for_pid(pid: u32) -> Option<String> {
    let mut buffer = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    let len = unsafe {
        libc::proc_pidpath(pid as i32, buffer.as_mut_ptr().cast::<c_void>(), buffer.len() as u32)
    };
    if len <= 0 {
        return None;
    }
    let path = String::from_utf8_lossy(&buffer[..len as usize]).into_owned();
    Path::new(&path).file_name().map(|name| name.to_string_lossy().into_owned())
}

/// The current user's processes as `(name, pid)`.
pub fn processes() -> Vec<(String, u32)> {
    let me = unsafe { libc::getuid() };
    let mut pids = vec![0i32; 8192];
    let count = unsafe {
        libc::proc_listallpids(pids.as_mut_ptr().cast(), (pids.len() * std::mem::size_of::<i32>()) as i32)
    };
    pids.truncate(count.max(0) as usize);
    pids.into_iter()
        .filter(|pid| *pid > 1)
        .filter(|pid| {
            pid_info::<libc::proc_bsdinfo>(*pid as u32, libc::PROC_PIDTBSDINFO)
                .is_some_and(|info| info.pbi_uid == me)
        })
        .filter_map(|pid| Some((name_for_pid(pid as u32)?, pid as u32)))
        .collect()
}

pub fn resident_bytes(pid: u32) -> u64 {
    pid_info::<libc::proc_taskinfo>(pid, libc::PROC_PIDTASKINFO)
        .map(|info| info.pti_resident_size)
        .unwrap_or(0)
}

pub fn is_protected_name(lower: &str) -> bool {
    PROTECTED.contains(&lower)
}

pub fn roblox_pids() -> Vec<u32> {
    processes()
        .into_iter()
        .filter(|(name, _)| ROBLOX_NAMES.contains(&name.to_ascii_lowercase().as_str()))
        .map(|(_, pid)| pid)
        .collect()
}

/// Close the Roblox player. Studio is left alone: it may hold unsaved work.
pub fn close_roblox() {
    for (name, pid) in processes() {
        if name.eq_ignore_ascii_case("robloxplayer") {
            signal(pid, libc::SIGTERM);
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct Memory {
    pub total: u64,
    pub available: u64,
    pub used: u64,
    pub load: u32,
}

pub fn memory() -> Memory {
    let mut total = 0u64;
    let mut size = std::mem::size_of::<u64>();
    let mut stats: libc::vm_statistics64 = unsafe { std::mem::zeroed() };
    let mut count = (std::mem::size_of::<libc::vm_statistics64>() / 4) as u32;
    #[allow(deprecated)] // libc points at another crate for the same symbol
    let ok = unsafe {
        libc::sysctlbyname(
            c"hw.memsize".as_ptr(),
            (&mut total as *mut u64).cast(),
            &mut size,
            std::ptr::null_mut(),
            0,
        ) == 0
            && libc::host_statistics64(
                libc::mach_host_self(),
                libc::HOST_VM_INFO64,
                (&mut stats as *mut libc::vm_statistics64).cast(),
                &mut count,
            ) == 0
    };
    if !ok || total == 0 {
        return Memory::default();
    }
    // The same three parts Activity Monitor adds up as "Memory Used".
    let pages = stats.active_count as u64 + stats.wire_count as u64 + stats.compressor_page_count as u64;
    let used = (pages * unsafe { libc::sysconf(libc::_SC_PAGESIZE) } as u64).min(total);
    Memory { total, available: total - used, used, load: (used * 100 / total) as u32 }
}

/// macOS manages memory itself and offers no way to trim another app.
pub fn trim_background() -> (u64, u32) {
    (0, 0)
}

pub fn signal(pid: u32, signal: i32) -> bool {
    pid > 1 && unsafe { libc::kill(pid as i32, signal) } == 0
}

pub fn suspend(pid: u32) -> bool {
    signal(pid, libc::SIGSTOP)
}

pub fn resume(pid: u32) -> bool {
    signal(pid, libc::SIGCONT)
}

fn foreground_pid() -> u32 {
    use objc2::{class, msg_send, rc::Retained, runtime::AnyObject};
    unsafe {
        let workspace: Option<Retained<AnyObject>> = msg_send![class!(NSWorkspace), sharedWorkspace];
        let Some(workspace) = workspace else { return 0 };
        let app: Option<Retained<AnyObject>> = msg_send![&*workspace, frontmostApplication];
        let Some(app) = app else { return 0 };
        let pid: i32 = msg_send![&*app, processIdentifier];
        pid.max(0) as u32
    }
}

pub fn pause_idle_apps(already: &HashSet<u32>) -> Vec<u32> {
    let foreground = foreground_pid();
    processes()
        .into_iter()
        .filter(|(name, pid)| {
            BACKGROUND_PAUSE.contains(&name.to_ascii_lowercase().as_str())
                && *pid != foreground
                && !already.contains(pid)
        })
        .map(|(_, pid)| pid)
        .filter(|pid| suspend(*pid))
        .collect()
}

/// Delete files under `root` older than `age`, without following links.
fn delete_old(root: &Path, age: Duration) -> u64 {
    let mut removed = 0;
    let Ok(entries) = std::fs::read_dir(root) else { return 0 };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else { continue };
        if meta.is_dir() {
            removed += delete_old(&path, age);
        } else if meta.is_file()
            && meta.modified().ok().and_then(|t| t.elapsed().ok()).is_some_and(|old| old >= age)
            && std::fs::remove_file(&path).is_ok()
        {
            removed += meta.len();
        }
    }
    removed
}

/// Only Roblox's own logs and caches. The shared temp folder is left alone,
/// because other running apps keep live files there.
pub fn clean_temp_files() -> u64 {
    let library = crate::paths::home_dir().join("Library");
    ["Logs/Roblox", "Caches/com.roblox.RobloxPlayer", "Caches/com.roblox.RobloxStudio"]
        .iter()
        .map(|dir| delete_old(&library.join(dir), Duration::from_secs(3600)))
        .sum()
}

/// The folder inside `Roblox.app` that holds the player.
pub fn roblox_version_dir() -> Option<PathBuf> {
    [PathBuf::from("/Applications"), crate::paths::home_dir().join("Applications")]
        .into_iter()
        .map(|apps| apps.join("Roblox.app/Contents/MacOS"))
        .find(|dir| dir.join("RobloxPlayer").is_file())
}

pub fn client_settings_path(create: bool) -> Option<PathBuf> {
    let folder = roblox_version_dir()?.join("ClientSettings");
    if create {
        let _ = std::fs::create_dir_all(&folder);
    }
    Some(folder.join("ClientAppSettings.json"))
}

pub fn open_client_settings() -> bool {
    client_settings_path(true)
        .and_then(|path| path.parent().map(Path::to_path_buf))
        .is_some_and(|dir| open_folder(&dir))
}

pub fn open_folder(dir: &Path) -> bool {
    std::process::Command::new("/usr/bin/open")
        .arg(dir)
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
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
        assert!(m.total > 1 << 30);
        assert!(m.used > 0 && m.available <= m.total && m.load <= 100);
    }

    #[test]
    fn a_child_process_can_be_paused_and_resumed() {
        let mut child = std::process::Command::new("/bin/sleep").arg("30").spawn().unwrap();
        let pid = child.id();
        assert!(processes().contains(&("sleep".to_string(), pid)));
        assert!(suspend(pid) && resume(pid));
        child.kill().unwrap();
        child.wait().unwrap();
    }

    #[test]
    fn cleanup_keeps_recent_files_and_link_targets() {
        let root = std::env::temp_dir().join(format!("astra-clean-{}", std::process::id()));
        let outside = root.with_extension("outside");
        std::fs::create_dir_all(root.join("logs")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(root.join("logs/new.log"), "new").unwrap();
        std::fs::write(outside.join("keep"), "keep").unwrap();
        std::os::unix::fs::symlink(&outside, root.join("link")).unwrap();

        assert_eq!(delete_old(&root, Duration::from_secs(3600)), 0);
        assert!(root.join("logs/new.log").exists());
        assert_eq!(delete_old(&root, Duration::ZERO), 3);
        assert!(outside.join("keep").exists());

        std::fs::remove_dir_all(&root).unwrap();
        std::fs::remove_dir_all(&outside).unwrap();
    }
}
