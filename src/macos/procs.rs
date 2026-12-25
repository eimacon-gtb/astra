//! The Processes list on macOS. Same safety rules as `procs.rs` on Windows:
//! system processes, Roblox and Astra itself are listed but cannot be touched.

use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};

use serde_json::{json, Value};

use crate::system;

/// Pids paused from the list, so exit can always resume them.
fn suspended() -> &'static Mutex<HashSet<u32>> {
    static SET: OnceLock<Mutex<HashSet<u32>>> = OnceLock::new();
    SET.get_or_init(Default::default)
}

fn is_protected(name: &str, pid: u32, extra: &[String]) -> bool {
    let lower = name.to_ascii_lowercase();
    pid <= 1
        || pid == std::process::id()
        || system::is_protected_name(&lower)
        || system::ROBLOX_NAMES.contains(&lower.as_str())
        || extra.iter().any(|p| p.eq_ignore_ascii_case(&lower))
}

/// The user's processes, heaviest first.
pub fn list(extra: &[String]) -> Value {
    let paused = suspended().lock().map(|s| s.clone()).unwrap_or_default();
    let mut rows: Vec<(u64, String, u32)> = system::processes()
        .into_iter()
        .map(|(name, pid)| (system::resident_bytes(pid), name, pid))
        .collect();
    rows.sort_by(|a, b| b.0.cmp(&a.0));
    rows.truncate(120);
    rows.into_iter()
        .map(|(bytes, name, pid)| {
            json!({
                "pid": pid,
                "mb": (system::megabytes(bytes) * 10.0).round() / 10.0,
                "protected": is_protected(&name, pid, extra),
                "suspended": paused.contains(&pid),
                "name": name,
            })
        })
        .collect()
}

/// Accepted actions: `suspend`, `resume`, `kill`.
pub fn action(pid: u32, action: &str, extra: &[String]) -> Value {
    let Some(name) = system::name_for_pid(pid) else {
        return json!({ "ok": false, "message": "That process has already exited." });
    };
    if is_protected(&name, pid, extra) {
        return json!({ "ok": false, "message": format!("{name} is protected and cannot be changed here.") });
    }
    let (ok, done, verb) = match action {
        "suspend" => (system::suspend(pid), "Paused", "pause"),
        "resume" => (system::resume(pid), "Resumed", "resume"),
        // A polite quit: the app can still save its work.
        "kill" => (system::signal(pid, libc::SIGTERM), "Closed", "close"),
        other => return json!({ "ok": false, "message": format!("Unknown action '{other}'.") }),
    };
    if !ok {
        return json!({ "ok": false, "message": format!("macOS would not {verb} {name}.") });
    }
    if let Ok(mut set) = suspended().lock() {
        if action == "suspend" {
            set.insert(pid);
        } else {
            set.remove(&pid);
        }
    }
    json!({ "ok": true, "message": format!("{done} {name}.") })
}

/// Resume everything paused from the list.
pub fn resume_all() -> u32 {
    let pids: Vec<u32> = suspended().lock().map(|mut s| s.drain().collect()).unwrap_or_default();
    pids.into_iter().filter(|pid| system::resume(*pid)).count() as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn astra_roblox_and_the_desktop_are_protected() {
        assert!(is_protected("anything", std::process::id(), &[]));
        assert!(is_protected("Finder", 1234, &[]));
        assert!(is_protected("RobloxPlayer", 1234, &[]));
        assert!(!is_protected("Notes", 1234, &[]));
        assert_eq!(action(std::process::id(), "kill", &[])["ok"], json!(false));
    }

    #[test]
    fn list_reports_this_process_with_its_memory() {
        // The list keeps the heaviest 120, so on a busy Mac this small process
        // may not make the cut: look it up directly.
        let me = std::process::id();
        assert!(system::processes().iter().any(|(_, pid)| *pid == me));
        assert!(system::resident_bytes(me) > 0);
        assert!(list(&[])[0]["mb"].as_f64().unwrap() > 0.0);
    }
}
