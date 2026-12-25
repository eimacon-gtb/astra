//! Tweaks tab backend: the Windows tweak set, toggles, and Game Mode.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use serde_json::{json, Value};

use crate::powershell;
use crate::system;

#[derive(Clone, Default)]
pub struct Cleanup {
    pub trimmed: u64,
    pub processes: u32,
    pub available_before: u64,
    pub available_after: u64,
    pub paused: u32,
    pub source: &'static str,
}

static ENABLED: AtomicBool = AtomicBool::new(false);
static STOP: AtomicBool = AtomicBool::new(true);
static WORKER: AtomicBool = AtomicBool::new(false);

fn suspended() -> &'static Mutex<HashSet<u32>> {
    static SUSPENDED: OnceLock<Mutex<HashSet<u32>>> = OnceLock::new();
    SUSPENDED.get_or_init(|| Mutex::new(HashSet::new()))
}

fn last_cleanup() -> &'static Mutex<Option<Cleanup>> {
    static LAST: OnceLock<Mutex<Option<Cleanup>>> = OnceLock::new();
    LAST.get_or_init(|| Mutex::new(None))
}

fn record(cleanup: Cleanup) {
    *last_cleanup().lock().unwrap() = Some(cleanup);
}

pub fn game_mode_enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

pub fn cleanup_fields() -> Value {
    let last = last_cleanup().lock().unwrap().clone().unwrap_or_default();
    json!({
        "last_trimmed": last.trimmed,
        "last_processes": last.processes,
        "last_available_delta": last.available_after as i64 - last.available_before as i64,
        "last_source": if last.source.is_empty() { Value::Null } else { json!(last.source) },
        "last_paused": last.paused,
    })
}

fn maintain(source: &'static str) -> Cleanup {
    let before = system::memory();
    system::set_roblox_priority(system::high_priority());

    let (trimmed, processes) = system::trim_background();

    let already = suspended().lock().unwrap().clone();
    let newly = system::pause_idle_apps(&already);
    {
        let mut guard = suspended().lock().unwrap();
        for pid in &newly {
            guard.insert(*pid);
        }
    }

    let after = system::memory();
    let cleanup = Cleanup {
        trimmed,
        processes,
        available_before: before.available,
        available_after: after.available,
        paused: newly.len() as u32,
        source,
    };
    record(cleanup.clone());
    cleanup
}

pub fn resume_paused() -> u32 {
    let pids: Vec<u32> = suspended().lock().unwrap().drain().collect();
    let mut resumed = 0;
    for pid in pids {
        if system::resume(pid) {
            resumed += 1;
        }
    }
    resumed
}

