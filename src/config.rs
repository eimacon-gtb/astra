//! Configuration layer — minimal port.

use serde_json::{Map, Value};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

pub const VK_F6: i64 = 0x75;
pub const VK_END: i64 = 0x23;

pub fn defaults() -> Value {
    serde_json::json!({
        "version": 3,
        "autoclicker": {
            "cps": 12.0,
            "duty_cycle": 45.0,
            "trigger_mode": "toggle",
            "accuracy_mode": "normal",
            "button": "left",
            "keybind_vks": [0x75],
            "panic_vks": [0x77],
            "allow_more_cps": false
        },
        "ui": {
            "theme": 0,
            "font": 0,
            "bg": 0,
            "compact": false,
            "minimal": false,
            "max_cps": 100.0,
            "dpi": 1,
            "profile": 0,
            "bg_image": ""
        },
        "startup": {
            "launch_at_login": false,
            "start_hidden": false
        },
        "tweaks": {
            "game_mode": false,
            "selected": ["game_mode", "game_dvr", "mouse_accel", "gamebar_tips", "fullscreen_opt", "background_apps", "gpu_preference", "power"],
            "toggles": {
                "mouse_accel": false, "game_dvr": false, "power": false, "background_apps": false,
                "mmcss": false, "foreground": false, "network": false, "power_throttle": false,
                "hags": false, "xbox_services": false, "keep_awake": false, "gamebar_tips": false,
                "fullscreen_opt": false, "gpu_preference": false
            },
            "fflags": { "cap": 3, "low_gfx": false },
            "dns": {
                "custom": [],
                "last_results": [],
                "previous": null,
                "original_dns": null,
                "last_applied": null,
                "fastest_name": null
            }
        },
        "movement": {
            "socd": {
                "enabled": false, "active": false,
                "horizontal_rule": "last", "vertical_rule": "last", "custom_pairs": []
            },
            "tracking": {
                "enabled": false,
                "sens": 1.0,
                "raw": false,
                "accel": false,
                "smooth": 20.0,
                "dpi": 1,
                "undo_on_close": true,
                "original": null,
                "pointer_speed": 10,
                "enhance_precision": false
            }
        },
        "macros": {
            "davey_hotkey": "z",
            "davey_mode": "toggle",
            "davey_enabled": false,
            "taliyah_hotkey": "x",
            "taliyah_mode": "toggle",
            "taliyah_enabled": false,
            "lumen_hotkey": "c",
            "lumen_mode": "hold",
            "lumen_enabled": false,
            "lumen_stage": "stage1",
            "lumen_stage1_extra": 0,
            "lumen_stage2_extra": 0
        },
        "profiles": {
            "list": [],
            "auto": { "enabled": false, "name": "" }
        }
    })
}

pub fn merge(defaults: &Value, loaded: &Value) -> Value {
    let (d, l) = match (defaults, loaded) {
        (Value::Object(d), Value::Object(l)) => (d, l),
        (d, _) => return d.clone(),
    };

    let mut out = Map::new();
    for (k, dv) in d {
        let merged = match dv {
            Value::Object(_) => {
                let lv = l.get(k).cloned().unwrap_or(Value::Null);
                merge(dv, &lv)
            }
            Value::Array(_) => match l.get(k) {
                Some(Value::Array(a)) => Value::Array(a.clone()),
                _ => dv.clone(),
            },
            _ => match l.get(k) {
                Some(Value::Null) | None => dv.clone(),
                Some(other) => other.clone(),
            },
        };
        out.insert(k.clone(), merged);
    }

    for (k, v) in l {
        if !out.contains_key(k) {
            out.insert(k.clone(), v.clone());
        }
    }

    Value::Object(out)
}

