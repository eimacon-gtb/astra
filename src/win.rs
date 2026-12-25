use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Media::{timeBeginPeriod, timeEndPeriod};
use windows_sys::Win32::System::Threading::{THREAD_PRIORITY_NORMAL, THREAD_PRIORITY_TIME_CRITICAL};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, ReleaseCapture, SendInput, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_LEFTDOWN,
    MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_RIGHTDOWN,
    MOUSEEVENTF_RIGHTUP, MOUSEINPUT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetWindowLongPtrW, IsIconic, PostMessageW, SendMessageW, SetWindowPos, ShowWindow, GWL_EXSTYLE,
    HTCAPTION, HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SW_HIDE,
    SW_MINIMIZE, SW_SHOWNOACTIVATE, WM_CLOSE, WM_NCLBUTTONDOWN, WS_EX_TOPMOST,
};

pub fn work_area() -> (i32, i32, i32, i32) {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETWORKAREA};
    let mut rect = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    let ok = unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut rect as *mut RECT).cast(), 0) };
    if ok == 0 { return (0, 0, 0, 0); }
    (rect.left, rect.top, rect.right - rect.left, rect.bottom - rect.top)
}

pub fn minimize(raw: isize) {
    unsafe { ShowWindow(raw as HWND, SW_MINIMIZE); }
}
pub fn restore(raw: isize) {
    if raw == 0 { return; }
    unsafe { ShowWindow(raw as HWND, SW_SHOWNOACTIVATE); }
}
pub fn is_minimized(raw: isize) -> bool {
    raw != 0 && unsafe { IsIconic(raw as HWND) != 0 }
}
pub fn close_window(raw: isize) {
    unsafe { PostMessageW(raw as HWND, WM_CLOSE, 0, 0); }
}
pub fn hide_window(raw: isize) {
    if raw == 0 { return; }
    unsafe { ShowWindow(raw as HWND, SW_HIDE); }
}
pub fn is_topmost(raw: isize) -> bool {
    if raw == 0 { return false; }
    unsafe { GetWindowLongPtrW(raw as HWND, GWL_EXSTYLE) & WS_EX_TOPMOST as isize != 0 }
}
pub fn set_topmost(raw: isize, on: bool) {
    unsafe {
        SetWindowPos(raw as HWND, if on { HWND_TOPMOST } else { HWND_NOTOPMOST }, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}
pub fn start_drag(raw: isize) {
    unsafe {
        ReleaseCapture();
        SendMessageW(raw as HWND, WM_NCLBUTTONDOWN, HTCAPTION as usize, 0);
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MouseButton { Left, Middle, Right }
impl MouseButton {
    pub fn from_str(name: &str) -> Self {
        match name.trim().to_ascii_lowercase().as_str() {
            "middle" => MouseButton::Middle,
            "right" => MouseButton::Right,
            _ => MouseButton::Left,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self { MouseButton::Left => "left", MouseButton::Middle => "middle", MouseButton::Right => "right" }
    }
    fn flags(self) -> (u32, u32) {
        match self {
            MouseButton::Left => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
            MouseButton::Middle => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP),
            MouseButton::Right => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
        }
    }
}
pub fn send_click(button: MouseButton) -> bool {
    let (down, up) = button.flags();
    let mut input_down = INPUT { r#type: INPUT_MOUSE, Anonymous: unsafe { std::mem::zeroed() } };
    input_down.Anonymous.mi = MOUSEINPUT { dx: 0, dy: 0, mouseData: 0, dwFlags: down, time: 0, dwExtraInfo: 0 };
    let mut input_up = INPUT { r#type: INPUT_MOUSE, Anonymous: unsafe { std::mem::zeroed() } };
    input_up.Anonymous.mi = MOUSEINPUT { dx: 0, dy: 0, mouseData: 0, dwFlags: up, time: 0, dwExtraInfo: 0 };
    let events = [input_down, input_up];
    unsafe { SendInput(2, events.as_ptr(), std::mem::size_of::<INPUT>() as i32) == 2 }
}
pub fn send_transition(button: MouseButton, down: bool) -> bool {
    let (d, u) = button.flags();
    let flag = if down { d } else { u };
    let mut input = INPUT { r#type: INPUT_MOUSE, Anonymous: unsafe { std::mem::zeroed() } };
    input.Anonymous.mi = MOUSEINPUT { dx: 0, dy: 0, mouseData: 0, dwFlags: flag, time: 0, dwExtraInfo: 0 };
    unsafe { SendInput(1, &input, std::mem::size_of::<INPUT>() as i32) == 1 }
}
pub fn is_vk_pressed(vk: i32) -> bool {
    unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 }
}
pub fn set_time_critical() -> bool {
    set_thread_priority(THREAD_PRIORITY_TIME_CRITICAL)
}
pub fn restore_normal_priority() -> bool {
    set_thread_priority(THREAD_PRIORITY_NORMAL)
}
fn set_thread_priority(level: i32) -> bool {
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority};
    unsafe { SetThreadPriority(GetCurrentThread(), level) != 0 }
}
pub fn time_begin_period() { unsafe { timeBeginPeriod(1); } }
pub fn time_end_period() { unsafe { timeEndPeriod(1); } }

pub fn memory_status() -> (u64, u64, u64, u32) {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut ms = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        dwMemoryLoad: 0,
        ullTotalPhys: 0,
        ullAvailPhys: 0,
        ullTotalPageFile: 0,
        ullAvailPageFile: 0,
        ullTotalVirtual: 0,
        ullAvailVirtual: 0,
        ullAvailExtendedVirtual: 0,
    };
    unsafe { GlobalMemoryStatusEx(&mut ms); }
    let total = ms.ullTotalPhys;
    let avail = ms.ullAvailPhys;
    let used = total.saturating_sub(avail);
    (total / 1024 / 1024, used / 1024 / 1024, avail / 1024 / 1024, ms.dwMemoryLoad)
}

pub fn trim_working_sets() -> u32 {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::ProcessStatus::EmptyWorkingSet;
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA};
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap == INVALID_HANDLE_VALUE { return 0; }
    let mut pe = PROCESSENTRY32W::default();
    pe.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
    let mut count = 0u32;
    unsafe {
        if Process32FirstW(snap, &mut pe) != 0 {
            loop {
                let h: HANDLE = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA, 0, pe.th32ProcessID);
                if !h.is_null() {
                    if EmptyWorkingSet(h) != 0 { count += 1; }
                    CloseHandle(h);
                }
                if Process32NextW(snap, &mut pe) == 0 { break; }
            }
        }
        CloseHandle(snap);
    }
    count
}

pub fn set_process_priority(name: &str, high: bool) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, SetPriorityClass, HIGH_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS, PROCESS_SET_INFORMATION,
    };
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap == INVALID_HANDLE_VALUE { return false; }
    let mut pe = PROCESSENTRY32W::default();
    pe.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
    let target = name.to_ascii_lowercase();
    let mut ok = false;
    unsafe {
        if Process32FirstW(snap, &mut pe) != 0 {
            loop {
                let exe = String::from_utf16_lossy(&pe.szExeFile);
                let exe = exe.trim_end_matches('\0').to_ascii_lowercase();
                if exe == target || exe.trim_end_matches(".exe") == target.trim_end_matches(".exe") {
                    let h: HANDLE = OpenProcess(PROCESS_SET_INFORMATION, 0, pe.th32ProcessID);
                    if !h.is_null() {
                        let cls = if high { HIGH_PRIORITY_CLASS } else { NORMAL_PRIORITY_CLASS };
                        if SetPriorityClass(h, cls) != 0 { ok = true; }
                        CloseHandle(h);
                    }
                }
                if Process32NextW(snap, &mut pe) == 0 { break; }
            }
        }
        CloseHandle(snap);
    }
    ok
}

