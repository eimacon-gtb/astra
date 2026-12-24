//! Astra Setup / Uninstall.
//!
//! One file does both jobs: run as AstraSetup.exe it installs Astra for the
//! current user, run as Uninstall.exe (or with --uninstall) it removes it.
//! No administrator rights are needed because everything lives under the
//! user's own AppData folders and HKEY_CURRENT_USER.

#![windows_subsystem = "windows"]

use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tao::dpi::{LogicalSize, PhysicalPosition};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::WindowBuilder;
use windows_sys::Win32::Foundation::{ERROR_SUCCESS, HWND, RECT};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_WRITE, REG_DWORD, REG_SZ,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    PostMessageW, SendMessageW, ShowWindow, SystemParametersInfoW, HTCAPTION, SW_MINIMIZE,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, WM_CLOSE, WM_NCLBUTTONDOWN, SPI_GETWORKAREA,
};
use wry::WebViewBuilder;

const APP_EXE: &[u8] = include_bytes!("../../dist/Astra.exe");
const WEB_HTML: &str = include_str!("../../installer/installer.html");
const WEB_CSS: &str = include_str!("../../installer/installer.css");
const SHARED_CSS: &str = include_str!("../../web/styles.css");
const WEB_JS: &str = include_str!("../../installer/installer.js");

const APP_NAME: &str = "Astra";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const UNINSTALL_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Astra";
const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn install_dir() -> PathBuf {
    std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("Programs")
        .join(APP_NAME)
}

fn app_data_dir() -> PathBuf {
    std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."))
        .join(APP_NAME)
}

fn app_icon() -> Option<tao::window::Icon> {
    const SIZE: u32 = 128;
    let bytes = include_bytes!("../../assets/icon-128.rgba");
    tao::window::Icon::from_rgba(bytes.to_vec(), SIZE, SIZE).ok()
}

/* ============================== Window helpers ============================== */

fn polish_window(hwnd: isize) {
    use windows_sys::Win32::Graphics::Dwm::*;
    let pref: i32 = 2; // DWMWCP_ROUND
    unsafe { DwmSetWindowAttribute(hwnd as _, 33, &pref as *const _ as _, 4); }
    let none: u32 = 0xFFFFFFFE;
    unsafe { DwmSetWindowAttribute(hwnd as _, 34, &none as *const _ as _, 4); }
    #[repr(C)]
    struct Margins { cxLeftWidth: i32, cxRightWidth: i32, cyTopHeight: i32, cyBottomHeight: i32 }
    let m = Margins { cxLeftWidth: 0, cxRightWidth: 0, cyTopHeight: 0, cyBottomHeight: 1 };
    unsafe { DwmExtendFrameIntoClientArea(hwnd as _, &m as *const _ as _); }
}

fn work_area() -> (i32, i32, i32, i32) {
    let mut rect = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    let ok = unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut rect as *mut RECT).cast(), 0) };
    if ok == 0 { return (0, 0, 0, 0); }
    (rect.left, rect.top, rect.right - rect.left, rect.bottom - rect.top)
}

fn minimize_window(raw: isize) {
    if raw != 0 { unsafe { ShowWindow(raw as HWND, SW_MINIMIZE); } }
}

fn close_window(raw: isize) {
    if raw != 0 { unsafe { PostMessageW(raw as HWND, WM_CLOSE, 0, 0); } }
}

fn start_drag(raw: isize) {
    if raw == 0 { return; }
    unsafe {
        windows_sys::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
        SendMessageW(raw as HWND, WM_NCLBUTTONDOWN, HTCAPTION as usize, 0);
    }
}

/* ============================== Registry helpers ============================== */

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

struct RegKey(HKEY);

impl Drop for RegKey {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { RegCloseKey(self.0) };
        }
    }
}

fn reg_create(subkey: &str) -> Result<RegKey, String> {
    let path = wide(subkey);
    let mut handle: HKEY = std::ptr::null_mut();
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            path.as_ptr(),
            0,
            std::ptr::null_mut(),
            0,
            KEY_WRITE,
            std::ptr::null(),
            &mut handle,
            std::ptr::null_mut(),
        )
    };
    if status != ERROR_SUCCESS || handle.is_null() {
        return Err(format!("Windows refused to open a registry key (error {status})."));
    }
    Ok(RegKey(handle))
}

