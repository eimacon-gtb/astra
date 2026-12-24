//! Input and scheduling on macOS, with the same function names `win.rs` has on
//! Windows so the click engine and macros stay shared.
//!
//! Hotkeys are stored as Windows virtual-key codes everywhere (config files
//! move between platforms), and are translated to Mac key codes only here.

use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};

use crate::ffi::{self, CGPoint};
use crate::permissions;

/// Stamped on every event Astra sends, so the SOCD filter can tell its own
/// events from the physical keyboard.
pub const EVENT_TAG: i64 = 0x4153_5452_41; // "ASTRA"

/// Buttons and keys Astra is holding right now, released on exit.
static HELD_BUTTONS: AtomicU8 = AtomicU8::new(0);
static HELD_KEYS: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(0)];

struct Source(*mut std::ffi::c_void);

impl Source {
    fn new() -> Self {
        unsafe {
            let source = ffi::CGEventSourceCreate(ffi::kCGEventSourceStateCombinedSession);
            if !source.is_null() {
                ffi::CGEventSourceSetUserData(source, EVENT_TAG);
                // By default macOS ignores the real mouse for 250 ms after a
                // synthetic event, which would freeze aiming while clicking.
                ffi::CGEventSourceSetLocalEventsSuppressionInterval(source, 0.0);
            }
            Source(source)
        }
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { ffi::CFRelease(self.0) };
        }
    }
}

thread_local! {
    static SOURCE: Source = Source::new();
}

