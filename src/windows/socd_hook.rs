//! Windows half of SOCD: a `WH_KEYBOARD_LL` hook on a message-pumping thread,
//! with `SendInput` scan codes for the re-synthesised events.

use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU64, Ordering};
use std::time::Duration;

use super::{filter, handle_vk, release_all};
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
pub(super) fn send_transition(release: Option<i32>, press: Option<i32>) -> bool {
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
        eprintln!("[Astra SOCD] SetWindowsHookExW failed; SOCD stays off.");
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
    if std::env::var_os("ASTRA_DEBUG").is_some() {
        eprintln!("[Astra SOCD] keyboard hook installed (thread {tid})");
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
pub(super) fn start(pairs: Vec<(i32, i32, bool)>) -> bool {
    stop();
    if let Ok(mut guard) = filter().lock() {
        guard.pairs = pairs;
        guard.pressed.clear();
        guard.output.clear();
        guard.order = 0;
    }

    let ticket = generation().fetch_add(1, Ordering::SeqCst) + 1;
    if std::thread::Builder::new()
        .name("astra-socd-hook".into())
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

pub(super) fn stop() {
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
