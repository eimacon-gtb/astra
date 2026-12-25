#![windows_subsystem = "windows"]

// Modules with a Mac version keep one name and one interface on both platforms.
mod bridge;
mod clicker;
mod config;
mod dns;
mod fflags;
mod keys;
mod launcher;
mod macros;
#[cfg_attr(windows, path = "windows/mouse.rs")]
#[cfg_attr(target_os = "macos", path = "macos/mouse.rs")]
mod mouse;
mod paths;
#[cfg(windows)]
#[path = "windows/powershell.rs"]
mod powershell;
#[cfg_attr(windows, path = "windows/procs.rs")]
#[cfg_attr(target_os = "macos", path = "macos/procs.rs")]
mod procs;
mod profiles;
mod socd;
#[cfg_attr(windows, path = "windows/startup.rs")]
#[cfg_attr(target_os = "macos", path = "macos/startup.rs")]
mod startup;
#[cfg_attr(windows, path = "windows/system.rs")]
#[cfg_attr(target_os = "macos", path = "macos/system.rs")]
mod system;
#[cfg_attr(windows, path = "windows/timer.rs")]
#[cfg_attr(target_os = "macos", path = "macos/timer.rs")]
mod timer;
#[cfg_attr(windows, path = "windows/tweaks.rs")]
#[cfg_attr(target_os = "macos", path = "macos/tweaks.rs")]
mod tweaks;
#[cfg_attr(windows, path = "windows/win.rs")]
#[cfg_attr(target_os = "macos", path = "macos/win.rs")]
mod win;

#[cfg(target_os = "macos")]
#[path = "macos/app.rs"]
mod app;
#[cfg(target_os = "macos")]
#[path = "macos/ffi.rs"]
mod ffi;
#[cfg(target_os = "macos")]
#[path = "macos/permissions.rs"]
mod permissions;

use bridge::AppState;
use clicker::Engine;
use std::sync::Arc;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::WindowBuilder;
use wry::WebViewBuilder;

#[cfg(windows)]
fn app_icon() -> Option<tao::window::Icon> {
    const SIZE: u32 = 128;
    let bytes = include_bytes!("../assets/icon-128.rgba");
    tao::window::Icon::from_rgba(bytes.to_vec(), SIZE, SIZE).ok()
}

const SHIM: &str = r#"
(function () {
  if (!window.ipc && window.chrome && window.chrome.webview) { window.ipc = { postMessage: function(s){ window.chrome.webview.postMessage(s); } }; }
  var pending = new Map();
  var seq = 0;
  window.__astraReply = function (id, json) {
    var resolve = pending.get(id);
    if (!resolve) return;
    pending.delete(id);
    try { resolve(JSON.parse(json)); } catch (e) { resolve(null); }
  };
  function call(method, args) {
    return new Promise(function (resolve) {
      var id = ++seq;
      pending.set(id, resolve);
      var msg = JSON.stringify({ id: id, method: method, args: args });
      if (window.ipc) { window.ipc.postMessage(msg); }
      else if (window.chrome && window.chrome.webview) { window.chrome.webview.postMessage(msg); }
      else { resolve(null); }
    });
  }
  var api = new Proxy({}, {
    get: function (_t, name) {
      if (name === 'then') return undefined;
      return function () { return call(String(name), Array.prototype.slice.call(arguments)); };
    }
  });
  window.pywebview = { api: api };
  function ready() { window.dispatchEvent(new Event('pywebviewready')); }
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', ready);
  } else { ready(); }
  window.addEventListener('DOMContentLoaded', function () {
    var bar = document.querySelector('.pywebview-drag-region') || document.querySelector('.topbar');
    if (!bar) return;
    bar.addEventListener('mousedown', function (e) {
      if (e.button !== 0) return;
      if (e.target.closest('.no-drag, button, input, select')) return;
      call('__drag', []);
    });
  });
  if (document.readyState !== 'loading') { setTimeout(function(){ if (typeof init === 'function') init(); }, 0); }
  else { document.addEventListener('DOMContentLoaded', function(){ if (typeof init === 'function') init(); }); }
})();
"#;

/// Tells the page which platform it is on before any of its own code runs.
const OS_SCRIPT: &str = if cfg!(target_os = "macos") {
    "window.ASTRA_OS = 'macos';"
} else {
    "window.ASTRA_OS = 'windows';"
};

