#![windows_subsystem = "windows"]



mod bridge;
mod clicker;
mod config;
mod dns;
mod launcher;
mod macros;
mod mouse;
mod paths;
mod powershell;
mod procs;
mod profiles;
mod socd;
mod startup;
mod system;
mod timer;
mod tweaks;
mod win;

use bridge::AppState;
use clicker::Engine;
use std::sync::atomic::AtomicIsize;
use std::sync::Arc;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::WindowBuilder;
use wry::WebViewBuilder;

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
  window.__nileReply = function (id, json) {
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

const INDEX_HTML: &str = include_str!("../web/index.html");
const STYLES_CSS: &str = include_str!("../web/styles.css");
const APP_JS: &str = include_str!("../web/app.js");

fn enable_dpi_awareness() {
    use windows_sys::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
}

fn window_size() -> (i32, i32) {
    let (mut w, mut h) = (980, 680);
    let (_, _, ww, wh) = win::work_area();
    if ww > 0 && wh > 0 {
        w = w.min((ww - 24).max(480));
        h = h.min((wh - 24).max(360));
    }
    (w, h)
}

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

pub enum UserEvent { Reply { id: u64, payload: String } }

fn main() {
    enable_dpi_awareness();

    let (w, h) = window_size();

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
    }
    let state = Arc::new(AppState::new(engine, cfg.clone()));
    macros::spawn(Arc::clone(&state));
    socd::restore_startup(&cfg);

    let html = INDEX_HTML
        .replace(r#"<link rel="stylesheet" href="styles.css">"#, &format!("<style>{}</style>", STYLES_CSS))
        .replace(r#"<script src="app.js"></script>"#, &format!("<script>{}</script>", APP_JS));

    let window = WindowBuilder::new()
        .with_title("astra")
        .with_window_icon(app_icon())
        .with_inner_size(tao::dpi::LogicalSize::new(w as f64, h as f64))
        .with_decorations(false)
        .with_resizable(false)
        .build(&event_loop)
        .expect("create window");
    window.set_visible(true);

    {
        use tao::platform::windows::WindowExtWindows;
        let h = window.hwnd() as isize;
        state.hwnd.store(h, std::sync::atomic::Ordering::Relaxed);
    }

    let hwnd = state.hwnd.load(std::sync::atomic::Ordering::Relaxed);
    polish_window(hwnd);
    let start_hidden = cfg.lock().map(|c| c["startup"]["start_hidden"].as_bool().unwrap_or(false)).unwrap_or(false);
    if start_hidden { win::minimize(hwnd); }

    let mut web_context_data = std::path::PathBuf::from(std::env::var("TEMP").unwrap_or_default());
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
        let result = WebViewBuilder::new_with_web_context(&mut web_context)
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
                let script = format!("window.__nileReply({id}, {});", serde_json::to_string(&payload).unwrap_or_else(|_| "null".into()));
                let _ = webview.evaluate_script(&script);
            }
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                win::hide_window(state.hwnd.load(std::sync::atomic::Ordering::Relaxed));
                state.engine.stop();
                tweaks::shutdown();
                socd::shutdown();
                if let Ok(mut cfg) = state.config.lock() {
                    mouse::restore_on_close(&mut cfg);
                    let _ = config::save(&cfg);
                }
                procs::resume_all();
                config::stop_writer();
                *control_flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
}
