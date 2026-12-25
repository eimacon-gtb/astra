//! Mouse tracking helper — port of Nile V4, adapted to Astra's UI fields.

use serde_json::{json, Value};
use windows_sys::Win32::UI::WindowsAndMessaging::SystemParametersInfoW;

const SPI_GETMOUSE: u32 = 0x0003;
const SPI_SETMOUSE: u32 = 0x0004;
const SPI_GETMOUSESPEED: u32 = 0x0070;
const SPI_SETMOUSESPEED: u32 = 0x0071;
const SPIF_UPDATEINIFILE: u32 = 0x0001;
const SPIF_SENDCHANGE: u32 = 0x0002;
const FLAGS: u32 = SPIF_UPDATEINIFILE | SPIF_SENDCHANGE;

pub struct MouseState {
    pub ok: bool,
    pub speed: i32,
    pub mouse: [i32; 3],
    pub acceleration: bool,
    pub label: String,
}

pub fn read() -> MouseState {
    let mut mouse = [0i32; 3];
    let mut speed = 0i32;
    unsafe {
        if SystemParametersInfoW(SPI_GETMOUSE, 0, mouse.as_mut_ptr().cast(), 0) == 0 {
            return MouseState { ok: false, speed: 10, mouse: [6, 10, 1], acceleration: false, label: "Could not read mouse acceleration settings.".to_string() };
        }
        if SystemParametersInfoW(SPI_GETMOUSESPEED, 0, (&mut speed as *mut i32).cast(), 0) == 0 {
            return MouseState { ok: false, speed: 10, mouse, acceleration: false, label: "Could not read the Windows pointer speed.".to_string() };
        }
    }
    let acceleration = mouse[2] != 0;
    MouseState { ok: true, speed: speed.clamp(1, 20), mouse, acceleration, label: format!("Speed {speed} ({:.2}x), acceleration {}", speed as f64 / 10.0, if acceleration { "on" } else { "off" }) }
}

pub fn write(speed: i32, acceleration: bool, thresholds: [i32; 3]) -> (bool, String) {
    let speed = speed.clamp(1, 20);
    unsafe {
        if SystemParametersInfoW(SPI_SETMOUSESPEED, 0, speed as isize as *mut _, FLAGS) == 0 {
            return (false, format!("Windows rejected pointer speed {speed}."));
        }
        let mut values = [thresholds[0], thresholds[1], i32::from(acceleration)];
        if SystemParametersInfoW(SPI_SETMOUSE, 0, values.as_mut_ptr().cast(), FLAGS) == 0 {
            return (false, "Windows rejected the pointer acceleration setting.".to_string());
        }
    }
    let updated = read();
    (true, updated.label)
}

fn tracking(config: &mut Value) -> &mut Value {
    if !config["movement"].is_object() { config["movement"] = json!({}); }
    if !config["movement"]["tracking"].is_object() {
        config["movement"]["tracking"] = json!({
            "enabled": false, "sens": 1.0, "dpi": 1, "raw": true, "accel": false,
            "smooth": 20.0, "undo_on_close": true, "original": null,
            "pointer_speed": 10, "enhance_precision": false
        });
    }
    &mut config["movement"]["tracking"]
}

pub fn settings(config: &mut Value) -> Value {
    let current = read();
    let node = tracking(config);
    let sens = node["sens"].as_f64().unwrap_or(1.0);
    json!({
        "enabled": node["enabled"].as_bool().unwrap_or(false),
        "sens": sens,
        "dpi": node["dpi"].as_i64().unwrap_or(1),
        "raw": node["raw"].as_bool().unwrap_or(true),
        "accel": node["accel"].as_bool().unwrap_or(false),
        "smooth": node["smooth"].as_f64().unwrap_or(20.0),
        "undo_on_close": node["undo_on_close"].as_bool().unwrap_or(true),
        "current": current.label,
    })
}

