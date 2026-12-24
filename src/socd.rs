//! SOCD / Snap Tap — a port of the Python low-level keyboard filter.
//!
//! "SOCD" (simultaneous opposite cardinal directions) is the input-cleaning
//! rule that keyboard firmware such as QMK implements: when two opposite keys
//! are held, one of them is suppressed. It is used to test how an application
//! handles opposing direction input, and it is the same transform leverless
//! controllers apply in hardware.
//!
//! How it works: a `WH_KEYBOARD_LL` hook installed on a dedicated
//! message-pumping thread swallows the *physical* events for configured keys,
//! then every state transition is re-synthesised with `SendInput` using scan
//! codes. Applications therefore always see exactly one direction held.

use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use windows_sys::Win32::Foundation::{HINSTANCE, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    MapVirtualKeyW, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx,
    KBDLLHOOKSTRUCT, LLKHF_INJECTED, MSG, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_QUIT,
    WM_SYSKEYDOWN, WM_SYSKEYUP,
};

/// Installing a low-level hook is a handful of local syscalls; if Windows has
/// not accepted it by now it is not going to. The old two seconds only ever
/// made a failed toggle feel frozen.
const HOOK_TIMEOUT_MS: u64 = 600;

/// Set while a toggle owns the hook, so a double click cannot queue a second
/// install behind the first (which used to double the visible delay).
fn toggling() -> &'static AtomicBool {
    static TOGGLING: AtomicBool = AtomicBool::new(false);
    &TOGGLING
}

/// Clears the toggle flag on every exit path, including a panic.
struct ToggleGuard;

impl Drop for ToggleGuard {
    fn drop(&mut self) {
        toggling().store(false, Ordering::SeqCst);
    }
}

fn hook_handle() -> &'static AtomicIsize {
    static HOOK: AtomicIsize = AtomicIsize::new(0);
    &HOOK
}

fn hook_thread_id() -> &'static AtomicU32 {
    static THREAD: AtomicU32 = AtomicU32::new(0);
    &THREAD
}

fn active_flag() -> &'static AtomicBool {
    static ACTIVE: AtomicBool = AtomicBool::new(false);
    &ACTIVE
}

/// Ownership ticket for the hook thread.
///
/// Every install/uninstall bumps this. A hook thread only writes the shared
/// handle/flag/cell while its own ticket is still the current one, so a thread
/// that is on its way out can never clear the state of a newer thread.
///
/// Without this, a fast off→on toggle had the outgoing thread run its cleanup
/// *after* the new hook was already live: it unhooked the shared handle (which
/// by then held the new hook) and set `active` to false. The filter kept
/// running while the app believed it was off, so the switch offered "enable"
/// again and there was no way back to a clean state.
fn generation() -> &'static AtomicU64 {
    static GENERATION: AtomicU64 = AtomicU64::new(1);
    &GENERATION
}

/// True while `ticket` is still the most recent install.
fn owns(ticket: u64) -> bool {
    generation().load(Ordering::SeqCst) == ticket
}

/// How long a held key can go without any event before a fresh press for it is
/// treated as proof that its release was lost. Windows auto-repeat never leaves
/// a gap this wide (the slowest repeat rate is 400 ms), so holding a key with
/// repeat on cannot trip it.
const STALE_PRESS: Duration = Duration::from_millis(1200);

#[derive(Clone, Copy, PartialEq, Eq)]
struct KeyState {
    down: bool,
    order: u64,
    /// When the hook last saw an event for this key, used to spot a release
    /// Windows never delivered.
    last: Option<Instant>,
}

struct Filter {
    pairs: Vec<(i32, i32, bool)>, // (left vk, right vk, last-input-wins)
    pressed: Vec<(i32, KeyState)>,
    output: Vec<((i32, i32), i32)>,
    order: u64,
}

fn filter() -> &'static Mutex<Filter> {
    static FILTER: OnceLock<Mutex<Filter>> = OnceLock::new();
    FILTER.get_or_init(|| {
        Mutex::new(Filter {
            pairs: Vec::new(),
            pressed: Vec::new(),
            output: Vec::new(),
            order: 0,
        })
    })
}