/// Lift the older flat/UI-only keys into the canonical schema so an existing
/// config keeps its real values: the first UI build wrote `duty`, `mode`,
/// `accuracyMode` and `limit` next to the default `duty_cycle`, etc.
pub fn migrate(data: &Value) -> Value {
    let mut out = data.clone();
    if !out.is_object() {
        return out;
    }
    let legacy_duty = out["autoclicker"].get("duty").cloned();
    let legacy_acc = out["autoclicker"].get("accuracyMode").cloned();
    let legacy_mode = out["autoclicker"].get("mode").cloned();
    let legacy_limit = out["autoclicker"].get("limit").cloned();

    if let Some(ac) = out.get_mut("autoclicker").and_then(Value::as_object_mut) {
        if let Some(v) = legacy_duty {
            if !v.is_null() {
                ac.insert("duty_cycle".into(), v);
            }
        }
        if let Some(v) = legacy_acc {
            if v.is_string() {
                ac.insert("accuracy_mode".into(), v);
            }
        }
        if let Some(v) = legacy_mode {
            if v.is_string() {
                ac.insert("trigger_mode".into(), v);
            }
        }
        ac.remove("duty");
        ac.remove("accuracyMode");
        ac.remove("mode");
        ac.remove("limit");
    }
    if let Some(v) = legacy_limit {
        if v.is_number() {
            if let Some(ui) = out.get_mut("ui").and_then(Value::as_object_mut) {
                let unchanged_default = ui
                    .get("max_cps")
                    .and_then(Value::as_f64)
                    .map(|n| (n - 100.0).abs() < f64::EPSILON)
                    .unwrap_or(true);
                if unchanged_default {
                    ui.insert("max_cps".into(), v);
                }
            }
        }
    }
    out
}

pub fn config_path() -> PathBuf {
    crate::paths::app_data_dir().join("config.astra")
}

/// The name the first build used; read once so no setting is lost.
fn legacy_config_path() -> PathBuf {
    crate::paths::app_data_dir().join("config.json")
}

pub fn save(config: &Value) -> std::io::Result<()> {
    let path = config_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let complete = merge(&defaults(), config);
    let tmp = PathBuf::from(format!("{}.tmp", path.display()));
    {
        let mut file = fs::File::create(&tmp)?;
        let text = serde_json::to_string_pretty(&complete)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        file.write_all(text.as_bytes())?;
        file.write_all(b"\n")?;
        file.flush()?;
        file.sync_all()?;
    }
    match fs::rename(&tmp, &path) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = fs::remove_file(&tmp);
            Err(e)
        }
    }
}

const WRITE_QUIET: Duration = Duration::from_millis(400);

type Writer = (Sender<Value>, std::thread::JoinHandle<()>);

fn writer() -> &'static Mutex<Option<Writer>> {
    static WRITER: OnceLock<Mutex<Option<Writer>>> = OnceLock::new();
    WRITER.get_or_init(|| Mutex::new(None))
}

pub fn save_async(config: Value) {
    let mut slot = writer().lock().unwrap();
    if slot.is_none() {
        let (tx, rx) = mpsc::channel::<Value>();
        let handle = std::thread::Builder::new()
            .name("astra-config".into())
            .spawn(move || {
                while let Some(latest) = drain(&rx) {
                    if let Err(e) = save(&latest) {
                        eprintln!("[Astra] Could not save settings: {e}");
                    }
                }
            })
            .ok();
        if let Some(handle) = handle {
            *slot = Some((tx, handle));
        }
    }
    if let Some((tx, _)) = slot.as_ref() {
        let _ = tx.send(config);
    }
}

fn drain(rx: &mpsc::Receiver<Value>) -> Option<Value> {
    let mut latest = rx.recv().ok()?;
    loop {
        match rx.recv_timeout(WRITE_QUIET) {
            Ok(next) => latest = next,
            Err(RecvTimeoutError::Timeout) => return Some(latest),
            // Channel closed: still return the last queued snapshot so a quick
            // change right before closing the app is written, not dropped.
            Err(RecvTimeoutError::Disconnected) => return Some(latest),
        }
    }
}

pub fn stop_writer() {
    let taken = writer().lock().unwrap().take();
    if let Some((tx, handle)) = taken {
        drop(tx);
        let _ = handle.join();
    }
}

pub fn load() -> Value {
    let path = config_path();
    let legacy = legacy_config_path();
    let source = if path.is_file() {
        Some(path.clone())
    } else if legacy.is_file() {
        Some(legacy)
    } else {
        None
    };
    if let Some(src) = source {
        match fs::read_to_string(&src) {
            Ok(text) => match serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')) {
                Ok(parsed) => {
                    let merged = merge(&defaults(), &migrate(&parsed));
                    // First run after the rename: persist under config.astra.
                    if src != path {
                        if let Err(e) = save(&merged) {
                            eprintln!("[Astra] WARNING: could not write {}: {e}", path.display());
                        }
                    }
                    return merged;
                }
                Err(e) => eprintln!("[Astra] Error loading {}: {e}", src.display()),
            },
            Err(e) => eprintln!("[Astra] Error reading {}: {e}", src.display()),
        }
    }

    let fresh = merge(&defaults(), &Value::Null);
    if let Err(e) = save(&fresh) {
        eprintln!("[Astra] WARNING: could not create settings file {}: {e}", path.display());
    }
    fresh
}