fn reg_set_sz(key: &RegKey, name: &str, value: &str) -> Result<(), String> {
    let n = wide(name);
    let v = wide(value);
    let status = unsafe {
        RegSetValueExW(key.0, n.as_ptr(), 0, REG_SZ, v.as_ptr() as *const u8, (v.len() * 2) as u32)
    };
    if status != ERROR_SUCCESS {
        Err(format!("Windows refused to save the {name} entry (error {status})."))
    } else {
        Ok(())
    }
}

fn reg_set_dword(key: &RegKey, name: &str, value: u32) -> Result<(), String> {
    let n = wide(name);
    let v = value;
    let status = unsafe {
        RegSetValueExW(key.0, n.as_ptr(), 0, REG_DWORD, &v as *const u32 as *const u8, 4)
    };
    if status != ERROR_SUCCESS {
        Err(format!("Windows refused to save the {name} entry (error {status})."))
    } else {
        Ok(())
    }
}

fn reg_delete_tree(subkey: &str) {
    let path = wide(subkey);
    unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, path.as_ptr()); }
}

fn reg_delete_run_value(name: &str) {
    let path = wide(RUN_KEY);
    let mut handle: HKEY = std::ptr::null_mut();
    let status = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, path.as_ptr(), 0, KEY_WRITE, &mut handle) };
    if status != ERROR_SUCCESS || handle.is_null() { return; }
    let key = RegKey(handle);
    let n = wide(name);
    unsafe { RegDeleteValueW(key.0, n.as_ptr()); }
}

/// Today as YYYYMMDD, the format the uninstall registry expects.
fn today_stamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0) as i64;
    let z = secs / 86400 + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}{m:02}{d:02}")
}

fn write_uninstall_registry(dir: &Path) -> Result<(), String> {
    let key = reg_create(UNINSTALL_KEY)?;
    let exe = dir.join("Astra.exe");
    let uninstaller = dir.join("Uninstall.exe");
    let uninstaller_size = std::fs::metadata(&uninstaller).map(|m| m.len()).unwrap_or(0);
    let size_kb = ((APP_EXE.len() as u64 + uninstaller_size) / 1024).max(1) as u32;
    reg_set_sz(&key, "DisplayName", APP_NAME)?;
    reg_set_sz(&key, "DisplayVersion", VERSION)?;
    reg_set_sz(&key, "Publisher", APP_NAME)?;
    reg_set_sz(&key, "InstallLocation", &dir.display().to_string())?;
    reg_set_sz(&key, "DisplayIcon", &format!("{},0", exe.display()))?;
    reg_set_sz(&key, "UninstallString", &format!("\"{}\"", uninstaller.display()))?;
    reg_set_sz(&key, "InstallDate", &today_stamp())?;
    reg_set_dword(&key, "NoModify", 1)?;
    reg_set_dword(&key, "NoRepair", 1)?;
    reg_set_dword(&key, "EstimatedSize", size_kb)?;
    Ok(())
}

/* ============================== System helpers ============================== */

fn run_hidden(program: &str, args: &[&str]) -> Result<(), String> {
    let output = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("{e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(if err.is_empty() {
            format!("exit code {:?}", output.status.code())
        } else {
            err
        })
    }
}

fn ps_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

