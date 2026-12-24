//! Pointer acceleration on macOS.
//!
//! macOS has one number for the mouse: tracking speed, which is also the
//! strength of the acceleration curve. A negative value turns the curve off,
//! and then there is no speed to set. The change is live only: nothing is
//! written to the user's preferences, so signing out always undoes it.

use serde_json::{json, Value};

use crate::ffi;

const KEY: &str = "HIDMouseAcceleration";
const OFF: f64 = -1.0;

fn with_handle<T>(run: impl FnOnce(u32) -> Option<T>) -> Option<T> {
    unsafe {
        let handle = ffi::NXOpenEventStatus();
        if handle == 0 {
            return None;
        }
        let result = run(handle);
        ffi::NXCloseEventStatus(handle);
        result
    }
}

fn read() -> Option<f64> {
    with_handle(|handle| {
        let mut value = 0.0;
        let status = unsafe {
            ffi::IOHIDGetAccelerationWithKey(handle, ffi::cf_string(KEY).0, &mut value)
        };
        (status == 0).then_some(value)
    })
}

fn write(value: f64) -> bool {
    with_handle(|handle| {
        let status =
            unsafe { ffi::IOHIDSetAccelerationWithKey(handle, ffi::cf_string(KEY).0, value) };
        (status == 0).then_some(())
    })
    .is_some()
}

fn label(value: Option<f64>) -> String {
    match value {
        None => "Could not read the mouse settings.".into(),
        Some(v) if v < 0.0 => "Acceleration off".into(),
        Some(v) => format!("Tracking speed {v:.2}, acceleration on"),
    }
}

fn tracking(config: &mut Value) -> &mut Value {
    if !config["movement"].is_object() {
        config["movement"] = json!({});
    }
    if !config["movement"]["tracking"].is_object() {
        config["movement"]["tracking"] =
            crate::config::defaults()["movement"]["tracking"].clone();
    }
    &mut config["movement"]["tracking"]
}

pub fn settings(config: &mut Value) -> Value {
    let mut out = tracking(config).clone();
    out["current"] = json!(label(read()));
    out
}

/// What to give macOS for the settings on the page.
fn wanted(sens: f64, raw: bool, accel: bool) -> f64 {
    if accel && !raw {
        sens.clamp(0.1, 3.0)
    } else {
        OFF
    }
}

pub fn set(config: &mut Value, payload: &Value) -> Value {
    if !payload.is_object() {
        return json!({ "ok": false, "message": "Invalid mouse tracking settings." });
    }
    let node = tracking(config);
    let was_enabled = node["enabled"].as_bool().unwrap_or(false);
    let enabled = payload["enabled"].as_bool().unwrap_or(was_enabled);
    let sens = payload["sens"].as_f64().unwrap_or(1.0).clamp(0.1, 3.0);
    let raw = payload["raw"].as_bool().unwrap_or(false);
    let accel = payload["accel"].as_bool().unwrap_or(false);

    // Remember the user's own speed before the first change. An `original`
    // imported from Windows has no `scaling` and does not count.
    if enabled && node["original"]["scaling"].as_f64().is_none() {
        let Some(current) = read() else {
            return json!({ "ok": false, "message": label(None) });
        };
        node["original"] = json!({ "scaling": current });
    }
    node["enabled"] = json!(enabled);
    node["sens"] = json!(sens);
    node["raw"] = json!(raw);
    node["accel"] = json!(accel);
    node["dpi"] = json!(payload["dpi"].as_i64().unwrap_or(1).clamp(0, 3));
    node["smooth"] = json!(payload["smooth"].as_f64().unwrap_or(20.0));
    node["undo_on_close"] = json!(payload["undo_on_close"].as_bool().unwrap_or(true));
    if crate::config::save(config).is_err() {
        return json!({ "ok": false, "message": "Could not save mouse tracking settings." });
    }

    if !enabled {
        return if was_enabled {
            restore(config)
        } else {
            json!({ "ok": true, "message": "Mouse tracking preferences saved." })
        };
    }
    if payload["apply_now"].as_bool().unwrap_or(true) && !write(wanted(sens, raw, accel)) {
        return json!({ "ok": false, "message": "macOS rejected the mouse setting." });
    }
    json!({ "ok": true, "message": "Mouse settings applied.", "current": label(read()) })
}

pub fn restore(config: &mut Value) -> Value {
    let node = tracking(config);
    let Some(original) = node["original"]["scaling"].as_f64() else {
        return json!({ "ok": false, "message": "No original mouse settings have been saved yet." });
    };
    if !write(original) {
        return json!({ "ok": false, "message": "macOS could not restore the original mouse setting." });
    }
    // Forget it, so a speed the user picks in System Settings later is the one
    // that gets remembered next time.
    node["original"] = Value::Null;
    node["enabled"] = json!(false);
    let _ = crate::config::save(config);
    json!({ "ok": true, "message": "Original mouse settings restored.", "current": label(read()) })
}

pub fn restore_on_close(config: &mut Value) {
    if tracking(config)["undo_on_close"].as_bool().unwrap_or(true) {
        let _ = restore(config);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acceleration_off_or_raw_input_disables_the_curve() {
        assert_eq!(wanted(1.5, false, true), 1.5);
        assert_eq!(wanted(1.5, true, true), OFF);
        assert_eq!(wanted(1.5, false, false), OFF);
        assert_eq!(wanted(9.0, false, true), 3.0);
    }

    /// Changes the live pointer speed for a moment: `cargo test -- --ignored pointer_speed`.
    #[test]
    #[ignore]
    fn pointer_speed_round_trips() {
        let before = read().expect("read");
        assert!(write(1.5));
        let changed = read();
        assert!(write(before));
        assert!((changed.unwrap() - 1.5).abs() < 0.01, "{changed:?}");
        assert!((read().unwrap() - before).abs() < 0.01);
    }
}