pub fn set(config: &mut Value, payload: &Value) -> Value {
    if !payload.is_object() {
        return json!({ "ok": false, "message": "Invalid mouse tracking settings." });
    }
    let was_enabled = config["movement"]["tracking"]["enabled"].as_bool().unwrap_or(false);
    let enabled = payload["enabled"].as_bool().unwrap_or(was_enabled);
    let sens = payload["sens"].as_f64().unwrap_or(1.0).clamp(0.1, 3.0);
    let dpi = payload["dpi"].as_i64().unwrap_or(1).clamp(0, 3);
    let raw = payload["raw"].as_bool().unwrap_or(true);
    let accel = payload["accel"].as_bool().unwrap_or(false);
    let smooth = payload["smooth"].as_f64().unwrap_or(20.0);
    let undo = payload["undo_on_close"].as_bool().unwrap_or(true);
    let apply_now = payload["apply_now"].as_bool().unwrap_or(true);

    let speed = (sens * 10.0).round().clamp(1.0, 20.0) as i32;
    // raw input forces acceleration off
    let acceleration = if raw { false } else { accel };

    let mut original = config["movement"]["tracking"]["original"].clone();
    if enabled && original.is_null() {
        let snapshot = read();
        if !snapshot.ok { return json!({ "ok": false, "message": snapshot.label }); }
        original = json!({ "speed": snapshot.speed, "mouse": snapshot.mouse, "acceleration": snapshot.acceleration });
    }

    let current = read();
    {
        let node = tracking(config);
        node["enabled"] = json!(enabled);
        node["sens"] = json!(sens);
        node["dpi"] = json!(dpi);
        node["raw"] = json!(raw);
        node["accel"] = json!(accel);
        node["smooth"] = json!(smooth);
        node["undo_on_close"] = json!(undo);
        node["original"] = original.clone();
        node["pointer_speed"] = json!(speed);
        node["enhance_precision"] = json!(acceleration);
    }
    if crate::config::save(config).is_err() {
        return json!({ "ok": false, "message": "Could not save mouse tracking settings." });
    }

    if !enabled && was_enabled {
        let restored = restore(config);
        if restored["ok"] != json!(true) { return restored; }
        return json!({ "ok": true, "message": "Tracking helper disabled; original Windows mouse settings restored.", "current": restored["current"] });
    }

    if enabled && apply_now {
        let thresholds = [current.mouse[0], current.mouse[1], current.mouse[2]];
        let (ok, label) = write(speed, acceleration, thresholds);
        if !ok { return json!({ "ok": false, "message": label }); }
        return json!({ "ok": true, "message": "Windows pointer settings applied.", "current": label });
    }

    json!({ "ok": true, "message": "Mouse tracking preferences saved.", "current": read().label })
}

pub fn restore(config: &mut Value) -> Value {
    let original = config["movement"]["tracking"]["original"].clone();
    if original.is_null() {
        return json!({ "ok": false, "message": "No original mouse settings have been saved yet." });
    }
    let speed = original["speed"].as_i64().unwrap_or(10).clamp(1, 20) as i32;
    let mouse = original["mouse"].as_array().map(|a| {
        let mut out = [6, 10, 1];
        for (i, v) in a.iter().take(3).enumerate() { out[i] = v.as_i64().unwrap_or(out[i] as i64) as i32; }
        out
    }).unwrap_or([6, 10, 1]);

    unsafe {
        let mut values = mouse;
        let mouse_ok = SystemParametersInfoW(SPI_SETMOUSE, 0, values.as_mut_ptr().cast(), FLAGS) != 0;
        let speed_ok = SystemParametersInfoW(SPI_SETMOUSESPEED, 0, speed as isize as *mut _, FLAGS) != 0;
        if !(mouse_ok && speed_ok) {
            return json!({ "ok": false, "message": "Windows could not restore one or more original mouse settings." });
        }
    }
    {
        let node = tracking(config);
        node["enabled"] = json!(false);
    }
    let _ = crate::config::save(config);
    json!({ "ok": true, "message": "Original mouse settings restored.", "current": read().label })
}

pub fn restore_on_close(config: &mut Value) {
    if !config["movement"]["tracking"]["undo_on_close"].as_bool().unwrap_or(true) { return; }
    if config["movement"]["tracking"]["original"].is_null() { return; }
    let wanted = config["movement"]["tracking"]["enabled"].as_bool().unwrap_or(false);
    let _ = restore(config);
    if let Some(node) = config["movement"]["tracking"].as_object_mut() {
        node.insert("enabled".to_string(), json!(wanted));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn read_reports_plausible_speed() {
        let s = read();
        assert!(s.ok, "{}", s.label);
        assert!((1..=20).contains(&s.speed));
    }
    #[test]
    fn settings_default() {
        let mut c = crate::config::defaults();
        let v = settings(&mut c);
        assert_eq!(v["sens"], json!(1.0));
    }
}