const INDEX_HTML: &str = include_str!("../web/index.html");
const STYLES_CSS: &str = include_str!("../web/styles.css");
const APP_JS: &str = include_str!("../web/app.js");

#[cfg(windows)]
fn enable_dpi_awareness() {
    use windows_sys::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
}

#[cfg(windows)]
fn window_size() -> (i32, i32) {
    let (mut w, mut h) = (980, 680);
    let (_, _, ww, wh) = win::work_area();
    if ww > 0 && wh > 0 {
        w = w.min((ww - 24).max(480));
        h = h.min((wh - 24).max(360));
    }
    (w, h)
}

#[cfg(windows)]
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

/// Where the native window buttons sit, level with the page's top bar.
#[cfg(target_os = "macos")]
const WINDOW_BUTTONS: tao::dpi::LogicalPosition<f64> = tao::dpi::LogicalPosition::new(20.0, 34.0);

pub enum UserEvent {
    Reply { id: u64, payload: String },
    #[cfg(target_os = "macos")]
    Drag,
    #[cfg(target_os = "macos")]
    Minimize,
    #[cfg(target_os = "macos")]
    Close,
}

/// Undo everything Astra changed or holds. Safe to run more than once.
fn shutdown(state: &AppState) {
    state.engine.stop();
    tweaks::shutdown();
    socd::shutdown();
    if let Ok(mut cfg) = state.config.lock() {
        mouse::restore_on_close(&mut cfg);
        let _ = config::save(&cfg);
    }
    procs::resume_all();
    config::stop_writer();
    #[cfg(target_os = "macos")]
    {
        // Give a click that was already under way a moment to register.
        std::thread::sleep(std::time::Duration::from_millis(10));
        win::release_held();
    }
}

