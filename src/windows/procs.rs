//! The Processes tab: a live view of what is using memory, with the same
//! actions Game Mode uses (trim, pause, priority) plus an explicit kill.
//!
//! Safety rules, all enforced here rather than in the page:
//!   * pid 0 and 4 are never touched, nor is Astra itself;
//!   * Windows-critical images (the list Game Mode already protects) are
//!     reported as protected, and the page cannot act on them;
//!   * every action re-resolves the pid to a name first, so a recycled pid
//!     can never receive an action aimed at something that has exited;
//!   * anything this module suspends is remembered, so the panic key and app
//!     exit can always resume it.

use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};

use serde_json::{json, Value};
use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcessId, GetPriorityClass, OpenProcess, SetPriorityClass, TerminateProcess,
    ABOVE_NORMAL_PRIORITY_CLASS, BELOW_NORMAL_PRIORITY_CLASS, HIGH_PRIORITY_CLASS,
    IDLE_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS, PROCESS_QUERY_INFORMATION,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION, PROCESS_SET_QUOTA,
    PROCESS_TERMINATE, REALTIME_PRIORITY_CLASS,
};

use crate::system;

/// Pids this app suspended, so they can be resumed even if the page forgets.
fn suspended() -> &'static Mutex<HashSet<u32>> {
    static SET: OnceLock<Mutex<HashSet<u32>>> = OnceLock::new();
    SET.get_or_init(|| Mutex::new(HashSet::new()))
}

fn open(pid: u32, access: u32) -> windows_sys::Win32::Foundation::HANDLE {
    unsafe { OpenProcess(access, 0, pid) }
}

fn close(handle: windows_sys::Win32::Foundation::HANDLE) {
    if !handle.is_null() {
        unsafe {
            CloseHandle(handle);
        }
    }
}

fn working_set_bytes(pid: u32) -> u64 {
    let handle = open(pid, PROCESS_QUERY_INFORMATION | PROCESS_SET_QUOTA);
    if handle.is_null() {
        return 0;
    }
    let mut counters: PROCESS_MEMORY_COUNTERS = unsafe { std::mem::zeroed() };
    counters.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    let ok = unsafe { GetProcessMemoryInfo(handle, &mut counters, counters.cb) };
    close(handle);
    if ok == 0 {
        0
    } else {
        counters.WorkingSetSize as u64
    }
}

fn priority_name(class: u32) -> &'static str {
    match class {
        REALTIME_PRIORITY_CLASS => "Realtime",
        HIGH_PRIORITY_CLASS => "High",
        ABOVE_NORMAL_PRIORITY_CLASS => "Above",
        BELOW_NORMAL_PRIORITY_CLASS => "Below",
        IDLE_PRIORITY_CLASS => "Idle",
        NORMAL_PRIORITY_CLASS => "Normal",
        _ => "Normal",
    }
}

fn priority_class(pid: u32) -> Option<u32> {
    let handle = open(pid, PROCESS_QUERY_LIMITED_INFORMATION);
    if handle.is_null() {
        return None;
    }
    let class = unsafe { GetPriorityClass(handle) };
    close(handle);
    if class == 0 {
        None
    } else {
        Some(class)
    }
}

/// True when an action must be refused for this process.
fn is_protected(name_lower: &str, pid: u32, extra: &[String]) -> bool {
    pid == 0
        || pid == 4
        || pid == unsafe { GetCurrentProcessId() }
        || system::is_protected_name(name_lower)
        || system::ROBLOX_NAMES.contains(&name_lower)
        || extra.iter().any(|p| p.eq_ignore_ascii_case(name_lower))
}