/// A/D/W/S are always filtered; the rules and custom pairs come from config.
fn build_pairs(horizontal_last: bool, vertical_last: bool, custom: &[String]) -> Vec<(i32, i32, bool)> {
    let mut pairs = vec![
        (0x41, 0x44, horizontal_last), // A / D
        (0x57, 0x53, vertical_last),   // W / S
    ];
    for pair in custom.chunks(2) {
        if pair.len() == 2 {
            if let (Some(a), Some(b)) = (key_to_vk(&pair[0]), key_to_vk(&pair[1])) {
                pairs.push((a, b, horizontal_last));
            }
        }
    }
    pairs
}

/// Key name -> virtual-key code. Letters map to their uppercase VK regardless
/// of Shift/Caps Lock, exactly as the Python build did.
pub fn key_to_vk(key: &str) -> Option<i32> {
    let key = key.trim().to_ascii_lowercase();
    Some(match key.as_str() {
        "left" => 0x25,
        "up" => 0x26,
        "right" => 0x27,
        "down" => 0x28,
        "space" => 0x20,
        "left shift" => 0xA0,
        "right shift" => 0xA1,
        "left ctrl" => 0xA2,
        "right ctrl" => 0xA3,
        "left alt" => 0xA4,
        "right alt" => 0xA5,
        "tab" => 0x09,
        "enter" => 0x0D,
        "escape" => 0x1B,
        "backspace" => 0x08,
        single if single.len() == 1 => {
            let ch = single.chars().next().unwrap().to_ascii_uppercase();
            if ch.is_ascii_alphabetic() || ch.is_ascii_digit() {
                ch as i32
            } else {
                return None;
            }
        }
        _ => return None,
    })
}

