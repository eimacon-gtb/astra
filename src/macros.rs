//! Macro playback — the three in-game macros the Python build shipped.
//!
//! Each macro is a hotkey plus a fixed input sequence:
//!
//! * Davey  — X, wait, tap Space, left-click. One shot per hotkey press.
//! * Taliyah — F-key spam while the toggle is on (or the hotkey is held).
//! * Lumen  — hold left mouse for a sword-timed interval, repeating.
//!
//! The page owns the settings (hotkey, toggle/hold, enabled, Lumen stage and
//! delays); they live in `config.astra` under `macros`. This module mirrors them
//! in memory so the worker thread never has to take the config lock, and it is
//! the only place that synthesises input for them.
//!
//! Every step re-checks the hotkey so switching a macro off mid-sequence ends
//! it immediately instead of finishing the combo, and stopping the clicker
//! (panic key) stops the macros too.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::bridge::AppState;
use crate::keys;
use crate::win;

#[derive(Clone)]
struct MacroKey {
    hotkey: String,
    mode: String,
    enabled: bool,
}

#[derive(Clone)]
struct Settings {
    davey: MacroKey,
    taliyah: MacroKey,
    lumen: MacroKey,
    lumen_stage: String,
    lumen_stage1_extra: i32,
    lumen_stage2_extra: i32,
}

fn defaults() -> Settings {
    Settings {
        davey: MacroKey {
            hotkey: "f6".into(),
            mode: "toggle".into(),
            enabled: false,
        },
        taliyah: MacroKey {
            hotkey: "f7".into(),
            mode: "toggle".into(),
            enabled: false,
        },
        lumen: MacroKey {
            hotkey: "f8".into(),
            mode: "toggle".into(),
            enabled: false,
        },
        lumen_stage: "stage1".into(),
        lumen_stage1_extra: 0,
        lumen_stage2_extra: 0,
    }
}

fn store() -> &'static Mutex<Settings> {
    static SETTINGS: OnceLock<Mutex<Settings>> = OnceLock::new();
    SETTINGS.get_or_init(|| Mutex::new(defaults()))
}

/// True while the page is capturing a new hotkey, so pressing the old one does
/// not also fire the macro.
static REBINDING: AtomicBool = AtomicBool::new(false);

/// Set the rebinding flag from the UI (so a macro does not fire while its
/// hotkey is being recorded).
pub fn set_rebinding(on: bool) {
    REBINDING.store(on, Ordering::SeqCst);
}
/// Davey's sequence runs on its own thread; this keeps a second press from
/// starting a second combo on top of the first.
static DAVEY_BUSY: AtomicBool = AtomicBool::new(false);

fn text(cfg: &Value, key: &str, fallback: &str) -> String {
    let value = cfg.get(key).and_then(Value::as_str).unwrap_or("").trim();
    if value.is_empty() || value.len() > 48 {
        fallback.to_string()
    } else {
        value.to_ascii_lowercase()
    }
}

fn mode_of(cfg: &Value, key: &str) -> String {
    match cfg.get(key).and_then(Value::as_str) {
        Some("hold") => "hold".into(),
        _ => "toggle".into(),
    }
}

fn flag(cfg: &Value, key: &str, fallback: bool) -> bool {
    cfg.get(key).and_then(Value::as_bool).unwrap_or(fallback)
}

fn clamped(cfg: &Value, key: &str) -> i32 {
    cfg.get(key)
        .and_then(Value::as_i64)
        .unwrap_or(0)
        .clamp(0, 100) as i32
}

/// Mirror the persisted `macros` object into the worker's settings.
pub fn load(config: &Value) {
    let cfg = &config["macros"];
    let mut s = store().lock().unwrap();
    s.davey.hotkey = text(cfg, "davey_hotkey", "f6");
    s.davey.mode = mode_of(cfg, "davey_mode");
    s.davey.enabled = flag(cfg, "davey_enabled", false);
    s.taliyah.hotkey = text(cfg, "taliyah_hotkey", "f7");
    s.taliyah.mode = mode_of(cfg, "taliyah_mode");
    s.taliyah.enabled = flag(cfg, "taliyah_enabled", false);
    s.lumen.hotkey = text(cfg, "lumen_hotkey", "f8");
    s.lumen.mode = mode_of(cfg, "lumen_mode");
    s.lumen.enabled = flag(cfg, "lumen_enabled", false);
    s.lumen_stage = match cfg.get("lumen_stage").and_then(Value::as_str) {
        Some("stage2") => "stage2".into(),
        _ => "stage1".into(),
    };
    s.lumen_stage1_extra = clamped(cfg, "lumen_stage1_extra");
    s.lumen_stage2_extra = clamped(cfg, "lumen_stage2_extra");
}

