//! Tweaks and Game Mode on macOS.
//!
//! macOS has no registry to tune and does not let one app raise another's
//! priority, so Game Mode does the two things that do work: it pauses chat and
//! music apps, and it keeps the display awake.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use serde_json::{json, Value};

use crate::{ffi, system};

static GAME_MODE: AtomicBool = AtomicBool::new(false);
static KEEP_AWAKE: AtomicBool = AtomicBool::new(false);
/// Bumped on every change, which ends the previous worker.
static GENERATION: AtomicU64 = AtomicU64::new(0);

fn suspended() -> &'static Mutex<HashSet<u32>> {
    static SUSPENDED: OnceLock<Mutex<HashSet<u32>>> = OnceLock::new();
    SUSPENDED.get_or_init(Default::default)
}

/// Hold a "display stays on" assertion while anything wants one.
fn sync_awake() -> bool {
    static ASSERTION: Mutex<Option<u32>> = Mutex::new(None);
    let want = GAME_MODE.load(Ordering::SeqCst) || KEEP_AWAKE.load(Ordering::SeqCst);
    let mut held = ASSERTION.lock().unwrap();
    match (*held, want) {
        (None, true) => {
            const LEVEL_ON: u32 = 255;
            let mut id = 0;
            let kind = ffi::cf_string("PreventUserIdleDisplaySleep");
            let name = ffi::cf_string("Astra is keeping the display awake");
            if unsafe { ffi::IOPMAssertionCreateWithName(kind.0, LEVEL_ON, name.0, &mut id) } != 0 {
                return false;
            }
            *held = Some(id);
        }
        (Some(id), false) => {
            unsafe { ffi::IOPMAssertionRelease(id) };
            *held = None;
        }
        _ => {}
    }
    true
}

fn pause_apps() -> usize {
    let mut paused = suspended().lock().unwrap();
    let new = system::pause_idle_apps(&paused);
    paused.extend(&new);
    new.len()
}

fn resume_paused() {
    for pid in suspended().lock().unwrap().drain() {
        system::resume(pid);
    }
}

pub fn cleanup_fields() -> Value {
    json!({
        "last_trimmed": 0,
        "last_processes": 0,
        "last_available_delta": 0,
        "last_source": Value::Null,
        "last_paused": suspended().lock().unwrap().len(),
    })
}

fn start_game_mode() -> usize {
    GAME_MODE.store(true, Ordering::SeqCst);
    sync_awake();
    let paused = pause_apps();
    let ticket = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    // Catch apps opened later.
    let _ = std::thread::Builder::new().name("astra-game-mode".into()).spawn(move || loop {
        std::thread::sleep(Duration::from_secs(5));
        if GENERATION.load(Ordering::SeqCst) != ticket {
            return;
        }
        pause_apps();
        if GENERATION.load(Ordering::SeqCst) != ticket {
            resume_paused();
            return;
        }
    });
    paused
}

fn stop_game_mode() {
    GENERATION.fetch_add(1, Ordering::SeqCst);
    GAME_MODE.store(false, Ordering::SeqCst);
    sync_awake();
    resume_paused();
}

pub fn set_game_mode(enabled: bool, _selected: &[String], config: &Mutex<Value>) -> Value {
    if let Ok(mut guard) = config.lock() {
        guard["tweaks"]["game_mode"] = json!(enabled);
        crate::config::save_async(guard.clone());
    }
    let message = if enabled {
        let paused = start_game_mode();
        format!("Game Mode enabled. {paused} background app(s) paused, display kept awake.")
    } else {
        stop_game_mode();
        "Game Mode disabled. Background apps resumed.".into()
    };
    json!({ "ok": true, "enabled": enabled, "message": message })
}

pub fn set_tweak(key: &str, enabled: bool) -> Value {
    if key != "keep_awake" {
        return json!({ "ok": false, "message": "That tweak is only available on Windows." });
    }
    KEEP_AWAKE.store(enabled, Ordering::SeqCst);
    if sync_awake() {
        json!({ "ok": true, "message": if enabled { "Tweak applied." } else { "Tweak turned off." } })
    } else {
        KEEP_AWAKE.store(false, Ordering::SeqCst);
        json!({ "ok": false, "message": "macOS refused to keep the display awake." })
    }
}

/// Both settings live only as long as the app, so re-arm them at launch.
pub fn restore_startup(config: &Value) {
    KEEP_AWAKE.store(
        config["tweaks"]["toggles"]["keep_awake"].as_bool().unwrap_or(false),
        Ordering::SeqCst,
    );
    sync_awake();
    if config["tweaks"]["game_mode"].as_bool().unwrap_or(false) {
        start_game_mode();
    }
}

pub fn shutdown() {
    KEEP_AWAKE.store(false, Ordering::SeqCst);
    stop_game_mode();
}

pub fn tweak_status() -> Value {
    json!({ "ok": true, "game_mode": GAME_MODE.load(Ordering::SeqCst) })
}

pub fn clean_background_ram() -> Value {
    json!({ "ok": false, "bytes": 0, "message": "macOS manages memory itself; there is nothing to trim." })
}

pub fn clean_temp_files() -> Value {
    let removed = system::clean_temp_files();
    json!({
        "ok": true,
        "bytes": removed,
        "message": if removed > 0 {
            format!("Cleared {:.2} MB of Roblox logs and caches.", system::megabytes(removed))
        } else {
            "Nothing old to remove.".to_string()
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_display_assertion_shows_up_in_macos() {
        assert_eq!(set_tweak("keep_awake", true)["ok"], json!(true));
        let listed = |()| {
            let out = std::process::Command::new("/usr/bin/pmset").args(["-g", "assertions"]).output().unwrap();
            String::from_utf8_lossy(&out.stdout).contains("Astra is keeping the display awake")
        };
        assert!(listed(()));
        set_tweak("keep_awake", false);
        assert!(!listed(()));
    }

    #[test]
    fn windows_only_tweaks_are_refused() {
        assert_eq!(set_tweak("hags", true)["ok"], json!(false));
    }
}