/// Build one scan-code keyboard event.
fn build_input(vk: i32, is_down: bool) -> Option<INPUT> {
    let scan = unsafe { MapVirtualKeyW(vk as u32, 0) };
    if scan == 0 {
        return None;
    }

    let mut flags = KEYEVENTF_SCANCODE;
    // Arrows, Insert/Delete and the right-side modifiers carry the extended prefix.
    if matches!(vk, 0x21..=0x28 | 0x2D | 0x2E | 0xA3 | 0xA5) {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if !is_down {
        flags |= KEYEVENTF_KEYUP;
    }

    let mut input: INPUT = unsafe { std::mem::zeroed() };
    input.r#type = INPUT_KEYBOARD;
    // A union cannot use struct-update syntax; zero it, then write the variant.
    let mut payload: INPUT_0 = unsafe { std::mem::zeroed() };
    payload.ki = KEYBDINPUT {
        wVk: 0,
        wScan: scan as u16,
        dwFlags: flags,
        time: 0,
        dwExtraInfo: 0,
    };
    input.Anonymous = payload;
    Some(input)
}

/// Send one transition, or a release immediately followed by a press.
///
/// Both events go into a single `SendInput` so Windows inserts them back to
/// back and the app still sees a real up/down edge. The previous version slept
/// 12 ms between the two *inside* the low-level hook, which stalled every key
/// on the machine on each direction swap and made dropped events - and with
/// them stuck directions - more likely.
fn send_transition(release: Option<i32>, press: Option<i32>) -> bool {
    let mut events: Vec<INPUT> = Vec::with_capacity(2);
    if let Some(vk) = release {
        match build_input(vk, false) {
            Some(event) => events.push(event),
            None => return false,
        }
    }
    if let Some(vk) = press {
        match build_input(vk, true) {
            Some(event) => events.push(event),
            None => return false,
        }
    }
    if events.is_empty() {
        return true;
    }

    let sent = unsafe {
        SendInput(
            events.len() as u32,
            events.as_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        )
    };
    sent == events.len() as u32
}

fn state_of(filter: &Filter, vk: i32) -> KeyState {
    filter
        .pressed
        .iter()
        .find(|(key, _)| *key == vk)
        .map(|(_, state)| *state)
        .unwrap_or(KeyState {
            down: false,
            order: 0,
            last: None,
        })
}

/// What a single physical transition turns into.
///
/// Kept separate from the hook so the decision can be tested without sending
/// real keyboard input.
#[derive(Debug, PartialEq, Eq)]
struct Action {
    /// True when the physical event must not reach the foreground window.
    swallow: bool,
    /// Direction to release before anything else is pressed.
    release: Option<i32>,
    /// Direction to press once the release has landed.
    press: Option<i32>,
}

impl Action {
    fn pass_through() -> Action {
        Action { swallow: false, release: None, press: None }
    }

    fn swallow_only() -> Action {
        Action { swallow: true, release: None, press: None }
    }
}

fn resolve(filter: &mut Filter, vk: i32, is_down: bool) -> Action {
    let Some(&(left, right, last_wins)) = filter
        .pairs
        .iter()
        .find(|(a, b, _)| *a == vk || *b == vk)
    else {
        return Action::pass_through();
    };

    // Record the physical state, keeping a press counter for the rule.
    let mut state = state_of(filter, vk);

    // A press for a key we already believe is held, long after the last event
    // for it, cannot be keyboard auto-repeat: Windows repeats every few
    // milliseconds. It means the release never reached the hook (Windows
    // dropped the event, or the callback was briefly not serviced), which left
    // the app holding a direction until the key was tapped again. Drop the
    // hold here so the press below re-asserts it with a clean up/down edge.
    let mut stale_hold: Option<i32> = None;
    if is_down
        && state.down
        && state.last.map_or(false, |seen| seen.elapsed() > STALE_PRESS)
    {
        if let Some((_, held)) = filter
            .output
            .iter()
            .find(|((a, b), _)| (*a, *b) == (left, right))
        {
            stale_hold = Some(*held);
        }
        filter.output.retain(|((a, b), _)| (*a, *b) != (left, right));
        state.down = false;
    }

    if is_down {
        if !state.down {
            filter.order += 1;
            state.order = filter.order;
        }
        state.down = true;
    } else {
        state.down = false;
    }
    state.last = Some(Instant::now());
    match filter.pressed.iter_mut().find(|(key, _)| *key == vk) {
        Some((_, slot)) => *slot = state,
        None => filter.pressed.push((vk, state)),
    }

    let down_keys: Vec<i32> = [left, right]
        .into_iter()
        .filter(|key| state_of(filter, *key).down)
        .collect();

    let desired: Option<i32> = match down_keys.len() {
        0 => None,
        1 => Some(down_keys[0]),
        // Both held: "last input wins" keeps the newest press, "first input
        // wins" keeps the oldest.
        _ => {
            let pick = if last_wins {
                down_keys.iter().copied().max_by_key(|key| state_of(filter, *key).order)
            } else {
                down_keys.iter().copied().min_by_key(|key| state_of(filter, *key).order)
            };
            pick
        }
    };

    let current = filter
        .output
        .iter()
        .find(|((a, b), _)| (*a, *b) == (left, right))
        .map(|(_, vk)| *vk);

    // Nothing of ours is holding this pair, so the release is still the other
    // app's to see: filtering started while the key was already down (turning
    // SOCD on mid-move, or Nile starting with a key held). Swallowing it left
    // the game holding a direction that nothing would ever release, which is the
    // "key stays stuck until I tap it again" bug.
    if !is_down && current.is_none() {
        return Action::pass_through();
    }

    if current == desired {
        return Action::swallow_only();
    }

    let mut action = Action { swallow: true, release: None, press: None };
    if let Some(held) = stale_hold {
        // Release what the app is still holding before the fresh press.
        action.release = Some(held);
    }
    if let Some(current) = current {
        filter.output.retain(|((a, b), _)| (*a, *b) != (left, right));
        action.release = Some(current);
    }
    if let Some(desired) = desired {
        filter.output.push(((left, right), desired));
        action.press = Some(desired);
    }
    action
}

/// Resolve one physical transition. Returns true when the physical event must be
/// swallowed instead of reaching the foreground window.
fn handle_vk(vk: i32, is_down: bool) -> bool {
    let Ok(mut guard) = filter().lock() else {
        return false;
    };

    let action = resolve(&mut guard, vk, is_down);

    if action.release.is_some() || action.press.is_some() {
        let mut sent = send_transition(action.release, action.press);
        if !sent {
            // SendInput refuses while the foreground window is changing, so one
            // immediate retry covers the common case.
            std::thread::yield_now();
            sent = send_transition(action.release, action.press);
        }

        if !sent {
            // Bookkeeping has to match what the foreground app actually got.
            if let Some(press) = action.press {
                guard.output.retain(|(_, held)| *held != press);
            }
            if let Some(release) = action.release {
                // The app is still holding this direction. Keep our record of
                // the hold so a later release can still free it, and let a
                // physical key-up through so nothing stays stuck.
                let pair = guard
                    .pairs
                    .iter()
                    .find(|(a, b, _)| *a == release || *b == release)
                    .map(|(a, b, _)| (*a, *b));
                if let Some(pair) = pair {
                    if !guard.output.iter().any(|(held, _)| *held == pair) {
                        guard.output.push((pair, release));
                    }
                }
                if !is_down {
                    return false;
                }
            }
        }
    }

    action.swallow
}

fn release_all() {
    if let Ok(mut guard) = filter().lock() {
        let outputs: Vec<i32> = guard.output.iter().map(|(_, vk)| *vk).collect();
        for vk in outputs {
            send_transition(Some(vk), None);
        }
        guard.output.clear();
        guard.pressed.clear();
    }
}

unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let info = &*(lparam as *const KBDLLHOOKSTRUCT);
        // Our own SendInput events are injected; let them through untouched.
        if info.flags & LLKHF_INJECTED == 0 {
            let vk = info.vkCode as i32;
            let handled = match wparam as u32 {
                WM_KEYDOWN | WM_SYSKEYDOWN => handle_vk(vk, true),
                WM_KEYUP | WM_SYSKEYUP => handle_vk(vk, false),
                _ => false,
            };
            if handled {
                return 1; // swallow the physical event
            }
        }
    }
    CallNextHookEx(hook_handle().load(Ordering::Relaxed) as _, code, wparam, lparam)
}