fn snapshot() -> Settings {
    store().lock().unwrap().clone()
}

/// A hotkey is a `+`-joined chord: `f6`, `1`, `shift+q`.
pub fn parse_hotkey(spec: &str) -> Option<Vec<i32>> {
    let mut keys = Vec::new();
    for token in spec.split('+') {
        let key = vk_from_name(token)?;
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    if keys.is_empty() {
        None
    } else {
        Some(keys)
    }
}

fn vk_from_name(name: &str) -> Option<i32> {
    let lower = name.trim().to_ascii_lowercase().replace(' ', "");
    let vk = match lower.as_str() {
        "mouse4" | "mousebutton4" | "xbutton1" | "xb1" | "back" => 0x05,
        "mouse5" | "mousebutton5" | "xbutton2" | "xb2" | "forward" => 0x06,
        "shift" => 0x10,
        "ctrl" | "control" => 0x11,
        "alt" | "option" => 0x12,
        "cmd" | "win" => 0x5B,
        "space" => 0x20,
        "esc" | "escape" => 0x1B,
        "enter" | "return" => 0x0D,
        "tab" => 0x09,
        "backspace" => 0x08,
        "capslock" => 0x14,
        "pageup" => 0x21,
        "pagedown" => 0x22,
        "insert" => 0x2D,
        "delete" => 0x2E,
        "home" => 0x24,
        "end" => 0x23,
        "left" => 0x25,
        "up" => 0x26,
        "right" => 0x27,
        "down" => 0x28,
        _ => {
            if let Some(rest) = lower.strip_prefix('f') {
                if let Ok(number) = rest.parse::<u32>() {
                    if (1..=24).contains(&number) {
                        return Some(0x70 + number as i32 - 1);
                    }
                }
            }
            let mut chars = lower.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) if c.is_ascii_alphanumeric() => c.to_ascii_uppercase() as i32,
                _ => return None,
            }
        }
    };
    Some(vk)
}

fn is_modifier(vk: i32) -> bool {
    matches!(vk, 0x10 | 0x11 | 0x12 | 0x5B | 0x5C)
}

/// The label the UI shows and stores, e.g. `f6` or `shift+q`.
fn label_for(vk: i32) -> String {
    match vk {
        0x10 => "shift".into(),
        0x11 => "ctrl".into(),
        0x12 => "alt".into(),
        0x1B => "esc".into(),
        _ => keys::vk_name(vk)
            .map(str::to_string)
            .unwrap_or_else(|| format!("0x{vk:x}"))
            .to_ascii_lowercase(),
    }
}

fn chord_of(hotkey: &str) -> Vec<i32> {
    parse_hotkey(hotkey).unwrap_or_default()
}

fn down(keys: &[i32]) -> bool {
    !keys.is_empty() && keys.iter().all(|&vk| win::is_vk_pressed(vk))
}

fn sleep(ms: u64) {
    thread::sleep(Duration::from_millis(ms));
}

/// Poll for a hotkey chord, for the page's rebind button.
///
/// Same shape as `start_rebind`: record each newly pressed key once, then stop
/// 0.65 s after the last press, so a chord can be pressed key by key.
pub fn capture() -> Option<String> {
    REBINDING.store(true, Ordering::SeqCst);
    let captured = capture_inner();
    REBINDING.store(false, Ordering::SeqCst);
    captured
}

fn capture_inner() -> Option<String> {
    let start = Instant::now();
    let mut captured: Vec<i32> = Vec::new();
    let mut last_press: Option<Instant> = None;

    while start.elapsed() < Duration::from_secs(8) {
        for &vk in keys::CAPTURE_VKS {
            if win::is_vk_pressed(vk) && !captured.contains(&vk) {
                captured.push(vk);
                last_press = Some(Instant::now());
            }
        }
        if last_press.is_some_and(|t| t.elapsed() >= Duration::from_millis(650)) {
            break;
        }
        sleep(20);
    }

    if captured.is_empty() {
        return None;
    }
    let (mut modifiers, keys): (Vec<i32>, Vec<i32>) =
        captured.into_iter().partition(|&vk| is_modifier(vk));
    let mut ordered = Vec::new();
    let push_all = |list: Vec<i32>, out: &mut Vec<i32>| {
        for vk in list {
            if !out.contains(&vk) {
                out.push(vk);
            }
        }
    };
    push_all(std::mem::take(&mut modifiers), &mut ordered);
    let keys = keys.into_iter().filter(|k| !ordered.contains(k)).collect();
    push_all(keys, &mut ordered);
    Some(
        ordered
            .iter()
            .map(|&vk| label_for(vk))
            .collect::<Vec<_>>()
            .join("+"),
    )
}