fn cursor() -> Option<CGPoint> {
    unsafe {
        let event = ffi::CGEventCreate(std::ptr::null_mut());
        if event.is_null() {
            return None;
        }
        let at = ffi::CGEventGetLocation(event);
        ffi::CFRelease(event);
        Some(at)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MouseButton {
    Left,
    Middle,
    Right,
}

impl MouseButton {
    pub fn from_str(name: &str) -> Self {
        match name.trim().to_ascii_lowercase().as_str() {
            "middle" => MouseButton::Middle,
            "right" => MouseButton::Right,
            _ => MouseButton::Left,
        }
    }

    /// `(down event, up event, button number)`
    fn events(self) -> (u32, u32, u32) {
        match self {
            MouseButton::Left => (1, 2, 0),
            MouseButton::Right => (3, 4, 1),
            MouseButton::Middle => (25, 26, 2),
        }
    }
}

fn post_button(button: MouseButton, down: bool) -> bool {
    let (down_kind, up_kind, number) = button.events();
    let Some(at) = cursor() else { return false };
    let posted = SOURCE.with(|source| unsafe {
        let event =
            ffi::CGEventCreateMouseEvent(source.0, if down { down_kind } else { up_kind }, at, number);
        if event.is_null() {
            return false;
        }
        ffi::CGEventSetIntegerValueField(event, ffi::kCGMouseEventClickState, 1);
        ffi::CGEventPost(ffi::kCGHIDEventTap, event);
        ffi::CFRelease(event);
        true
    });
    if posted {
        if down {
            HELD_BUTTONS.fetch_or(1 << number, Ordering::SeqCst);
        } else {
            HELD_BUTTONS.fetch_and(!(1 << number), Ordering::SeqCst);
        }
    }
    posted
}

pub fn send_transition(button: MouseButton, down: bool) -> bool {
    // A release always goes out, even if permission was revoked mid-click.
    (!down || permissions::granted()) && post_button(button, down)
}

pub fn send_click(button: MouseButton) -> bool {
    send_transition(button, true) && send_transition(button, false)
}

pub fn send_left(down: bool) -> bool {
    if !down && HELD_BUTTONS.load(Ordering::SeqCst) & 1 == 0 {
        // Nothing of ours is held, so do not interrupt the user's own drag.
        return true;
    }
    send_transition(MouseButton::Left, down)
}

pub fn send_key(vk: i32, down: bool) -> bool {
    if down && !permissions::granted() {
        return false;
    }
    let Some(&code) = keycodes(vk).first() else { return false };
    let slot = &HELD_KEYS[(code / 64) as usize];
    let bit = 1u64 << (code % 64);
    let posted = SOURCE.with(|source| unsafe {
        let event = ffi::CGEventCreateKeyboardEvent(source.0, code, down);
        if event.is_null() {
            return false;
        }
        ffi::CGEventPost(ffi::kCGHIDEventTap, event);
        ffi::CFRelease(event);
        true
    });
    if posted {
        if down {
            slot.fetch_or(bit, Ordering::SeqCst);
        } else {
            slot.fetch_and(!bit, Ordering::SeqCst);
        }
    }
    posted
}

pub fn tap_key(vk: i32) -> bool {
    send_key(vk, true) && send_key(vk, false)
}

/// Let go of anything Astra still holds, so quitting mid-click cannot leave a
/// button or key stuck.
pub fn release_held() {
    for button in [MouseButton::Left, MouseButton::Right, MouseButton::Middle] {
        if HELD_BUTTONS.load(Ordering::SeqCst) & (1 << button.events().2) != 0 {
            post_button(button, false);
        }
    }
    for code in 0..128u16 {
        if HELD_KEYS[(code / 64) as usize].load(Ordering::SeqCst) & (1 << (code % 64)) != 0 {
            if let Some(vk) = vk_from_keycode(code) {
                send_key(vk, false);
            }
        }
    }
}

/// True while the physical key is down. Reads the hardware state, so it works
/// while the game has focus.
pub fn is_vk_pressed(vk: i32) -> bool {
    keycodes(vk)
        .iter()
        .any(|&code| unsafe { ffi::CGEventSourceKeyState(ffi::kCGEventSourceStateHIDSystem, code) })
}

/// Give the click thread a real-time slot, the macOS equivalent of
/// `THREAD_PRIORITY_TIME_CRITICAL`. It asks for 0.5 ms of CPU within 1 ms.
pub fn set_time_critical() -> bool {
    let ms = crate::timer::ticks_per_ms();
    let mut policy = libc::thread_time_constraint_policy {
        period: 0,
        computation: (ms / 2.0) as u32,
        constraint: ms as u32,
        preemptible: 1,
    };
    set_policy(
        libc::THREAD_TIME_CONSTRAINT_POLICY as u32,
        (&mut policy as *mut libc::thread_time_constraint_policy).cast(),
        4,
    )
}

pub fn restore_normal_priority() -> bool {
    let mut policy = 0i32;
    set_policy(libc::THREAD_STANDARD_POLICY as u32, &mut policy, 0)
}

fn set_policy(flavor: u32, policy: *mut i32, count: u32) -> bool {
    unsafe {
        let thread = libc::pthread_mach_thread_np(libc::pthread_self());
        libc::thread_policy_set(thread, flavor, policy, count) == 0
    }
}

/// Windows raises its global timer rate here; macOS timers are already precise.
pub fn time_begin_period() {}
pub fn time_end_period() {}

/// Raising another process's priority needs root on macOS.
pub fn set_process_priority(_name: &str, _high: bool) -> bool {
    false
}

/// Windows virtual-key code and the Mac key codes it stands for. Generic
/// modifiers match either side of the keyboard; the first code is the one sent.
const KEYS: &[(i32, &[u16])] = &[
    (0x41, &[0]), (0x53, &[1]), (0x44, &[2]), (0x46, &[3]), (0x48, &[4]), (0x47, &[5]),
    (0x5A, &[6]), (0x58, &[7]), (0x43, &[8]), (0x56, &[9]), (0x42, &[11]), (0x51, &[12]),
    (0x57, &[13]), (0x45, &[14]), (0x52, &[15]), (0x59, &[16]), (0x54, &[17]), (0x4F, &[31]),
    (0x55, &[32]), (0x49, &[34]), (0x50, &[35]), (0x4C, &[37]), (0x4A, &[38]), (0x4B, &[40]),
    (0x4E, &[45]), (0x4D, &[46]),
    (0x31, &[18]), (0x32, &[19]), (0x33, &[20]), (0x34, &[21]), (0x36, &[22]), (0x35, &[23]),
    (0x39, &[25]), (0x37, &[26]), (0x38, &[28]), (0x30, &[29]),
    (0xBB, &[24]), (0xBD, &[27]), (0xDD, &[30]), (0xDB, &[33]), (0xDE, &[39]), (0xBA, &[41]),
    (0xDC, &[42]), (0xBC, &[43]), (0xBF, &[44]), (0xBE, &[47]), (0xC0, &[50]),
    (0x0D, &[36, 76]), (0x09, &[48]), (0x20, &[49]), (0x08, &[51]), (0x1B, &[53]),
    (0x14, &[57]), (0x2D, &[114]), (0x24, &[115]), (0x21, &[116]), (0x2E, &[117]),
    (0x23, &[119]), (0x22, &[121]),
    (0x25, &[123]), (0x27, &[124]), (0x28, &[125]), (0x26, &[126]),
    (0xA0, &[56]), (0xA1, &[60]), (0xA2, &[59]), (0xA3, &[62]), (0xA4, &[58]), (0xA5, &[61]),
    (0x5B, &[55, 54]), (0x10, &[56, 60]), (0x11, &[59, 62]), (0x12, &[58, 61]),
    (0x70, &[122]), (0x71, &[120]), (0x72, &[99]), (0x73, &[118]), (0x74, &[96]), (0x75, &[97]),
    (0x76, &[98]), (0x77, &[100]), (0x78, &[101]), (0x79, &[109]), (0x7A, &[103]), (0x7B, &[111]),
    (0x7C, &[105]), (0x7D, &[107]), (0x7E, &[113]), (0x7F, &[106]), (0x80, &[64]), (0x81, &[79]),
    (0x82, &[80]), (0x83, &[90]),
];

pub fn keycodes(vk: i32) -> &'static [u16] {
    KEYS.iter().find(|(key, _)| *key == vk).map(|(_, codes)| *codes).unwrap_or(&[])
}

/// The side-specific virtual key for a Mac key code.
pub fn vk_from_keycode(code: u16) -> Option<i32> {
    KEYS.iter().find(|(_, codes)| codes.contains(&code)).map(|(vk, _)| *vk)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_capturable_key_has_a_mac_key_code() {
        for &vk in crate::keys::CAPTURE_VKS {
            // Pause does not exist on a Mac keyboard.
            assert!(vk == 0x13 || !keycodes(vk).is_empty(), "no key code for {vk:#x}");
        }
    }

    #[test]
    fn modifiers_match_both_sides_and_map_back_to_one() {
        assert_eq!(keycodes(0x10), &[56, 60]);
        assert_eq!(vk_from_keycode(56), Some(0xA0));
        assert_eq!(vk_from_keycode(60), Some(0xA1));
        assert_eq!(vk_from_keycode(0), Some(0x41));
    }

    #[test]
    fn the_click_thread_can_become_real_time_and_go_back() {
        std::thread::spawn(|| {
            assert!(set_time_critical());
            assert!(restore_normal_priority());
        })
        .join()
        .unwrap();
    }

    /// Needs permission to control the computer, so it only runs on request:
    /// `cargo test -- --ignored posted_input`. It sends real input.
    #[test]
    #[ignore]
    fn posted_input_reaches_the_system() {
        #[link(name = "ApplicationServices", kind = "framework")]
        extern "C" {
            fn CGEventSourceCounterForEventType(state: i32, kind: u32) -> u32;
        }
        assert!(permissions::granted(), "this process may not control the computer");
        let count = |kind| unsafe {
            CGEventSourceCounterForEventType(ffi::kCGEventSourceStateCombinedSession, kind)
        };
        let wait = || std::thread::sleep(std::time::Duration::from_millis(200));

        let (downs, ups) = (count(25), count(26));
        for _ in 0..10 {
            assert!(send_click(MouseButton::Middle));
        }
        wait();
        assert_eq!((count(25) - downs, count(26) - ups), (10, 10));

        let keys = count(ffi::kCGEventKeyDown);
        assert!(tap_key(0x82)); // F19: bound to nothing
        wait();
        assert_eq!(count(ffi::kCGEventKeyDown) - keys, 1);
    }
}