fn hook_thread(ticket: u64) {
    let tid = unsafe { GetCurrentThreadId() };
    if owns(ticket) {
        hook_thread_id().store(tid, Ordering::SeqCst);
    }

    let module = unsafe {
        windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null())
    };
    let hook = unsafe {
        SetWindowsHookExW(
            WH_KEYBOARD_LL,
            Some(hook_proc),
            module as HINSTANCE,
            0,
        )
    };

    if hook.is_null() {
        if owns(ticket) {
            active_flag().store(false, Ordering::SeqCst);
            hook_thread_id().store(0, Ordering::SeqCst);
        }
        eprintln!("[Nile SOCD] SetWindowsHookExW failed; SOCD stays off.");
        return;
    }

    if owns(ticket) {
        hook_handle().store(hook as isize, Ordering::SeqCst);
        active_flag().store(true, Ordering::SeqCst);
    } else {
        // A newer toggle took over while this thread was starting; stand down
        // rather than run a hook nobody is tracking.
        unsafe { UnhookWindowsHookEx(hook) };
        return;
    }
    if std::env::var_os("NILE_DEBUG").is_some() {
        eprintln!("[Nile SOCD] keyboard hook installed (thread {tid})");
    }

    // Drain the thread queue. The hook is only serviced while this loop runs,
    // and WM_QUIT (posted by stop()) is what ends it.
    let mut msg: MSG = unsafe { std::mem::zeroed() };
    loop {
        let result = unsafe { GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) };
        if result <= 0 {
            break;
        }
    }

    // Unhook *this* thread's handle, never the shared cell: by now it may point
    // at a newer thread's hook.
    unsafe { UnhookWindowsHookEx(hook) };
    if owns(ticket) {
        // Clear `active` before the id, so a waiter that sees id == 0 also sees
        // a settled flag instead of the two disagreeing for a moment.
        active_flag().store(false, Ordering::SeqCst);
        hook_handle().store(0, Ordering::SeqCst);
        hook_thread_id().store(0, Ordering::SeqCst);
    }
}

pub fn is_active() -> bool {
    active_flag().load(Ordering::SeqCst)
}