/// Send one left-button transition (Nile compat).
pub fn send_left(is_down: bool) -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP};
    let flag = if is_down { MOUSEEVENTF_LEFTDOWN } else { MOUSEEVENTF_LEFTUP };
    let mut input = INPUT { r#type: INPUT_MOUSE, Anonymous: unsafe { std::mem::zeroed() } };
    input.Anonymous.mi = MOUSEINPUT { dx: 0, dy: 0, mouseData: 0, dwFlags: flag, time: 0, dwExtraInfo: 0 };
    unsafe { SendInput(1, &input, std::mem::size_of::<INPUT>() as i32) == 1 }
}

fn key_event(vk: i32, is_down: bool) -> Option<INPUT> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        MapVirtualKeyW, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE,
        INPUT_KEYBOARD,
    };
    let scan = unsafe { MapVirtualKeyW(vk as u32, 0) };
    if scan == 0 { return None; }
    let mut flags = KEYEVENTF_SCANCODE;
    if matches!(vk, 0x21..=0x28 | 0x2D | 0x2E | 0xA3 | 0xA5) { flags |= KEYEVENTF_EXTENDEDKEY; }
    if !is_down { flags |= KEYEVENTF_KEYUP; }
    let mut payload: INPUT_0 = unsafe { std::mem::zeroed() };
    payload.ki = KEYBDINPUT { wVk: 0, wScan: scan as u16, dwFlags: flags, time: 0, dwExtraInfo: 0 };
    Some(INPUT { r#type: INPUT_KEYBOARD, Anonymous: payload })
}

pub fn send_key(vk: i32, is_down: bool) -> bool {
    let Some(event) = key_event(vk, is_down) else { return false; };
    unsafe { SendInput(1, &event, std::mem::size_of::<INPUT>() as i32) == 1 }
}

pub fn tap_key(vk: i32) -> bool {
    let (Some(down), Some(up)) = (key_event(vk, true), key_event(vk, false)) else { return false; };
    let events = [down, up];
    unsafe { SendInput(2, events.as_ptr(), std::mem::size_of::<INPUT>() as i32) == events.len() as u32 }
}