fn worker() {
    let mut tick = 0u32;
    loop {
        for _ in 0..25 {
            if STOP.load(Ordering::Relaxed) {
                WORKER.store(false, Ordering::Relaxed);
                return;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        if STOP.load(Ordering::Relaxed) || !game_mode_enabled() {
            WORKER.store(false, Ordering::Relaxed);
            return;
        }

        maintain("Game Mode");
        tick += 1;
        if tick % 12 == 0 {
            system::clean_temp_files();
        }
    }
}

fn persist(config: &Mutex<Value>, enabled: bool, selected: &[String]) {
    let Ok(mut guard) = config.lock() else { return };
    let chosen = if selected.is_empty() {
        guard["tweaks"]["selected"].clone()
    } else {
        json!(selected)
    };
    if !guard["tweaks"].is_object() {
        guard["tweaks"] = json!({});
    }
    guard["tweaks"]["game_mode"] = json!(enabled);
    guard["tweaks"]["selected"] = chosen;
    let _ = crate::config::save(&guard);
}

pub fn set_game_mode(enabled: bool, selected: &[String], config: &Mutex<Value>) -> Value {
    if enabled {
        ENABLED.store(true, Ordering::Relaxed);
        STOP.store(false, Ordering::Relaxed);

        let cleanup = maintain("Game Mode");

        if !WORKER.swap(true, Ordering::Relaxed) {
            std::thread::Builder::new()
                .name("astra-game-mode".into())
                .spawn(worker)
                .ok();
        }

        persist(config, true, selected);

        // Apply every tweak that needs no administrator rights, on a background
        // thread so the UI stays responsive and no UAC prompt appears.
        std::thread::Builder::new()
            .name("astra-game-tweaks".into())
            .spawn(|| {
                let r = apply_auto_tweaks();
                if r.get("ok").and_then(|v| v.as_bool()) == Some(false) {
                    eprintln!(
                        "[Astra] Game Mode tweaks: {}",
                        r.get("message").and_then(|v| v.as_str()).unwrap_or("failed")
                    );
                }
            })
            .ok();

        let delta = cleanup.available_after as i64 - cleanup.available_before as i64;
        let sign = if delta >= 0 { "+" } else { "-" };
        return json!({
            "ok": true,
            "enabled": true,
            "message": format!(
                "Game Mode enabled. Roblox priority set to HIGH; trimmed {:.1} MB from {} background process(es); paused {} app(s). Available RAM: {:.0} -> {:.0} MB ({}{:.1} MB).",
                system::megabytes(cleanup.trimmed),
                cleanup.processes,
                cleanup.paused,
                system::megabytes(cleanup.available_before),
                system::megabytes(cleanup.available_after),
                sign,
                delta.unsigned_abs() as f64 / 1024.0 / 1024.0
            ),
        });
    }

    ENABLED.store(false, Ordering::Relaxed);
    STOP.store(true, Ordering::Relaxed);
    system::set_roblox_priority(system::normal_priority());
    resume_paused();

    persist(config, false, selected);

    json!({
        "ok": true,
        "enabled": false,
        "message": "Game Mode disabled. Background apps resumed."
    })
}

pub fn shutdown() {
    STOP.store(true, Ordering::Relaxed);
    if game_mode_enabled() {
        ENABLED.store(false, Ordering::Relaxed);
        system::set_roblox_priority(system::normal_priority());
        resume_paused();
    }
}

pub fn clean_background_ram() -> Value {
    let before = system::memory();
    let (trimmed, processes) = system::trim_background();
    let after = system::memory();
    let delta = after.available as i64 - before.available as i64;

    record(Cleanup {
        trimmed,
        processes,
        available_before: before.available,
        available_after: after.available,
        paused: 0,
        source: "RAM Cleaner",
    });

    let sign = if delta >= 0 { "+" } else { "-" };
    let message = if trimmed > 0 {
        format!(
            "RAM cleaner trimmed {:.1} MB from {} background process(es). Available RAM: {:.0} -> {:.0} MB ({}{:.1} MB).",
            system::megabytes(trimmed),
            processes,
            system::megabytes(before.available),
            system::megabytes(after.available),
            sign,
            delta.unsigned_abs() as f64 / 1024.0 / 1024.0
        )
    } else {
        format!(
            "No measurable background working-set memory was trimmed. Available RAM: {:.0} MB.",
            system::megabytes(after.available)
        )
    };

    json!({
        "ok": true,
        "bytes": trimmed,
        "available_before": before.available,
        "available_after": after.available,
        "message": message,
    })
}

pub fn clean_temp_files() -> Value {
    let removed = system::clean_temp_files();
    json!({
        "ok": true,
        "bytes": removed,
        "message": if removed > 0 {
            format!("Temp cleanup cleared {:.2} MB of storage.", system::megabytes(removed))
        } else {
            "Temp cleanup found nothing stale to remove.".to_string()
        },
    })
}

// ---------------------------------------------------------------------------
// Tweak set
// ---------------------------------------------------------------------------

pub const TWEAK_KEYS: [&str; 14] = [
    "game_mode",
    "game_dvr",
    "mmcss",
    "network",
    "power",
    "hags",
    "power_throttle",
    "foreground",
    "mouse_accel",
    "gamebar_tips",
    "fullscreen_opt",
    "background_apps",
    "gpu_preference",
    "xbox_services",
];

/// Tweaks that work without administrator rights (HKCU values and the power plan).
/// Game Mode applies all of these automatically.
pub const AUTO_KEYS: [&str; 8] = [
    "game_mode",
    "game_dvr",
    "mouse_accel",
    "gamebar_tips",
    "fullscreen_opt",
    "background_apps",
    "gpu_preference",
    "power",
];

/// Tweaks that need administrator rights (HKLM values and services).
/// These are manual toggles in the Tweaks tab.
pub const ADMIN_KEYS: [&str; 6] = [
    "mmcss",
    "network",
    "hags",
    "power_throttle",
    "foreground",
    "xbox_services",
];

/// Registry/service commands for one tweak key, copied from `_apply_tweak_set`.
fn commands_for(key: &str) -> &'static [&'static str] {
    match key {
        "game_mode" => &[
            r#"New-Item -Path "HKCU:\Software\Microsoft\GameBar" -Force | Out-Null"#,
            r#"Set-ItemProperty -Path "HKCU:\Software\Microsoft\GameBar" -Name "AllowAutoGameMode" -Type DWord -Value 1"#,
            r#"Set-ItemProperty -Path "HKCU:\Software\Microsoft\GameBar" -Name "AutoGameModeEnabled" -Type DWord -Value 1"#,
        ],
        "game_dvr" => &[
            r#"New-Item -Path "HKCU:\System\GameConfigStore" -Force | Out-Null"#,
            r#"Set-ItemProperty -Path "HKCU:\System\GameConfigStore" -Name "GameDVR_Enabled" -Type DWord -Value 0"#,
            r#"New-Item -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\GameDVR" -Force | Out-Null"#,
            r#"Set-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\GameDVR" -Name "AppCaptureEnabled" -Type DWord -Value 0"#,
        ],
        "mmcss" => &[
            r#"New-Item -Path "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games" -Force | Out-Null"#,
            r#"Set-ItemProperty -Path "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games" -Name "Scheduling Category" -Type String -Value "High""#,
            r#"Set-ItemProperty -Path "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games" -Name "SFIO Priority" -Type String -Value "High""#,
            r#"Set-ItemProperty -Path "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games" -Name "Priority" -Type DWord -Value 6"#,
            r#"Set-ItemProperty -Path "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games" -Name "GPU Priority" -Type DWord -Value 8"#,
        ],
        "network" => &[
            r#"New-Item -Path "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile" -Force | Out-Null"#,
            r#"Set-ItemProperty -Path "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile" -Name "NetworkThrottlingIndex" -Type DWord -Value 4294967295"#,
            r#"Set-ItemProperty -Path "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile" -Name "SystemResponsiveness" -Type DWord -Value 0"#,
        ],
        "power" => &["powercfg /setactive SCHEME_MIN"],
        "hags" => &[
            r#"New-Item -Path "HKLM:\SYSTEM\CurrentControlSet\Control\GraphicsDrivers" -Force | Out-Null"#,
            r#"Set-ItemProperty -Path "HKLM:\SYSTEM\CurrentControlSet\Control\GraphicsDrivers" -Name "HwSchMode" -Type DWord -Value 2"#,
        ],
        "power_throttle" => &[
            r#"New-Item -Path "HKLM:\SYSTEM\CurrentControlSet\Control\Power\PowerThrottling" -Force | Out-Null"#,
            r#"Set-ItemProperty -Path "HKLM:\SYSTEM\CurrentControlSet\Control\Power\PowerThrottling" -Name "PowerThrottlingOff" -Type DWord -Value 1"#,
        ],
        "foreground" => &[
            r#"Set-ItemProperty -Path "HKLM:\SYSTEM\CurrentControlSet\Control\PriorityControl" -Name "Win32PrioritySeparation" -Type DWord -Value 38"#,
        ],
        "mouse_accel" => &[
            r#"Set-ItemProperty -Path "HKCU:\Control Panel\Mouse" -Name "MouseSpeed" -Type String -Value "0""#,
            r#"Set-ItemProperty -Path "HKCU:\Control Panel\Mouse" -Name "MouseThreshold1" -Type String -Value "0""#,
            r#"Set-ItemProperty -Path "HKCU:\Control Panel\Mouse" -Name "MouseThreshold2" -Type String -Value "0""#,
        ],
        "gamebar_tips" => &[
            r#"New-Item -Path "HKCU:\Software\Microsoft\GameBar" -Force | Out-Null"#,
            r#"Set-ItemProperty -Path "HKCU:\Software\Microsoft\GameBar" -Name "ShowStartupPanel" -Type DWord -Value 0"#,
            r#"Set-ItemProperty -Path "HKCU:\Software\Microsoft\GameBar" -Name "UseNexusForGameBarEnabled" -Type DWord -Value 0"#,
        ],
        "fullscreen_opt" => &[
            r#"New-Item -Path "HKCU:\Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers" -Force | Out-Null"#,
            r#"$rbx = Get-ChildItem "$env:LOCALAPPDATA\Roblox\Versions" -Directory -ErrorAction SilentlyContinue | ForEach-Object { Join-Path $_.FullName "RobloxPlayerBeta.exe" } | Where-Object { Test-Path $_ } | Select-Object -Last 1"#,
            r#"if ($rbx) { Set-ItemProperty -Path "HKCU:\Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers" -Name $rbx -Value "~ DISABLEDXMAXIMIZEDWINDOWEDMODE" -Type String }"#,
        ],
        "background_apps" => &[
            r#"New-Item -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications" -Force | Out-Null"#,
            r#"Set-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications" -Name "GlobalUserDisabled" -Type DWord -Value 1"#,
        ],
        "gpu_preference" => &[
            r#"New-Item -Path "HKCU:\Software\Microsoft\DirectX\UserGpuPreferences" -Force | Out-Null"#,
            r#"$rbx = Get-ChildItem "$env:LOCALAPPDATA\Roblox\Versions" -Directory -ErrorAction SilentlyContinue | ForEach-Object { Join-Path $_.FullName "RobloxPlayerBeta.exe" } | Where-Object { Test-Path $_ } | Select-Object -Last 1"#,
            r#"if ($rbx) { Set-ItemProperty -Path "HKCU:\Software\Microsoft\DirectX\UserGpuPreferences" -Name $rbx -Value "GpuPreference=2;" -Type String }"#,
        ],
        "xbox_services" => &[
            r#"Get-Service XblAuthManager,XboxNetApiSvc,XboxGipSvc -ErrorAction SilentlyContinue | Stop-Service -Force -ErrorAction SilentlyContinue"#,
            r#"Get-Service XblAuthManager,XboxNetApiSvc,XboxGipSvc -ErrorAction SilentlyContinue | Set-Service -StartupType Manual -ErrorAction SilentlyContinue"#,
        ],
        _ => &[],
    }
}

/// Commands that put one tweak key back to the Windows default.
fn revert_commands_for(key: &str) -> &'static [&'static str] {
    match key {
        "game_mode" => &[
            r#"Set-ItemProperty -Path "HKCU:\Software\Microsoft\GameBar" -Name "AllowAutoGameMode" -Type DWord -Value 0"#,
            r#"Set-ItemProperty -Path "HKCU:\Software\Microsoft\GameBar" -Name "AutoGameModeEnabled" -Type DWord -Value 0"#,
        ],
        "game_dvr" => &[
            r#"Set-ItemProperty -Path "HKCU:\System\GameConfigStore" -Name "GameDVR_Enabled" -Type DWord -Value 1"#,
            r#"Set-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\GameDVR" -Name "AppCaptureEnabled" -Type DWord -Value 1"#,
        ],
        "mmcss" => &[
            r#"Set-ItemProperty -Path "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games" -Name "Scheduling Category" -Type String -Value "Medium""#,
            r#"Set-ItemProperty -Path "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games" -Name "SFIO Priority" -Type String -Value "Normal""#,
            r#"Set-ItemProperty -Path "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games" -Name "Priority" -Type DWord -Value 2"#,
        ],
        "network" => &[
            r#"Set-ItemProperty -Path "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile" -Name "NetworkThrottlingIndex" -Type DWord -Value 10"#,
            r#"Set-ItemProperty -Path "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile" -Name "SystemResponsiveness" -Type DWord -Value 20"#,
        ],
        "power" => &["powercfg /setactive SCHEME_BALANCED"],
        "hags" => &[
            r#"Set-ItemProperty -Path "HKLM:\SYSTEM\CurrentControlSet\Control\GraphicsDrivers" -Name "HwSchMode" -Type DWord -Value 1"#,
        ],
        "power_throttle" => &[
            r#"Remove-ItemProperty -Path "HKLM:\SYSTEM\CurrentControlSet\Control\Power\PowerThrottling" -Name "PowerThrottlingOff" -ErrorAction SilentlyContinue"#,
        ],
        "foreground" => &[
            r#"Set-ItemProperty -Path "HKLM:\SYSTEM\CurrentControlSet\Control\PriorityControl" -Name "Win32PrioritySeparation" -Type DWord -Value 2"#,
        ],
        "mouse_accel" => &[
            r#"Set-ItemProperty -Path "HKCU:\Control Panel\Mouse" -Name "MouseSpeed" -Type String -Value "1""#,
            r#"Set-ItemProperty -Path "HKCU:\Control Panel\Mouse" -Name "MouseThreshold1" -Type String -Value "6""#,
            r#"Set-ItemProperty -Path "HKCU:\Control Panel\Mouse" -Name "MouseThreshold2" -Type String -Value "10""#,
        ],
        "gamebar_tips" => &[
            r#"Set-ItemProperty -Path "HKCU:\Software\Microsoft\GameBar" -Name "ShowStartupPanel" -Type DWord -Value 1"#,
            r#"Set-ItemProperty -Path "HKCU:\Software\Microsoft\GameBar" -Name "UseNexusForGameBarEnabled" -Type DWord -Value 1"#,
        ],
        "fullscreen_opt" => &[
            r#"$rbx = Get-ChildItem "$env:LOCALAPPDATA\Roblox\Versions" -Directory -ErrorAction SilentlyContinue | ForEach-Object { Join-Path $_.FullName "RobloxPlayerBeta.exe" } | Where-Object { Test-Path $_ } | Select-Object -Last 1"#,
            r#"if ($rbx) { Remove-ItemProperty -Path "HKCU:\Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers" -Name $rbx -ErrorAction SilentlyContinue }"#,
        ],
        "background_apps" => &[
            r#"Set-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications" -Name "GlobalUserDisabled" -Type DWord -Value 0"#,
        ],
        "gpu_preference" => &[
            r#"$rbx = Get-ChildItem "$env:LOCALAPPDATA\Roblox\Versions" -Directory -ErrorAction SilentlyContinue | ForEach-Object { Join-Path $_.FullName "RobloxPlayerBeta.exe" } | Where-Object { Test-Path $_ } | Select-Object -Last 1"#,
            r#"if ($rbx) { Remove-ItemProperty -Path "HKCU:\Software\Microsoft\DirectX\UserGpuPreferences" -Name $rbx -ErrorAction SilentlyContinue }"#,
        ],
        "xbox_services" => &[
            r#"Get-Service XblAuthManager,XboxNetApiSvc,XboxGipSvc -ErrorAction SilentlyContinue | Set-Service -StartupType Manual -ErrorAction SilentlyContinue"#,
            r#"Get-Service XblAuthManager,XboxNetApiSvc,XboxGipSvc -ErrorAction SilentlyContinue | Start-Service -ErrorAction SilentlyContinue"#,
        ],
        _ => &[],
    }
}