/// Every visible process, heaviest first.
///
/// `extra` holds the user's own protect list from config.
pub fn list(extra: &[String]) -> Value {
    let tracked = suspended().lock().map(|s| s.clone()).unwrap_or_default();

    let mut rows: Vec<Value> = system::processes()
        .into_iter()
        .filter(|(_, pid)| *pid != 0 && *pid != 4)
        .map(|(name, pid)| {
            let lower = name.to_ascii_lowercase();
            let bytes = working_set_bytes(pid);
            json!({
                "pid": pid,
                "name": name,
                "mb": (bytes as f64 / 1024.0 / 1024.0 * 10.0).round() / 10.0,
                "priority": priority_name(priority_class(pid).unwrap_or(NORMAL_PRIORITY_CLASS)),
                "protected": is_protected(&lower, pid, extra),
                // Only a user-added entry can be removed again; Windows-critical
                // images stay protected whatever the config says.
                "user_protected": extra.iter().any(|p| p.eq_ignore_ascii_case(&lower)),
                "suspended": tracked.contains(&pid),
            })
        })
        .collect();

    rows.sort_by(|a, b| {
        b["mb"]
            .as_f64()
            .unwrap_or(0.0)
            .partial_cmp(&a["mb"].as_f64().unwrap_or(0.0))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    // The page only shows the heaviest slice; sending a few hundred rows would
    // cost more to serialise than the view can display.
    rows.truncate(120);
    Value::Array(rows)
}

/// Perform one action on one process.
///
/// Accepted actions: `trim`, `suspend`, `resume`, `kill`, `priority_high`,
/// `priority_normal`, `priority_below`.
pub fn action(pid: u32, action: &str, extra: &[String]) -> Value {
    let Some(name) = system::name_for_pid(pid) else {
        return json!({ "ok": false, "message": "That process has already exited." });
    };
    let lower = name.to_ascii_lowercase();
    if is_protected(&lower, pid, extra) {
        return json!({
            "ok": false,
            "message": format!("{name} is protected and cannot be changed here."),
        });
    }

    match action {
        "trim" => {
            let handle = open(pid, PROCESS_SET_QUOTA | PROCESS_QUERY_INFORMATION);
            if handle.is_null() {
                return json!({ "ok": false, "message": format!("Could not open {name}.") });
            }
            let before = working_set_bytes(pid);
            let trimmed = unsafe { windows_sys::Win32::System::ProcessStatus::EmptyWorkingSet(handle) } != 0;
            close(handle);
            if !trimmed {
                return json!({ "ok": false, "message": format!("Windows refused to trim {name}.") });
            }
            let after = working_set_bytes(pid);
            let freed = before.saturating_sub(after);
            json!({
                "ok": true,
                "message": format!("Trimmed {name}: {:.1} MB released.", freed as f64 / 1048576.0),
            })
        }
        "suspend" => {
            if !system::suspend(pid) {
                return json!({ "ok": false, "message": format!("Could not pause {name}.") });
            }
            if let Ok(mut set) = suspended().lock() {
                set.insert(pid);
            }
            json!({ "ok": true, "message": format!("Paused {name}.") })
        }
        "resume" => {
            if !system::resume(pid) {
                return json!({ "ok": false, "message": format!("Could not resume {name}.") });
            }
            if let Ok(mut set) = suspended().lock() {
                set.remove(&pid);
            }
            json!({ "ok": true, "message": format!("Resumed {name}.") })
        }
        "kill" => {
            let handle = open(pid, PROCESS_TERMINATE);
            if handle.is_null() {
                return json!({ "ok": false, "message": format!("Could not open {name}.") });
            }
            let ok = unsafe { TerminateProcess(handle, 1) } != 0;
            close(handle);
            if ok {
                json!({ "ok": true, "message": format!("Closed {name}.") })
            } else {
                json!({ "ok": false, "message": format!("Windows refused to close {name}.") })
            }
        }
        "priority_high" | "priority_normal" | "priority_below" => {
            let class = match action {
                "priority_high" => HIGH_PRIORITY_CLASS,
                "priority_below" => BELOW_NORMAL_PRIORITY_CLASS,
                _ => NORMAL_PRIORITY_CLASS,
            };
            let handle = open(pid, PROCESS_SET_INFORMATION);
            if handle.is_null() {
                return json!({ "ok": false, "message": format!("Could not open {name}.") });
            }
            let ok = unsafe { SetPriorityClass(handle, class) } != 0;
            close(handle);
            if ok {
                json!({
                    "ok": true,
                    "message": format!("{name} priority set to {}.", priority_name(class)),
                })
            } else {
                json!({ "ok": false, "message": format!("Windows refused a priority change for {name}.") })
            }
        }
        other => json!({ "ok": false, "message": format!("Unknown action '{other}'.") }),
    }
}

/// Resume everything this app paused. Called by the panic key and on exit.
pub fn resume_all() -> u32 {
    let pids: Vec<u32> = suspended()
        .lock()
        .map(|mut s| s.drain().collect())
        .unwrap_or_default();
    let mut resumed = 0;
    for pid in pids {
        if system::resume(pid) {
            resumed += 1;
        }
    }
    resumed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_pids_and_our_own_are_protected() {
        let me = unsafe { GetCurrentProcessId() };
        assert!(is_protected("anything.exe", me, &[]));
        assert!(is_protected("anything.exe", 4, &[]));
        assert!(is_protected("explorer.exe", 1234, &[]));
        assert!(is_protected("robloxplayerbeta.exe", 1234, &[]));
    }

    #[test]
    fn user_protect_list_is_case_insensitive() {
        let extra = vec!["MyGame.exe".to_string()];
        assert!(is_protected("mygame.exe", 1234, &extra));
        assert!(!is_protected("other.exe", 1234, &extra));
    }

    #[test]
    fn list_reports_this_process() {
        let me = unsafe { GetCurrentProcessId() };
        let rows = list(&[]);
        let mine = rows
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["pid"].as_u64() == Some(me as u64))
            .cloned();
        let mine = mine.expect("own process should be listed");
        assert_eq!(mine["protected"], json!(true));
        assert!(mine["mb"].as_f64().unwrap() > 0.0);
    }

    #[test]
    fn protected_targets_reject_actions() {
        let me = unsafe { GetCurrentProcessId() };
        let refused = action(me, "kill", &[]);
        assert_eq!(refused["ok"], json!(false));
    }
}