/// Install the hook. Returns false when Windows refused it.
fn start(pairs: Vec<(i32, i32, bool)>) -> bool {
    stop();
    if let Ok(mut guard) = filter().lock() {
        guard.pairs = pairs;
        guard.pressed.clear();
        guard.output.clear();
        guard.order = 0;
    }

    let ticket = generation().fetch_add(1, Ordering::SeqCst) + 1;
    if std::thread::Builder::new()
        .name("nile-socd-hook".into())
        .spawn(move || hook_thread(ticket))
        .is_err()
    {
        return false;
    }

    // Wait for the hook thread to report success instead of assuming it worked.
    //
    // The id is 0 both before the thread starts and after it gives up, so a
    // plain `id == 0` check returned failure on a perfectly good toggle if the
    // scheduler had not run the new thread yet. Track the transition instead:
    // once the id has been seen, a later 0 is the thread exiting, not starting.
    let deadline = std::time::Instant::now() + Duration::from_millis(HOOK_TIMEOUT_MS);
    let mut started = false;
    while std::time::Instant::now() < deadline {
        if is_active() {
            return true;
        }
        if hook_thread_id().load(Ordering::SeqCst) != 0 {
            started = true;
        } else if started {
            return false;
        }
        // 1 ms, not 15: the reply usually lands on the first tick, and the
        // caller (and the switch) is waiting on it.
        std::thread::sleep(Duration::from_millis(1));
    }
    is_active()
}