/// Apply every tweak that needs no administrator rights.
pub fn apply_auto_tweaks() -> Value {
    let mut commands: Vec<&str> = Vec::new();
    for key in AUTO_KEYS {
        commands.extend_from_slice(commands_for(key));
    }
    let script = powershell::build(&commands);
    let (ok, msg) = powershell::run(&script, false, Duration::from_secs(60));
    if ok {
        json!({ "ok": true, "message": "Game Mode system tweaks applied." })
    } else {
        json!({ "ok": false, "message": format!("Game Mode system tweaks failed: {}", truncate(&msg, 300)) })
    }
}

/// Turn one tweak on or off. Administrator tweaks ask for elevation (UAC).
pub fn set_tweak(key: &str, enabled: bool) -> Value {
    if !TWEAK_KEYS.contains(&key) {
        return json!({ "ok": false, "message": "Unknown tweak." });
    }
    let commands = if enabled { commands_for(key) } else { revert_commands_for(key) };
    if commands.is_empty() {
        return json!({ "ok": false, "message": "Unknown tweak." });
    }
    let need_admin = ADMIN_KEYS.contains(&key);
    let script = powershell::build(commands);
    let (ok, msg) = powershell::run(&script, need_admin, Duration::from_secs(120));
    if ok {
        json!({
            "ok": true,
            "message": if enabled { "Tweak applied." } else { "Tweak turned off." }
        })
    } else {
        json!({
            "ok": false,
            "message": format!("Tweak failed: {}", truncate(&msg, 300))
        })
    }
}

fn truncate(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_string();
    }
    text.chars().take(limit).collect::<String>() + "…"
}

pub fn tweak_status() -> Value {
    json!({
        "ok": true,
        "game_mode": game_mode_enabled(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_payload_has_the_fields_the_ui_reads() {
        let fields = cleanup_fields();
        for key in ["last_trimmed", "last_processes", "last_available_delta", "last_source", "last_paused"] {
            assert!(fields.get(key).is_some(), "missing {key}");
        }
    }

    #[test]
    fn every_tweak_is_either_auto_or_admin() {
        for key in TWEAK_KEYS {
            assert!(AUTO_KEYS.contains(&key) || ADMIN_KEYS.contains(&key), "unclassified {key}");
            assert!(!commands_for(key).is_empty(), "no apply commands for {key}");
            assert!(!revert_commands_for(key).is_empty(), "no revert commands for {key}");
        }
    }
}
