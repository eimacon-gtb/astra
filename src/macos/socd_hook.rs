//! macOS half of SOCD: a `CGEventTap` on its own run loop.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU64, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use super::{filter, handle_vk, release_all};
use crate::ffi::{self, CGEventRef};
use crate::{permissions, win};

static ACTIVE: AtomicBool = AtomicBool::new(false);
static TAP: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

/// Bumped by every start and stop. A tap thread runs only while its own ticket
/// is current, so an outgoing thread can never disturb a newer one.
static GENERATION: AtomicU64 = AtomicU64::new(0);

pub fn is_active() -> bool {
    ACTIVE.load(Ordering::SeqCst)
}

pub(super) fn send_transition(release: Option<i32>, press: Option<i32>) -> bool {
    release.map_or(true, |vk| win::send_key(vk, false))
        && press.map_or(true, |vk| win::send_key(vk, true))
}

/// Modifiers arrive as "flags changed"; these device bits say which side moved.
fn modifier_bit(code: u16) -> Option<u64> {
    Some(match code {
        59 => 0x0001, // left control
        56 => 0x0002, // left shift
        60 => 0x0004, // right shift
        58 => 0x0020, // left option
        61 => 0x0040, // right option
        62 => 0x2000, // right control
        _ => return None,
    })
}

unsafe extern "C" fn on_event(
    _proxy: *mut c_void,
    kind: u32,
    event: CGEventRef,
    _user: *mut c_void,
) -> CGEventRef {
    if kind == ffi::kCGEventTapDisabledByTimeout || kind == ffi::kCGEventTapDisabledByUserInput {
        // macOS switches a tap off if it was ever slow to answer.
        let tap = TAP.load(Ordering::SeqCst);
        if !tap.is_null() {
            ffi::CGEventTapEnable(tap, true);
        }
        return event;
    }
    if ffi::CGEventGetIntegerValueField(event, ffi::kCGEventSourceUserData) == win::EVENT_TAG {
        return event;
    }

    let code = ffi::CGEventGetIntegerValueField(event, ffi::kCGKeyboardEventKeycode) as u16;
    let down = match kind {
        ffi::kCGEventKeyDown => true,
        ffi::kCGEventKeyUp => false,
        ffi::kCGEventFlagsChanged => match modifier_bit(code) {
            Some(bit) => ffi::CGEventGetFlags(event) & bit != 0,
            None => return event,
        },
        _ => return event,
    };
    match win::vk_from_keycode(code) {
        Some(vk) if handle_vk(vk, down) => std::ptr::null_mut(),
        _ => event,
    }
}

fn tap_thread(ticket: u64, ready: mpsc::Sender<bool>) {
    let mask = 1u64 << ffi::kCGEventKeyDown
        | 1 << ffi::kCGEventKeyUp
        | 1 << ffi::kCGEventFlagsChanged;
    unsafe {
        let tap = ffi::CGEventTapCreate(
            ffi::kCGHIDEventTap,
            ffi::kCGHeadInsertEventTap,
            ffi::kCGEventTapOptionDefault,
            mask,
            on_event,
            std::ptr::null_mut(),
        );
        if tap.is_null() {
            let _ = ready.send(false);
            return;
        }
        let source = ffi::CFMachPortCreateRunLoopSource(std::ptr::null(), tap, 0);
        ffi::CFRunLoopAddSource(ffi::CFRunLoopGetCurrent(), source, ffi::kCFRunLoopDefaultMode);
        ffi::CGEventTapEnable(tap, true);
        TAP.store(tap, Ordering::SeqCst);
        ACTIVE.store(true, Ordering::SeqCst);
        let _ = ready.send(true);

        // Leave as soon as permission is revoked: a tap that outlives its
        // permission can block all keyboard input on the Mac.
        while GENERATION.load(Ordering::SeqCst) == ticket && permissions::granted() {
            ffi::CFRunLoopRunInMode(ffi::kCFRunLoopDefaultMode, 0.05, 0);
        }

        ffi::CGEventTapEnable(tap, false);
        ffi::CFMachPortInvalidate(tap);
        ffi::CFRelease(source);
        ffi::CFRelease(tap);
        if GENERATION.load(Ordering::SeqCst) == ticket {
            TAP.store(std::ptr::null_mut(), Ordering::SeqCst);
            ACTIVE.store(false, Ordering::SeqCst);
        }
    }
}

/// Install the tap. Returns false when macOS refused it.
pub(super) fn start(pairs: Vec<(i32, i32, bool)>) -> bool {
    stop();
    if !permissions::granted() {
        return false;
    }
    if let Ok(mut guard) = filter().lock() {
        guard.pairs = pairs;
        guard.order = 0;
    }

    let ticket = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    let (ready, started) = mpsc::channel();
    std::thread::Builder::new()
        .name("astra-socd-tap".into())
        .spawn(move || tap_thread(ticket, ready))
        .is_ok()
        && started.recv_timeout(Duration::from_millis(600)).unwrap_or(false)
}

pub(super) fn stop() {
    GENERATION.fetch_add(1, Ordering::SeqCst);
    ACTIVE.store(false, Ordering::SeqCst);
    TAP.store(std::ptr::null_mut(), Ordering::SeqCst);
    release_all();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs permission to control the computer: `cargo test -- --ignored tap_starts`.
    #[test]
    #[ignore]
    fn tap_starts_and_stops() {
        assert!(start(vec![(0x41, 0x44, true)]));
        assert!(is_active());
        stop();
        assert!(!is_active());
    }
}