fn main() {
    #[cfg(windows)]
    enable_dpi_awareness();
    #[cfg(windows)]
    let (w, h) = window_size();
    #[cfg(target_os = "macos")]
    let (w, h) = (980, 680);

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let engine = Arc::new(Engine::new());
    engine.start();
    let cfg = Arc::new(std::sync::Mutex::new(config::load()));
    {
        let c = cfg.lock().unwrap();
        startup::sync(&c);
        macros::load(&c);
        engine.configure(&bridge::engine_payload(&c));
        #[cfg(target_os = "macos")]
        tweaks::restore_startup(&c);
    }
    let state = Arc::new(AppState::new(engine, cfg.clone()));
    macros::spawn(Arc::clone(&state));
    socd::restore_startup(&cfg);

    let html = INDEX_HTML
        .replace(r#"<link rel="stylesheet" href="styles.css">"#, &format!("<style>{}</style>", STYLES_CSS))
        .replace(r#"<script src="app.js"></script>"#, &format!("<script>{}</script>", APP_JS));

    let builder = WindowBuilder::new()
        .with_title("astra")
        .with_inner_size(tao::dpi::LogicalSize::new(w as f64, h as f64))
        .with_resizable(false);
    #[cfg(windows)]
    let builder = builder.with_window_icon(app_icon()).with_decorations(false);
    // A real title bar that the page draws under: native buttons, corners and
    // shadow, in Astra's own top bar.
    #[cfg(target_os = "macos")]
    let builder = {
        use tao::platform::macos::WindowBuilderExtMacOS;
        builder
            .with_titlebar_transparent(true)
            .with_title_hidden(true)
            .with_fullsize_content_view(true)
            .with_traffic_light_inset(WINDOW_BUTTONS)
            .with_background_color((6, 6, 7, 255))
    };
    let window = builder.build(&event_loop).expect("create window");
    window.set_visible(true);

    let start_hidden = cfg.lock().map(|c| c["startup"]["start_hidden"].as_bool().unwrap_or(false)).unwrap_or(false);
    #[cfg(windows)]
    {
        use tao::platform::windows::WindowExtWindows;
        let hwnd = window.hwnd() as isize;
        state.hwnd.store(hwnd, std::sync::atomic::Ordering::Relaxed);
        polish_window(hwnd);
        if start_hidden { win::minimize(hwnd); }
    }
    #[cfg(target_os = "macos")]
    let _menu = {
        app::stay_responsive();
        if start_hidden { window.set_minimized(true); }
        app::install_menu()
    };

    let mut web_context_data = std::env::temp_dir();
    web_context_data.push(format!("AstraWebview_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&web_context_data);
    let mut web_context = wry::WebContext::new(Some(web_context_data));

    let ipc_state = Arc::clone(&state);
    let ipc_proxy = proxy.clone();
    let html_for_proto = html.clone();
    let mut built = None;
    for _ in 0..8 {
        let ps = Arc::clone(&ipc_state);
        let pp = ipc_proxy.clone();
        let html_clone = html_for_proto.clone();
        let builder = WebViewBuilder::new_with_web_context(&mut web_context);
        // wry replaces the view tao would move the buttons from, so it has to
        // be told their position as well.
        #[cfg(target_os = "macos")]
        let builder = {
            use wry::WebViewBuilderExtDarwin;
            builder.with_traffic_light_inset(WINDOW_BUTTONS)
        };
        let result = builder
            .with_custom_protocol("astra".into(), move |_webview_id, request| {
                use wry::http::{Response, header::CONTENT_TYPE};
                let path = request.uri().path().to_string();
                if path == "/bg" || path.starts_with("/bg") {
                    let dir = crate::paths::app_data_dir();
                    for name in ["background.png", "background.jpg", "background.jpeg", "background.webp", "background.gif"] {
                        let p = dir.join(name);
                        if p.is_file() {
                            if let Ok(bytes) = std::fs::read(&p) {
                                let ct = if name.ends_with(".png") { "image/png" }
                                    else if name.ends_with(".webp") { "image/webp" }
                                    else if name.ends_with(".gif") { "image/gif" }
                                    else { "image/jpeg" };
                                return Response::builder()
                                    .header(CONTENT_TYPE, ct)
                                    .body(bytes)
                                    .unwrap()
                                    .map(Into::into);
                            }
                        }
                    }
                    return Response::builder().status(404).body(Vec::new()).unwrap().map(Into::into);
                }
                Response::builder()
                    .header(CONTENT_TYPE, "text/html; charset=utf-8")
                    .body(html_clone.as_bytes().to_vec())
                    .unwrap()
                    .map(Into::into)
            })
            .with_url("astra://localhost")
            .with_background_color((6, 6, 7, 255))
            .with_initialization_script(SHIM)
            .with_initialization_script(OS_SCRIPT)
            .with_accept_first_mouse(true)
            .with_ipc_handler(move |request: wry::http::Request<String>| {
                let body = request.body().clone();
                if let Some((id, payload)) = bridge::handle_ipc(&body, &ps, &pp) {
                    let _ = pp.send_event(UserEvent::Reply { id, payload });
                }
            })
            .build(&window);
        match result {
            Ok(v) => { built = Some(v); break; }
            Err(e) => { eprintln!("webview err: {}", e); std::thread::sleep(std::time::Duration::from_millis(650)); }
        }
    }
    let webview = built.expect("create webview");

    // nudge
    #[cfg(windows)]
    {
        use tao::dpi::PhysicalSize;
        let size = window.inner_size();
        if size.width > 2 && size.height > 2 {
            window.set_inner_size(PhysicalSize::new(size.width - 1, size.height));
            window.set_inner_size(PhysicalSize::new(size.width, size.height));
        }
    }

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(UserEvent::Reply { id, payload }) => {
                let script = format!("window.__astraReply({id}, {});", serde_json::to_string(&payload).unwrap_or_else(|_| "null".into()));
                let _ = webview.evaluate_script(&script);
            }
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                #[cfg(windows)]
                win::hide_window(state.hwnd.load(std::sync::atomic::Ordering::Relaxed));
                #[cfg(target_os = "macos")]
                window.set_visible(false);
                shutdown(&state);
                *control_flow = ControlFlow::Exit;
            }
            #[cfg(target_os = "macos")]
            Event::UserEvent(UserEvent::Drag) => { let _ = window.drag_window(); }
            #[cfg(target_os = "macos")]
            Event::UserEvent(UserEvent::Minimize) => window.set_minimized(true),
            #[cfg(target_os = "macos")]
            Event::UserEvent(UserEvent::Close) => {
                shutdown(&state);
                *control_flow = ControlFlow::Exit;
            }
            // Cmd+Q, the Dock and signing out end the app without a close event.
            #[cfg(target_os = "macos")]
            Event::LoopDestroyed => shutdown(&state),
            #[cfg(target_os = "macos")]
            Event::Reopen { .. } => {
                window.set_minimized(false);
                window.set_focus();
            }
            _ => {}
        }
    });
}