pub fn stop() {
    release_all();
    // Take ownership away from whatever thread is running first: from here on
    // it is not allowed to touch the shared state, so its cleanup cannot race
    // with the install that follows.
    generation().fetch_add(1, Ordering::SeqCst);

    let tid = hook_thread_id().load(Ordering::SeqCst);
    if tid != 0 {
        unsafe {
            PostThreadMessageW(tid, WM_QUIT, 0, 0);
        }
        // Give the hook thread a moment to finish its message loop.
        for _ in 0..100 {
            if hook_thread_id().load(Ordering::SeqCst) == 0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    // The thread no longer owns the flags, so clear them here.
    hook_handle().store(0, Ordering::SeqCst);
    active_flag().store(false, Ordering::SeqCst);
    hook_thread_id().store(0, Ordering::SeqCst);
}

pub fn shutdown() {
    stop();
}

// ---------------------------------------------------------------------------
// Config-backed API
// ---------------------------------------------------------------------------

fn socd_node(config: &mut Value) -> &mut Value {
    if !config["movement"].is_object() {
        config["movement"] = json!({});
    }
    if !config["movement"]["socd"].is_object() {
        config["movement"]["socd"] = json!({
            "enabled": false, "active": false,
            "horizontal_rule": "last", "vertical_rule": "last", "custom_pairs": []
        });
    }
    &mut config["movement"]["socd"]
}

fn rules(config: &Value) -> (bool, bool, Vec<String>) {
    let node = &config["movement"]["socd"];
    let horizontal_last = node["horizontal_rule"].as_str().unwrap_or("last") != "first";
    let vertical_last = node["vertical_rule"].as_str().unwrap_or("last") != "first";
    let mut custom = Vec::new();
    if let Some(pairs) = node["custom_pairs"].as_array() {
        for pair in pairs {
            let (Some(a), Some(b)) = (
                pair.get(0).and_then(Value::as_str),
                pair.get(1).and_then(Value::as_str),
            ) else {
                continue;
            };
            custom.push(a.to_string());
            custom.push(b.to_string());
        }
    }
    (horizontal_last, vertical_last, custom)
}

pub fn settings(config: &Mutex<Value>) -> Value {
    let Ok(guard) = config.lock() else {
        return json!({ "enabled": false, "active": false });
    };
    let node = &guard["movement"]["socd"];
    json!({
        "enabled": node["enabled"].as_bool().unwrap_or(false),
        "active": is_active(),
        "horizontal_rule": node["horizontal_rule"].as_str().unwrap_or("last"),
        "vertical_rule": node["vertical_rule"].as_str().unwrap_or("last"),
        "custom_pairs": node["custom_pairs"].clone(),
    })
}

pub fn set_enabled(config: &Mutex<Value>, enabled: bool) -> Value {
    // A toggle is already in flight: report the live state rather than
    // stacking another hook install behind it.
    if toggling().swap(true, Ordering::SeqCst) {
        let active = is_active();
        return json!({
            "ok": true, "enabled": active, "active": active, "busy": true,
            "message": "SOCD is still switching…",
        });
    }
    let _guard = ToggleGuard;

    let pairs = {
        let Ok(mut guard) = config.lock() else {
            return json!({ "ok": false, "message": "Could not read SOCD settings." });
        };
        let (h, v, custom) = rules(&guard);
        let pairs = build_pairs(h, v, &custom);
        {
            let node = socd_node(&mut guard);
            node["enabled"] = json!(enabled);
            node["active"] = json!(enabled);
        }
        // Snapshot, release the lock, then let the writer thread fsync. Doing
        // the save inline held the mutex across a disk sync, so the UI poll and
        // the next toggle both stalled behind it.
        let snapshot = guard.clone();
        drop(guard);
        crate::config::save_async(snapshot);
        pairs
    };

    if !enabled {
        stop();
        return json!({
            "ok": true, "enabled": false, "active": false,
            "message": "SOCD disabled; normal keyboard input restored.",
        });
    }

    if !start(pairs) {
        // Never leave a hook installed behind a failed toggle: it would keep
        // filtering keys while the app reports SOCD as off.
        stop();
        if let Ok(mut guard) = config.lock() {
            {
                let node = socd_node(&mut guard);
                node["enabled"] = json!(false);
                node["active"] = json!(false);
            }
            let snapshot = guard.clone();
            drop(guard);
            crate::config::save_async(snapshot);
        }
        return json!({
            "ok": false, "enabled": false, "active": false,
            "message": "SOCD could not start its Windows keyboard hook.",
        });
    }

    json!({
        "ok": true, "enabled": true, "active": true,
        "message": "SOCD enabled. Directional inputs are now being processed.",
    })
}

const ALLOWED: [&str; 10] = [
    "left shift",
    "right shift",
    "left ctrl",
    "right ctrl",
    "left alt",
    "right alt",
    "tab",
    "enter",
    "escape",
    "backspace",
];
const SIMPLE: [&str; 5] = ["left", "right", "up", "down", "space"];

fn valid_key(key: &str) -> bool {
    if key.is_empty() {
        return false;
    }
    if ALLOWED.contains(&key) || SIMPLE.contains(&key) {
        return true;
    }
    key.len() == 1
        && key
            .chars()
            .next()
            .map(|c| c.is_ascii_alphanumeric())
            .unwrap_or(false)
}

/// Validate the UI payload. Split out from `set_settings` so the rules can be
/// tested without touching the real keyboard hook or the config file.
fn parse_settings(payload: &Value) -> Result<(String, String, Vec<Vec<String>>), String> {
    if !payload.is_object() {
        return Err("Invalid SOCD settings.".to_string());
    }

    let horizontal = match payload["horizontal_rule"].as_str().unwrap_or("last") {
        "first" => "first".to_string(),
        _ => "last".to_string(),
    };
    let vertical = match payload["vertical_rule"].as_str().unwrap_or("last") {
        "first" => "first".to_string(),
        _ => "last".to_string(),
    };

    let raw = payload["custom_pairs"].as_array().cloned().unwrap_or_default();
    if raw.len() > 12 {
        return Err("Use up to 12 custom key pairs.".to_string());
    }

    let mut pairs: Vec<Vec<String>> = Vec::new();
    let mut used: Vec<String> = vec!["a".into(), "d".into(), "w".into(), "s".into()];

    for entry in raw {
        let (Some(a), Some(b)) = (
            entry.get(0).and_then(Value::as_str),
            entry.get(1).and_then(Value::as_str),
        ) else {
            return Err("Invalid custom key pair.".to_string());
        };
        let a = a.trim().to_ascii_lowercase();
        let b = b.trim().to_ascii_lowercase();
        if a.is_empty() && b.is_empty() {
            continue;
        }
        if !valid_key(&a) || !valid_key(&b) {
            return Err("One of the custom keys is unsupported.".to_string());
        }
        if a == b || used.contains(&a) || used.contains(&b) {
            return Err("Each custom key must be unique and cannot use A/D/W/S.".to_string());
        }
        used.push(a.clone());
        used.push(b.clone());
        pairs.push(vec![a, b]);
    }

    Ok((horizontal, vertical, pairs))
}

pub fn set_settings(config: &Mutex<Value>, payload: &Value) -> Value {
    let (horizontal, vertical, pairs) = match parse_settings(payload) {
        Ok(parsed) => parsed,
        Err(message) => return json!({ "ok": false, "message": message }),
    };

    let was_active = is_active();
    let new_pairs = build_pairs(horizontal == "last", vertical == "last", &flatten(&pairs));

    {
        let Ok(mut guard) = config.lock() else {
            return json!({ "ok": false, "message": "Could not save SOCD settings to config.nile." });
        };
        let active = guard["movement"]["socd"]["enabled"]
            .as_bool()
            .unwrap_or(false);
        {
            let node = socd_node(&mut guard);
            node["horizontal_rule"] = json!(horizontal);
            node["vertical_rule"] = json!(vertical);
            node["custom_pairs"] = json!(pairs);
            node["enabled"] = json!(active);
            node["active"] = json!(active);
        }
        let snapshot = guard.clone();
        drop(guard);
        crate::config::save_async(snapshot);
    }

    if was_active {
        start(new_pairs);
    }

    json!({ "ok": true, "message": "SOCD settings saved." })
}

fn flatten(pairs: &[Vec<String>]) -> Vec<String> {
    pairs.iter().flatten().cloned().collect()
}

/// Re-arm SOCD on launch when the user left it enabled.
pub fn restore_startup(config: &Mutex<Value>) {
    let Ok(guard) = config.lock() else { return };
    let enabled = guard["movement"]["socd"]["enabled"]
        .as_bool()
        .unwrap_or(false);
    let (h, v, custom) = rules(&guard);
    drop(guard);
    if enabled {
        start(build_pairs(h, v, &custom));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_names_map_to_virtual_keys() {
        assert_eq!(key_to_vk("a"), Some(0x41));
        assert_eq!(key_to_vk("Q"), Some(0x51));
        assert_eq!(key_to_vk("1"), Some(0x31));
        assert_eq!(key_to_vk("left"), Some(0x25));
        assert_eq!(key_to_vk("left shift"), Some(0xA0));
        assert_eq!(key_to_vk("f13"), None);
    }

    fn test_filter(last_wins: bool) -> Filter {
        Filter {
            pairs: build_pairs(last_wins, last_wins, &[]),
            pressed: Vec::new(),
            output: Vec::new(),
            order: 0,
        }
    }

    const A: i32 = 0x41;
    const D: i32 = 0x44;

    #[test]
    fn a_tap_presses_then_releases() {
        let mut f = test_filter(true);
        let down = resolve(&mut f, A, true);
        assert_eq!(down, Action { swallow: true, release: None, press: Some(A) });
        let up = resolve(&mut f, A, false);
        assert_eq!(up, Action { swallow: true, release: Some(A), press: None });
        assert!(f.output.is_empty());
    }

    #[test]
    fn holding_both_keeps_one_direction() {
        let mut f = test_filter(true);
        resolve(&mut f, A, true);
        let swap = resolve(&mut f, D, true);
        assert_eq!(swap, Action { swallow: true, release: Some(A), press: Some(D) });
        // Releasing D while A is still held hands the direction back to A.
        let back = resolve(&mut f, D, false);
        assert_eq!(back, Action { swallow: true, release: Some(D), press: Some(A) });
        assert_eq!(resolve(&mut f, A, false), Action { swallow: true, release: Some(A), press: None });
    }

    #[test]
    fn auto_repeat_does_not_re_send() {
        let mut f = test_filter(true);
        resolve(&mut f, A, true);
        // Windows repeats WM_KEYDOWN while a key is held; that must not produce
        // another press or a release.
        assert_eq!(resolve(&mut f, A, true), Action::swallow_only());
        assert_eq!(f.output, vec![((A, D), A)]);
    }

    #[test]
    fn a_release_nile_never_pressed_passes_through() {
        // Filtering turned on while A was already down: Nile holds nothing for
        // this pair, so the release belongs to the app. Swallowing it here is
        // what left the game stuck holding the direction.
        let mut f = test_filter(true);
        let up = resolve(&mut f, A, false);
        assert_eq!(up, Action::pass_through());
    }

    #[test]
    fn a_stale_release_after_swallowing_still_passes() {
        // Both directions were pressed and released through Nile; nothing is
        // held, so a stray release is passed on rather than eaten.
        let mut f = test_filter(true);
        resolve(&mut f, A, true);
        resolve(&mut f, A, false);
        assert_eq!(resolve(&mut f, A, false), Action::pass_through());
    }

    #[test]
    fn a_lost_release_is_repaired_by_the_next_press() {
        // The hook saw A go down, then Windows dropped the key-up. Without a
        // repair the app holds A until the key is tapped a second time.
        let mut f = test_filter(true);
        resolve(&mut f, A, true);
        assert_eq!(f.output, vec![((0x41, 0x44), A)]);
        for (key, state) in f.pressed.iter_mut() {
            if *key == A {
                state.last = Some(Instant::now() - Duration::from_secs(5));
            }
        }

        // A fresh press long after the last event is not auto-repeat, so it
        // releases the stuck hold and re-presses: one clean up/down edge.
        assert_eq!(
            resolve(&mut f, A, true),
            Action { swallow: true, release: Some(A), press: Some(A) }
        );
        assert_eq!(resolve(&mut f, A, false), Action { swallow: true, release: Some(A), press: None });
    }

    #[test]
    fn fast_auto_repeat_is_not_mistaken_for_a_lost_release() {
        let mut f = test_filter(true);
        resolve(&mut f, A, true);
        // Windows repeats a held key every few milliseconds. None of those may
        // release and re-press, or holding a direction would stutter.
        for _ in 0..50 {
            assert_eq!(resolve(&mut f, A, true), Action::swallow_only());
        }
        assert_eq!(f.output, vec![((0x41, 0x44), A)]);
    }

    #[test]
    fn builtin_pairs_come_first() {
        let pairs = build_pairs(true, false, &[]);
        assert_eq!(pairs[0], (0x41, 0x44, true));
        assert_eq!(pairs[1], (0x57, 0x53, false));
    }

    #[test]
    fn custom_pairs_use_the_horizontal_rule() {
        let pairs = build_pairs(false, true, &["q".into(), "e".into()]);
        assert_eq!(pairs[2], (0x51, 0x45, false));
    }

    #[test]
    fn key_validation_rejects_unsupported_names() {
        assert!(valid_key("a"));
        assert!(valid_key("space"));
        assert!(valid_key("left ctrl"));
        assert!(!valid_key(""));
        assert!(!valid_key("f7"));
        assert!(!valid_key("ctrl+shift"));
    }

    #[test]
    fn settings_validation_accepts_pairs_and_normalises_rules() {
        let (h, v, pairs) = parse_settings(&json!({
            "horizontal_rule": "FIRST",
            "vertical_rule": "nonsense",
            "custom_pairs": [["q", "e"]],
        }))
        .expect("payload should validate");
        assert_eq!(h, "last", "unrecognised rules fall back to last-input");
        assert_eq!(v, "last");
        assert_eq!(pairs, vec![vec!["q".to_string(), "e".to_string()]]);

        let (h, _, _) = parse_settings(&json!({
            "horizontal_rule": "first",
            "vertical_rule": "last",
            "custom_pairs": [],
        }))
        .expect("payload should validate");
        assert_eq!(h, "first");
    }

    #[test]
    fn settings_validation_rejects_bad_pairs() {
        // Duplicate of a built-in direction.
        assert!(parse_settings(&json!({
            "horizontal_rule": "last", "vertical_rule": "last",
            "custom_pairs": [["a", "e"]],
        }))
        .is_err());
        // Same key on both sides.
        assert!(parse_settings(&json!({
            "horizontal_rule": "last", "vertical_rule": "last",
            "custom_pairs": [["q", "q"]],
        }))
        .is_err());
        // Reused across pairs.
        assert!(parse_settings(&json!({
            "horizontal_rule": "last", "vertical_rule": "last",
            "custom_pairs": [["q", "e"], ["q", "r"]],
        }))
        .is_err());
        // Unsupported key name.
        assert!(parse_settings(&json!({
            "horizontal_rule": "last", "vertical_rule": "last",
            "custom_pairs": [["f9", "e"]],
        }))
        .is_err());
        // Empty pairs are dropped rather than rejected.
        let (_, _, pairs) = parse_settings(&json!({
            "horizontal_rule": "last", "vertical_rule": "last",
            "custom_pairs": [["", ""]],
        }))
        .expect("empty pair should be ignored");
        assert!(pairs.is_empty());
    }
}