fn validate(hotkey: &str, mode: &str) -> Result<(), String> {
    let cleaned = hotkey.trim().to_ascii_lowercase().replace(' ', "");
    if cleaned.is_empty() || cleaned.len() > 48 {
        return Err("Enter a valid hotkey.".into());
    }
    if parse_hotkey(&cleaned).is_none() {
        return Err("Hotkey format not recognized. Try shift+q or f8.".into());
    }
    if mode != "toggle" && mode != "hold" {
        return Err("Choose Toggle or Hold.".into());
    }
    Ok(())
}

/// Update one of Davey / Taliyah / Lumen. `None` leaves a field alone.
pub fn update(
    name: &str,
    hotkey: Option<&str>,
    mode: Option<&str>,
    enabled: Option<bool>,
) -> Result<Value, String> {
    let slot = match name {
        "davey" => "davey",
        "taliyah" => "taliyah",
        "lumen" => "lumen",
        _ => return Err("Unknown macro.".into()),
    };
    let mut s = store().lock().unwrap();
    let current = match slot {
        "davey" => &mut s.davey,
        "taliyah" => &mut s.taliyah,
        _ => &mut s.lumen,
    };
    if let Some(hotkey) = hotkey {
        let cleaned = hotkey.trim().to_ascii_lowercase().replace(' ', "");
        let next_mode = mode.map(str::to_string).unwrap_or_else(|| current.mode.clone());
        validate(&cleaned, mode.unwrap_or(&next_mode))?;
        current.hotkey = cleaned;
    }
    if let Some(mode) = mode {
        validate(&current.hotkey, mode)?;
        current.mode = mode.to_string();
    }
    if let Some(enabled) = enabled {
        current.enabled = enabled;
    }
    let mut out = json!({
        "ok": true,
        "hotkey": current.hotkey,
        "mode": current.mode,
        "enabled": current.enabled,
    });
    if slot == "lumen" {
        out["stage"] = json!(s.lumen_stage);
        out["stage1_extra"] = json!(s.lumen_stage1_extra);
        out["stage2_extra"] = json!(s.lumen_stage2_extra);
    }
    Ok(out)
}

/// Lumen-only extras: sword stage and the two hold-delay sliders.
pub fn update_lumen(
    stage: Option<&str>,
    stage1_extra: Option<i64>,
    stage2_extra: Option<i64>,
) -> Result<Value, String> {
    let mut s = store().lock().unwrap();
    if let Some(stage) = stage {
        if stage != "stage1" && stage != "stage2" {
            return Err("Choose a sword stage.".into());
        }
        s.lumen_stage = stage.to_string();
    }
    if let Some(value) = stage1_extra {
        s.lumen_stage1_extra = value.clamp(0, 100) as i32;
    }
    if let Some(value) = stage2_extra {
        s.lumen_stage2_extra = value.clamp(0, 100) as i32;
    }
    Ok(json!({
        "ok": true,
        "hotkey": s.lumen.hotkey,
        "mode": s.lumen.mode,
        "enabled": s.lumen.enabled,
        "stage": s.lumen_stage,
        "stage1_extra": s.lumen_stage1_extra,
        "stage2_extra": s.lumen_stage2_extra,
    }))
}

pub fn settings_for(name: &str) -> Value {
    let s = snapshot();
    match name {
        "davey" => json!({
            "hotkey": s.davey.hotkey, "mode": s.davey.mode, "enabled": s.davey.enabled,
        }),
        "taliyah" => json!({
            "ok": true, "hotkey": s.taliyah.hotkey, "mode": s.taliyah.mode, "enabled": s.taliyah.enabled,
        }),
        "lumen" => json!({
            "ok": true, "hotkey": s.lumen.hotkey, "mode": s.lumen.mode, "enabled": s.lumen.enabled,
            "stage": s.lumen_stage, "stage1_extra": s.lumen_stage1_extra, "stage2_extra": s.lumen_stage2_extra,
        }),
        _ => json!({ "ok": false, "message": "Unknown macro." }),
    }
}

/// Davey: one combo per hotkey press, aborting as soon as the hotkey is let go
/// in Hold mode (or the macro is switched off).
fn run_davey(hold_mode: bool, keys: Vec<i32>, state: Arc<AppState>) {
    struct Busy;
    impl Drop for Busy {
        fn drop(&mut self) {
            DAVEY_BUSY.store(false, Ordering::SeqCst);
            win::send_key(0x20, false);
            win::send_key(0x58, false);
        }
    }

    let _busy = Busy;
    let alive = || {
        state.engine.running()
            && (!hold_mode || down(&keys))
            && snapshot().davey.enabled
    };

    if !alive() {
        return;
    }
    win::send_key(0x58, true); // X
    sleep(400);
    if !alive() {
        return;
    }
    win::send_key(0x20, true); // Space
    sleep(30);
    win::send_key(0x20, false);
    if !alive() {
        return;
    }
    win::send_click(win::MouseButton::Left);
    sleep(60);
}