fn create_shortcuts(dir: &Path) -> Result<(), String> {
    let exe = ps_quote(&dir.join("Astra.exe").display().to_string());
    let work = ps_quote(&dir.display().to_string());
    let icon = ps_quote(&format!("{},0", dir.join("Astra.exe").display()));
    let script = format!(
        "$ErrorActionPreference='Stop'; $ws=New-Object -ComObject WScript.Shell; \
         foreach($f in @([Environment]::GetFolderPath('Desktop'),[Environment]::GetFolderPath('Programs'))){{ \
         $s=$ws.CreateShortcut((Join-Path $f 'Astra.lnk')); $s.TargetPath={exe}; \
         $s.WorkingDirectory={work}; $s.IconLocation={icon}; $s.Description='Astra'; $s.Save() }}"
    );
    run_hidden(
        "powershell.exe",
        &["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &script],
    )
    .map_err(|e| format!("Could not create the Astra shortcuts: {e}"))
}

fn remove_shortcuts() {
    let script = "$ws=New-Object -ComObject WScript.Shell; \
        foreach($f in @([Environment]::GetFolderPath('Desktop'),[Environment]::GetFolderPath('Programs'))){ \
        $p=Join-Path $f 'Astra.lnk'; if(Test-Path -LiteralPath $p){ Remove-Item -LiteralPath $p -Force } }";
    let _ = run_hidden(
        "powershell.exe",
        &["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script],
    );
}

fn kill_astra() {
    let _ = Command::new("taskkill")
        .args(["/IM", "Astra.exe", "/F"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .status();
    std::thread::sleep(Duration::from_millis(320));
}

fn same_file(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| {
        std::fs::canonicalize(p)
            .unwrap_or_else(|_| p.to_path_buf())
            .to_string_lossy()
            .replace('/', "\\")
            .to_ascii_lowercase()
    };
    norm(a) == norm(b)
}

/* ============================== Install / Uninstall ============================== */

fn do_install(tx: &dyn Fn(u32, u32, &str)) -> Result<(), String> {
    let dir = install_dir();
    tx(6, 0, "Preparing…");
    kill_astra();
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    std::thread::sleep(Duration::from_millis(220));

    tx(20, 1, "Copying Astra.exe…");
    let app_exe = dir.join("Astra.exe");
    std::fs::write(&app_exe, APP_EXE)
        .map_err(|e| format!("Could not copy Astra.exe. Close Astra and try again. ({e})"))?;
    std::thread::sleep(Duration::from_millis(320));

    tx(40, 1, "Copying Uninstall.exe…");
    let uninstaller = dir.join("Uninstall.exe");
    let me = std::env::current_exe().map_err(|e| format!("Could not find setup file: {e}"))?;
    if !same_file(&me, &uninstaller) {
        std::fs::copy(&me, &uninstaller)
            .map_err(|e| format!("Could not copy Uninstall.exe: {e}"))?;
    }
    std::thread::sleep(Duration::from_millis(260));

    tx(58, 2, "Creating shortcuts…");
    create_shortcuts(&dir)?;
    std::thread::sleep(Duration::from_millis(220));

    tx(78, 2, "Registering with Windows…");
    write_uninstall_registry(&dir)?;
    std::thread::sleep(Duration::from_millis(240));

    tx(92, 3, "Finishing up…");
    std::thread::sleep(Duration::from_millis(260));
    Ok(())
}

fn do_uninstall(remove_data: bool, tx: &dyn Fn(u32, u32, &str)) -> Result<bool, String> {
    let dir = install_dir();
    tx(6, 0, "Closing Astra…");
    kill_astra();
    std::thread::sleep(Duration::from_millis(240));

    tx(24, 1, "Removing shortcuts…");
    remove_shortcuts();
    reg_delete_run_value(APP_NAME);
    std::thread::sleep(Duration::from_millis(240));

    tx(48, 2, "Deleting app files…");
    reg_delete_tree(UNINSTALL_KEY);
    let me = std::env::current_exe().ok();
    if dir.is_dir() {
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() {
                    if let Some(me) = me.as_deref() {
                        if same_file(&path, me) { continue; }
                    }
                    let _ = std::fs::remove_file(&path);
                }
            }
        }
    }
    std::thread::sleep(Duration::from_millis(260));

    if remove_data {
        let data = app_data_dir();
        if data.is_dir() {
            std::fs::remove_dir_all(&data)
                .map_err(|e| format!("Could not remove the Astra settings folder: {e}"))?;
        }
    }

    tx(80, 3, "Finishing up…");
    std::thread::sleep(Duration::from_millis(280));
    Ok(remove_data)
}

/// Delete the running Uninstall.exe and its folder a moment after we exit.
fn schedule_cleanup(dir: &Path) {
    let Ok(me) = std::env::current_exe() else { return; };
    let norm = |p: &Path| p.to_string_lossy().replace('/', "\\").to_ascii_lowercase();
    let me_s = norm(&me);
    let dir_s = norm(dir);
    if !me_s.starts_with(&dir_s) {
        return;
    }
    let script = format!(
        "/C ping 127.0.0.1 -n 4 >nul & del /f /q \"{}\" & rd /s /q \"{}\"",
        me.display(),
        dir.display()
    );
    let _ = Command::new("cmd")
        .raw_arg(&script)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

/* ============================== IPC ============================== */

pub enum UserEvent {
    Reply { id: u64, payload: String },
    Progress { payload: String },
}

fn send_reply(proxy: &EventLoopProxy<UserEvent>, id: u64, payload: String) {
    let _ = proxy.send_event(UserEvent::Reply { id, payload });
}

fn send_progress(proxy: &EventLoopProxy<UserEvent>, percent: u32, step: u32, label: &str) {
    let payload = serde_json::json!({ "percent": percent, "step": step, "label": label }).to_string();
    let _ = proxy.send_event(UserEvent::Progress { payload });
}

struct Shared {
    hwnd: AtomicIsize,
    busy: AtomicBool,
    cleanup_pending: AtomicBool,
    uninstall_mode: bool,
}

fn handle_request(
    body: &str,
    shared: &Arc<Shared>,
    proxy: &EventLoopProxy<UserEvent>,
) {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(body) else { return; };
    let Some(id) = v.get("id").and_then(|x| x.as_u64()) else { return; };
    let method = v.get("method").and_then(|x| x.as_str()).unwrap_or("");
    let args = v.get("args").cloned().unwrap_or(serde_json::Value::Null);

    match method {
        "info" => {
            let dir = install_dir();
            let data = app_data_dir();
            let payload = serde_json::json!({
                "version": VERSION,
                "installDir": dir.display().to_string(),
                "dataDir": data.display().to_string(),
                "installed": dir.join("Astra.exe").is_file(),
                "uninstall": shared.uninstall_mode,
            })
            .to_string();
            send_reply(proxy, id, payload);
        }
        "minimize" => {
            minimize_window(shared.hwnd.load(Ordering::Relaxed));
            send_reply(proxy, id, "true".into());
        }
        "drag" => {
            start_drag(shared.hwnd.load(Ordering::Relaxed));
            send_reply(proxy, id, "true".into());
        }
        "close" => {
            if shared.busy.load(Ordering::Relaxed) { return; }
            send_reply(proxy, id, "true".into());
            close_window(shared.hwnd.load(Ordering::Relaxed));
        }
        "launch" => {
            if shared.busy.swap(true, Ordering::Relaxed) { return; }
            let exe = install_dir().join("Astra.exe");
            let payload = if !exe.is_file() {
                shared.busy.store(false, Ordering::Relaxed);
                serde_json::json!({ "ok": false, "message": "Astra.exe was not found in the install folder." }).to_string()
            } else {
                match Command::new(&exe)
                    .current_dir(install_dir())
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                {
                    Ok(_) => {
                        send_reply(proxy, id, serde_json::json!({ "ok": true }).to_string());
                        std::thread::sleep(Duration::from_millis(180));
                        close_window(shared.hwnd.load(Ordering::Relaxed));
                        return;
                    }
                    Err(e) => {
                        shared.busy.store(false, Ordering::Relaxed);
                        serde_json::json!({ "ok": false, "message": format!("Could not start Astra: {e}") }).to_string()
                    }
                }
            };
            send_reply(proxy, id, payload);
        }
        "install" => {
            if shared.busy.swap(true, Ordering::Relaxed) {
                send_reply(proxy, id, serde_json::json!({ "ok": false, "message": "Setup is already busy." }).to_string());
                return;
            }
            let proxy = proxy.clone();
            let shared = Arc::clone(shared);
            std::thread::spawn(move || {
                let tx = |percent: u32, step: u32, label: &str| send_progress(&proxy, percent, step, label);
                let payload = match do_install(&tx) {
                    Ok(()) => serde_json::json!({ "ok": true }).to_string(),
                    Err(message) => serde_json::json!({ "ok": false, "message": message }).to_string(),
                };
                shared.busy.store(false, Ordering::Relaxed);
                send_reply(&proxy, id, payload);
            });
        }
        "uninstall" => {
            let remove_data = args.get(0).and_then(|x| x.as_bool()).unwrap_or(false);
            if shared.busy.swap(true, Ordering::Relaxed) {
                send_reply(proxy, id, serde_json::json!({ "ok": false, "message": "Setup is already busy." }).to_string());
                return;
            }
            let proxy = proxy.clone();
            let shared = Arc::clone(shared);
            std::thread::spawn(move || {
                let tx = |percent: u32, step: u32, label: &str| send_progress(&proxy, percent, step, label);
                let payload = match do_uninstall(remove_data, &tx) {
                    Ok(removed_data) => {
                        shared.cleanup_pending.store(true, Ordering::Relaxed);
                        serde_json::json!({ "ok": true, "removedData": removed_data }).to_string()
                    }
                    Err(message) => serde_json::json!({ "ok": false, "message": message }).to_string(),
                };
                shared.busy.store(false, Ordering::Relaxed);
                send_reply(&proxy, id, payload);
            });
        }
        _ => send_reply(proxy, id, "null".into()),
    }
}

/* ============================== Main ============================== */

fn main() {
    use windows_sys::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }

    let args: Vec<String> = std::env::args().collect();
    let exe_name = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()))
        .unwrap_or_default();
    let uninstall_mode = args.iter().any(|a| a == "--uninstall") || exe_name.starts_with("uninstall");

    let html = WEB_HTML
        .replace(
            r#"<link rel="stylesheet" href="styles.css">"#,
            &format!("<style>{SHARED_CSS}</style>"),
        )
        .replace(
            r#"<link rel="stylesheet" href="installer.css">"#,
            &format!("<style>{WEB_CSS}</style>"),
        )
        .replace(
            r#"<script src="installer.js"></script>"#,
            &format!("<script>{WEB_JS}</script>"),
        );

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let shared = Arc::new(Shared {
        hwnd: AtomicIsize::new(0),
        busy: AtomicBool::new(false),
        cleanup_pending: AtomicBool::new(false),
        uninstall_mode,
    });

    let window = WindowBuilder::new()
        .with_title(if uninstall_mode { "Astra Uninstall" } else { "Astra Setup" })
        .with_window_icon(app_icon())
        .with_inner_size(LogicalSize::new(760.0, 560.0))
        .with_decorations(false)
        .with_resizable(false)
        .build(&event_loop)
        .expect("create setup window");
    window.set_visible(true);

    {
        use tao::platform::windows::WindowExtWindows;
        shared.hwnd.store(window.hwnd() as isize, Ordering::Relaxed);
    }
    let hwnd = shared.hwnd.load(Ordering::Relaxed);
    polish_window(hwnd);

    // Centre the window on the work area.
    let (wx, wy, ww, wh) = work_area();
    if ww > 0 && wh > 0 {
        let size = window.outer_size();
        let x = wx + (ww.saturating_sub(size.width as i32)) / 2;
        let y = wy + (wh.saturating_sub(size.height as i32)) / 2;
        window.set_outer_position(PhysicalPosition::new(x, y));
    }

    let mut web_context_data = std::path::PathBuf::from(std::env::var("TEMP").unwrap_or_default());
    web_context_data.push(format!("AstraSetupWebview_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&web_context_data);
    let mut web_context = wry::WebContext::new(Some(web_context_data));

    let ipc_shared = Arc::clone(&shared);
    let ipc_proxy = proxy.clone();
    let html_for_proto = html.clone();
    let mut built = None;
    for _ in 0..8 {
        let shared = Arc::clone(&ipc_shared);
        let proxy = ipc_proxy.clone();
        let html_clone = html_for_proto.clone();
        let result = WebViewBuilder::new_with_web_context(&mut web_context)
            .with_custom_protocol("astra".into(), move |_webview_id, _request| {
                wry::http::Response::builder()
                    .header(wry::http::header::CONTENT_TYPE, "text/html; charset=utf-8")
                    .body(html_clone.as_bytes().to_vec())
                    .unwrap()
                    .map(Into::into)
            })
            .with_url("astra://localhost")
            .with_background_color((6, 6, 7, 255))
            .with_ipc_handler(move |request: wry::http::Request<String>| {
                let body = request.body().clone();
                handle_request(&body, &shared, &proxy);
            })
            .build(&window);
        match result {
            Ok(v) => { built = Some(v); break; }
            Err(e) => {
                eprintln!("setup webview err: {e}");
                std::thread::sleep(Duration::from_millis(650));
            }
        }
    }
    let webview = built.expect("create setup webview");

    // Nudge the window so WebView2 paints after creation.
    {
        use tao::dpi::PhysicalSize;
        let size = window.inner_size();
        if size.width > 2 && size.height > 2 {
            window.set_inner_size(PhysicalSize::new(size.width - 1, size.height));
            window.set_inner_size(PhysicalSize::new(size.width, size.height));
        }
    }

    let loop_shared = Arc::clone(&shared);
    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(UserEvent::Reply { id, payload }) => {
                let script = format!(
                    "window.__setupReply && window.__setupReply({id}, {});",
                    serde_json::to_string(&payload).unwrap_or_else(|_| "\"null\"".into())
                );
                let _ = webview.evaluate_script(&script);
            }
            Event::UserEvent(UserEvent::Progress { payload }) => {
                let script = format!(
                    "window.__setupProgress && window.__setupProgress({});",
                    serde_json::to_string(&payload).unwrap_or_else(|_| "\"{}\"".into())
                );
                let _ = webview.evaluate_script(&script);
            }
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                if loop_shared.cleanup_pending.load(Ordering::Relaxed) {
                    schedule_cleanup(&install_dir());
                }
                *control_flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
}

// Keep `Write` and `SWP_*` imports quiet on builds where they are unused.
#[allow(dead_code)]
fn _unused(_: &mut dyn Write) {
    let _ = (SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE);
}