/// Taliyah: tap F as fast as the loop can, matching the Python 8 ms gap.
fn tap_f() {
    win::tap_key(0x46);
    sleep(8);
}

/// Lumen: hold the mouse button for the sword-timed interval, polling the
/// hotkey while held so a second press ends the cycle immediately.
fn hold_lumen(
    hold_mode: bool,
    stage_hold: Duration,
    state: &Arc<AppState>,
    toggle_state: &mut bool,
    last_down: &mut bool,
) {
    win::send_left(true);
    let end_at = Instant::now() + stage_hold;

    while Instant::now() < end_at {
        if !state.engine.running() {
            break;
        }
        let current = snapshot();
        if !current.lumen.enabled {
            *toggle_state = false;
            break;
        }
        let pressed = down(&chord_of(&current.lumen.hotkey));
        if !hold_mode {
            if pressed && !*last_down {
                *toggle_state = !*toggle_state;
            }
            *last_down = pressed;
            if !*toggle_state {
                break;
            }
        } else {
            *last_down = pressed;
            if !pressed {
                *toggle_state = false;
                break;
            }
        }
        sleep(5);
    }

    win::send_left(false);
}

/// Start the worker. It runs for the life of the app and stops with the click
/// engine (the panic key), which is also what switching everything off does.
pub fn spawn(state: Arc<AppState>) {
    if let Ok(cfg) = state.config.lock() {
        load(&cfg);
    }
    thread::spawn(move || {
        let mut last_davey = false;
        let mut taliyah_on = false;
        let mut taliyah_last = false;
        let mut lumen_on = false;
        let mut lumen_last = false;

        while state.engine.running() {
            if REBINDING.load(Ordering::SeqCst) {
                last_davey = false;
                taliyah_last = false;
                lumen_last = false;
                sleep(20);
                continue;
            }

            let s = snapshot();

            // A macro switched off must also lose its running toggle, or it
            // would resume on the next enable without the hotkey being pressed.
            if !s.taliyah.enabled {
                taliyah_on = false;
            }
            if !s.lumen.enabled {
                lumen_on = false;
            }

            // ---- Davey: edge-triggered, one combo at a time ----
            let davey_down = s.davey.enabled && down(&chord_of(&s.davey.hotkey));
            if davey_down && !last_davey && !DAVEY_BUSY.swap(true, Ordering::SeqCst) {
                let keys = chord_of(&s.davey.hotkey);
                let hold_mode = s.davey.mode == "hold";
                let st = Arc::clone(&state);
                thread::spawn(move || run_davey(hold_mode, keys, st));
            }
            last_davey = davey_down;

            // ---- Taliyah: F spam while toggled on / held ----
            let taliyah_down = s.taliyah.enabled && down(&chord_of(&s.taliyah.hotkey));
            if s.taliyah.mode == "toggle" {
                if taliyah_down && !taliyah_last {
                    taliyah_on = !taliyah_on;
                }
            } else {
                taliyah_on = taliyah_down;
            }
            taliyah_last = taliyah_down;
            if taliyah_on && s.taliyah.enabled {
                tap_f();
            }

            // ---- Lumen: sword-timed mouse holds ----
            let lumen_down = s.lumen.enabled && down(&chord_of(&s.lumen.hotkey));
            if s.lumen.mode == "toggle" {
                if lumen_down && !lumen_last {
                    lumen_on = !lumen_on;
                }
            } else {
                lumen_on = lumen_down;
            }
            lumen_last = lumen_down;
            if lumen_on && s.lumen.enabled {
                let (base, extra, span) = if s.lumen_stage == "stage2" {
                    (1.32_f64, s.lumen_stage2_extra, 0.09_f64)
                } else {
                    (1.20_f64, s.lumen_stage1_extra, 0.10_f64)
                };
                let seconds = base + span * extra as f64 / 100.0;
                hold_lumen(
                    s.lumen.mode == "hold",
                    Duration::from_secs_f64(seconds),
                    &state,
                    &mut lumen_on,
                    &mut lumen_last,
                );
            }

            sleep(1);
        }

        // Leaving the mouse button down after the app stops would be the worst
        // possible leftover, so release it unconditionally.
        win::send_left(false);
    });
}
