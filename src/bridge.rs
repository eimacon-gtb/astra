use crate::clicker::{Engine, Stats};
use crate::config;
use crate::dns;
use crate::fflags;
use crate::keys;
use crate::launcher;
use crate::macros;
use crate::mouse;
use crate::procs;
use crate::profiles;
use crate::socd;
use crate::startup;
use crate::system;
use crate::tweaks;
use crate::win;
use serde_json::json;
use serde_json::Value;
#[cfg(windows)]
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Arc, Mutex};

pub struct AppState {
    pub engine: Arc<Engine>,
    #[cfg(windows)]
    pub hwnd: AtomicIsize,
    pub config: Arc<Mutex<Value>>,
}

impl AppState {
    pub fn new(engine: Arc<Engine>, config: Arc<Mutex<Value>>) -> Self {
        Self {
            engine,
            #[cfg(windows)]
            hwnd: AtomicIsize::new(0),
            config,
        }
    }
}

/// Handle one IPC message. Returns (id, json payload) to reply with.
pub fn handle_ipc(
    body: &str,
    state: &Arc<AppState>,
    proxy: &tao::event_loop::EventLoopProxy<crate::UserEvent>,
) -> Option<(u64, String)> {
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    let id = v.get("id")?.as_u64()?;
    let method = v.get("method")?.as_str()?;
    let args = v.get("args").cloned().unwrap_or(serde_json::Value::Array(vec![]));

    let reply = match method {
        #[cfg(target_os = "macos")]
        "minimize" => json!(proxy.send_event(crate::UserEvent::Minimize).is_ok()),
        #[cfg(target_os = "macos")]
        "close" => json!(proxy.send_event(crate::UserEvent::Close).is_ok()),
        #[cfg(target_os = "macos")]
        "__drag" => json!(proxy.send_event(crate::UserEvent::Drag).is_ok()),
        #[cfg(target_os = "macos")]
        "permission_status" => crate::permissions::status(),
        #[cfg(target_os = "macos")]
        "permission_request" => crate::permissions::request(),
        #[cfg(windows)]
        "minimize" => {
            let h = state.hwnd.load(Ordering::Relaxed);
            win::minimize(h);
            json!(true)
        }
        #[cfg(windows)]
        "close" => {
            state.engine.stop();
            tweaks::shutdown();
            socd::shutdown();
            if let Ok(mut cfg) = state.config.lock() {
                mouse::restore_on_close(&mut cfg);
                let _ = config::save(&cfg);
            }
            config::stop_writer();
            let h = state.hwnd.load(Ordering::Relaxed);
            win::close_window(h);
            json!(true)
        }
        #[cfg(windows)]
        "__drag" => {
            let h = state.hwnd.load(Ordering::Relaxed);
            win::start_drag(h);
            json!(true)
        }
        "set_active" => {
            let on = args.get(0).and_then(|x| x.as_bool()).unwrap_or(false);
            state.engine.set_active(on);
            let st = state.engine.stats();
            stats_json(st)
        }
        "get_stats" => {
            let st = state.engine.stats();
            stats_json(st)
        }
        "configure" => {
            if let Some(cfg) = args.get(0) { state.engine.configure(cfg); }
            json!(true)
        }
        "get_memory" => {
            let m = system::memory();
            let total = (m.total / 1024 / 1024) as i64;
            let used = (m.used / 1024 / 1024) as i64;
            let avail = (m.available / 1024 / 1024) as i64;
            let load = m.load;
            json!({ "totalMB": total, "usedMB": used, "availMB": avail, "load": load })
        }
        "trim_ram" => {
            let before = system::memory().available;
            let (trimmed_bytes, count) = system::trim_background();
            let after = system::memory().available;
            let freed = ((after.saturating_sub(before)) / 1024 / 1024) as i64;
            let _ = trimmed_bytes;
            json!({ "freedMB": freed, "availMB": (after / 1024 / 1024) as i64, "trimmed": count })
        }
        "set_process_priority" => {
            let name = args.get(0).and_then(|x| x.as_str()).unwrap_or("RobloxPlayerBeta.exe");
            let high = args.get(1).and_then(|x| x.as_bool()).unwrap_or(false);
            let ok = win::set_process_priority(name, high);
            json!(ok)
        }
        "set_rebinding" => {
            let on = args.get(0).and_then(|x| x.as_bool()).unwrap_or(false);
            state.engine.set_rebinding(on);
            macros::set_rebinding(on);
            json!(true)
        }
        "debug" => {
            let msg = args.get(0).and_then(|x| x.as_str()).unwrap_or("");
            eprintln!("JS DEBUG: {}", msg);
            json!(true)
        }
        "socd_settings" => socd::settings(&state.config),
        "socd_set_enabled" => {
            let enabled = args.get(0).and_then(|x| x.as_bool()).unwrap_or(false);
            socd::set_enabled(&state.config, enabled)
        }
        "socd_set_settings" => {
            let payload = args.get(0).cloned().unwrap_or(json!({}));
            socd::set_settings(&state.config, &payload)
        }
        "game_mode_set" => {
            let enabled = args.get(0).and_then(|x| x.as_bool()).unwrap_or(false);
            let selected: Vec<String> = args.get(1)
                .and_then(|x| x.as_array())
                .map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect())
                .unwrap_or_default();
            tweaks::set_game_mode(enabled, &selected, &state.config)
        }
        "game_mode_cleanup_fields" => tweaks::cleanup_fields(),
        "get_roblox_status" => json!({
            "open": !system::roblox_pids().is_empty(),
            "settings_path": system::client_settings_path(false)
                .map(|p| p.display().to_string())
                .unwrap_or_default(),
        }),
        "apply_roblox_fflags" => {
            let close = args.get(0).and_then(|x| x.as_bool()).unwrap_or(false);
            let opts = args.get(1).cloned().unwrap_or(json!({}));
            let p = proxy.clone();
            let _ = std::thread::Builder::new()
                .name("astra-fflags".into())
                .spawn(move || {
                    let (ok, message, path) = fflags::apply_fflags(close, &opts);
                    let payload = json!({
                        "ok": ok,
                        "message": message,
                        "path": path,
                        "open": !system::roblox_pids().is_empty(),
                    });
                    let _ = p.send_event(crate::UserEvent::Reply { id, payload: payload.to_string() });
                });
            return None;
        }
        "open_roblox_client_settings" => {
            let p = proxy.clone();
            let _ = std::thread::Builder::new()
                .name("astra-rbx-settings".into())
                .spawn(move || {
                    let ok = system::open_client_settings();
                    let payload = json!({
                        "ok": ok,
                        "message": if ok {
                            "Opened Roblox ClientSettings folder."
                        } else {
                            "Roblox desktop player installation was not found."
                        },
                    });
                    let _ = p.send_event(crate::UserEvent::Reply { id, payload: payload.to_string() });
                });
            return None;
        }
        "tweak_set" => {
            let key = args.get(0).and_then(|x| x.as_str()).unwrap_or("").to_string();
            let on = args.get(1).and_then(|x| x.as_bool()).unwrap_or(false);
            let p = proxy.clone();
            let st = Arc::clone(state);
            let _ = std::thread::Builder::new()
                .name("astra-tweak-toggle".into())
                .spawn(move || {
                    let result = tweaks::set_tweak(&key, on);
                    if result["ok"].as_bool().unwrap_or(false) {
                        if let Ok(mut cfg) = st.config.lock() {
                            if !cfg["tweaks"]["toggles"].is_object() {
                                cfg["tweaks"]["toggles"] = json!({});
                            }
                            cfg["tweaks"]["toggles"][key.as_str()] = json!(on);
                            config::save_async(cfg.clone());
                        }
                    }
                    let _ = p.send_event(crate::UserEvent::Reply { id, payload: result.to_string() });
                });
            return None;
        }
        "game_mode_status" => tweaks::tweak_status(),
        "cleanup_ram" => tweaks::clean_background_ram(),
        "cleanup_temp" => tweaks::clean_temp_files(),

        // ---- config load/save ----
        "get_config" => {
            let cfg = state.config.lock().unwrap().clone();
            let bind_label = cfg["autoclicker"]["keybind_vks"].as_array().map(|a| a.iter().filter_map(|v| v.as_i64()).map(|v| keys::vk_name(v as i32).map(str::to_string).unwrap_or_else(|| format!("0x{v:x}"))).collect::<Vec<_>>().join(" + ")).unwrap_or_default();
            let panic_label = cfg["autoclicker"]["panic_vks"].as_array().map(|a| a.iter().filter_map(|v| v.as_i64()).map(|v| keys::vk_name(v as i32).map(str::to_string).unwrap_or_else(|| format!("0x{v:x}"))).collect::<Vec<_>>().join(" + ")).unwrap_or_default();
            json!({
                "config": cfg,
                "labels": { "bind": bind_label, "panic": panic_label },
                "version": env!("CARGO_PKG_VERSION"),
            })
        }
        "save_config" => {
            let patch = args.get(0).cloned().unwrap_or(json!({}));
            // deep merge patch into config
            fn merge_patch(base: &mut Value, patch: &Value) {
                if let (Some(b), Some(p)) = (base.as_object_mut(), patch.as_object()) {
                    for (k, v) in p {
                        if v.is_null() { b.remove(k); }
                        else if b.get(k).map(|x| x.is_object() && v.is_object()).unwrap_or(false) {
                            let mut cur = b.get(k).cloned().unwrap_or(json!({}));
                            merge_patch(&mut cur, v);
                            b.insert(k.clone(), cur);
                        } else { b.insert(k.clone(), v.clone()); }
                    }
                } else {
                    *base = patch.clone();
                }
            }
            let macros_changed = patch.get("macros").is_some();
            let startup_changed = patch.get("startup").is_some();
            let socd_change = patch
                .get("movement")
                .and_then(|m| m.get("socd"))
                .and_then(|s| s.get("enabled"))
                .and_then(|v| v.as_bool());
            let engine_cfg;
            {
                let mut cfg = state.config.lock().unwrap();
                merge_patch(&mut cfg, &patch);
                engine_cfg = engine_payload(&cfg);
                config::save_async(cfg.clone());
            }
            // Side effects run after the config lock is released so a helper
            // that reads the config cannot dead-lock against this call.
            state.engine.configure(&engine_cfg);
            if macros_changed {
                macros::load(&state.config.lock().unwrap());
            }
            if startup_changed {
                startup::sync(&state.config.lock().unwrap());
            }
            if let Some(on) = socd_change {
                let _ = socd::set_enabled(&state.config, on);
            }
            json!(true)
        }

        // ---- mouse ----
        "tracking_get" => {
            let mut cfg = state.config.lock().unwrap();
            mouse::settings(&mut cfg)
        }
        "tracking_set" => {
            let payload = args.get(0).cloned().unwrap_or(json!({}));
            let st = Arc::clone(state);
            // async to avoid blocking
            let p = proxy.clone();
            let _ = std::thread::Builder::new().name("astra-mouse".into()).spawn(move || {
                let mut cfg = st.config.lock().unwrap();
                let r = mouse::set(&mut cfg, &payload);
                let _ = p.send_event(crate::UserEvent::Reply { id, payload: r.to_string() });
            });
            return None;
        }
        "tracking_restore" => {
            let st = Arc::clone(state);
            let p = proxy.clone();
            let _ = std::thread::Builder::new().name("astra-mouse-restore".into()).spawn(move || {
                let mut cfg = st.config.lock().unwrap();
                let r = mouse::restore(&mut cfg);
                let _ = p.send_event(crate::UserEvent::Reply { id, payload: r.to_string() });
            });
            return None;
        }

        // ---- macros ----
        "macros_set" => {
            let name = args.get(0).and_then(|x| x.as_str()).unwrap_or("").to_string();
            let hotkey = args.get(1).and_then(|x| x.as_str()).map(str::to_string);
            let mode = args.get(2).and_then(|x| x.as_str()).map(str::to_string);
            let enabled = args.get(3).and_then(|x| x.as_bool());
            let stage = args.get(4).and_then(|x| x.as_str()).map(str::to_string);
            let e1 = args.get(5).and_then(|x| x.as_i64());
            let e2 = args.get(6).and_then(|x| x.as_i64());
            let name_lc = name.to_ascii_lowercase();
            match macros::update(&name_lc, hotkey.as_deref(), mode.as_deref(), enabled) {
                Ok(value) => {
                    let value = if name_lc == "lumen" && (stage.is_some() || e1.is_some() || e2.is_some()) {
                        macros::update_lumen(stage.as_deref(), e1, e2).unwrap_or(value)
                    } else { value };
                    // persist flat keys
                    if let Ok(mut cfg) = state.config.lock() {
                        let m = cfg["macros"].as_object_mut();
                        if let Some(m) = m {
                            for key in ["hotkey", "mode", "enabled"] {
                                if !value[key].is_null() { m.insert(format!("{}_{}", name_lc, key), value[key].clone()); }
                            }
                            if name_lc == "lumen" {
                                for key in ["stage", "stage1_extra", "stage2_extra"] {
                                    let vkey = if key == "stage" { "stage" } else { key };
                                    if !value[vkey].is_null() { m.insert(format!("lumen_{}", key), value[vkey].clone()); }
                                }
                            }
                        }
                        config::save_async(cfg.clone());
                    }
                    macros::load(&state.config.lock().unwrap());
                    value
                }
                Err(msg) => json!({ "ok": false, "message": msg }),
            }
        }

        // ---- startup ----
        "set_startup_setting" => {
            let key = args.get(0).and_then(|x| x.as_str()).unwrap_or("").to_string();
            let on = args.get(1).and_then(|x| x.as_bool()).unwrap_or(false);
            if key != "launch_at_login" && key != "start_hidden" {
                json!({ "ok": false, "message": "Unknown startup setting." })
            } else {
                let mut failure: Option<String> = None;
                if key == "launch_at_login" {
                    let result = if on { startup::enable() } else { startup::disable() };
                    failure = result.err();
                }
                let mut cfg = state.config.lock().unwrap();
                if !cfg["startup"].is_object() { cfg["startup"] = json!({}); }
                cfg["startup"][key.as_str()] = json!(on && failure.is_none());
                config::save_async(cfg.clone());
                let mut payload = json!({
                    "launch_at_login": cfg["startup"]["launch_at_login"].as_bool().unwrap_or(false),
                    "start_hidden": cfg["startup"]["start_hidden"].as_bool().unwrap_or(false),
                });
                payload["ok"] = json!(failure.is_none());
                payload["message"] = json!(failure.unwrap_or_default());
                payload
            }
        }

        // ---- profiles ----
        "profile_save" => {
            let name = args.get(0).and_then(|x| x.as_str()).unwrap_or("").to_string();
            let saved = match state.config.lock() {
                Ok(mut cfg) => { let ok = profiles::upsert(&mut cfg, &name); if ok { config::save_async(cfg.clone()); } ok }
                Err(_) => false,
            };
            json!({ "ok": saved, "message": if saved { format!("Saved profile '{}'.", name.trim()) } else { "Could not save profile.".to_string() } })
        }
        "profile_delete" => {
            let name = args.get(0).and_then(|x| x.as_str()).unwrap_or("").to_string();
            if let Ok(mut cfg) = state.config.lock() {
                profiles::remove(&mut cfg, &name);
                config::save_async(cfg.clone());
            }
            json!({ "ok": true, "message": format!("Deleted profile '{}'.", name) })
        }
        "profile_apply" => {
            let name = args.get(0).and_then(|x| x.as_str()).unwrap_or("").to_string();
            let entry = match state.config.lock() { Ok(cfg) => profiles::find(&cfg, &name), Err(_) => None };
            match entry {
                Some(entry) => {
                    // Apply autoclicker + ui + macros + socd into config and engine.
                    if let Ok(mut cfg) = state.config.lock() {
                        if let Some(ac) = entry.get("autoclicker") { cfg["autoclicker"] = ac.clone(); }
                        if let Some(ui) = entry.get("ui") { cfg["ui"] = ui.clone(); }
                        if let Some(m) = entry.get("macros") { cfg["macros"] = m.clone(); }
                        if let Some(s) = entry.get("socd") { cfg["movement"]["socd"] = s.clone(); }
                        if !cfg["ui"].is_object() { cfg["ui"] = json!({}); }
                        let index = profiles::list(&cfg)
                            .iter()
                            .position(|p| p["name"].as_str().map(|n| n.eq_ignore_ascii_case(&name)).unwrap_or(false))
                            .unwrap_or(0);
                        cfg["ui"]["profile"] = json!(index);
                        let engine_cfg = engine_payload(&cfg);
                        state.engine.configure(&engine_cfg);
                        macros::load(&cfg);
                        config::save_async(cfg.clone());
                    }
                    profiles::set_current(&name);
                    let cfg = state.config.lock().unwrap().clone();
                    json!({ "ok": true, "config": cfg, "message": format!("Applied '{}'.", name) })
                }
                None => json!({ "ok": false, "message": "That profile no longer exists." }),
            }
        }
        "profile_list" => {
            let cfg = state.config.lock().unwrap();
            let entries: Vec<Value> = profiles::list(&cfg).into_iter().map(|e| json!({ "name": e["name"], "summary": profiles::summary(&e) })).collect();
            let (auto_on, auto_name) = profiles::auto_rule(&cfg);
            json!({ "ok": true, "profiles": entries, "auto": {"enabled": auto_on, "name": auto_name}, "current": profiles::current(), "limit": profiles::MAX_PROFILES })
        }

        // ---- export/import/reset ----
        "export_config" => {
            let cfg = state.config.lock().unwrap().clone();
            let p = proxy.clone();
            let _ = std::thread::Builder::new().name("astra-export".into()).spawn(move || {
                let stamp = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let mut dialog = rfd::FileDialog::new()
                    .set_title("Export Astra settings")
                    .add_filter("Astra config", &["json", "astra"])
                    .set_file_name(format!("astra-settings-{stamp}.json"));
                let dir = crate::paths::app_data_dir();
                if dir.is_dir() {
                    dialog = dialog.set_directory(&dir);
                }
                let r = match dialog.save_file() {
                    None => json!({ "ok": false, "cancelled": true }),
                    Some(path) => {
                        let mut complete = config::merge(&config::defaults(), &cfg);
                        // Include the picked background image so an export moves
                        // to another PC with its custom background intact.
                        if complete["ui"]["bg"].as_i64() == Some(2) {
                            if let Some(bg_path) = complete["ui"]["bg_image"].as_str() {
                                if let Ok(bytes) = std::fs::read(bg_path) {
                                    let ext = std::path::Path::new(bg_path)
                                        .extension()
                                        .and_then(|e| e.to_str())
                                        .unwrap_or("png")
                                        .to_ascii_lowercase();
                                    if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif") {
                                        complete["ui"]["bg_image_data"] = json!(b64_encode(&bytes));
                                        complete["ui"]["bg_image_ext"] = json!(ext);
                                    }
                                }
                            }
                        }
                        let text = serde_json::to_string_pretty(&complete)
                            .unwrap_or_else(|_| "{}".to_string());
                        match std::fs::write(&path, text) {
                            Ok(()) => json!({
                                "ok": true,
                                "path": path.display().to_string(),
                                "message": format!("Exported to {}", path.display()),
                            }),
                            Err(e) => json!({ "ok": false, "message": format!("Could not write: {e}") }),
                        }
                    }
                };
                let _ = p.send_event(crate::UserEvent::Reply { id, payload: r.to_string() });
            });
            return None;
        }
        "import_config" => {
            let st = Arc::clone(state);
            let p = proxy.clone();
            let _ = std::thread::Builder::new().name("astra-import".into()).spawn(move || {
                let picked = rfd::FileDialog::new()
                    .set_title("Import Astra settings")
                    .add_filter("Astra config", &["json", "astra"])
                    .add_filter("All files", &["*"])
                    .pick_file();
                let r = match picked {
                    None => json!({ "ok": false, "cancelled": true }),
                    Some(path) => match std::fs::read_to_string(&path) {
                        Ok(text) => match serde_json::from_str::<Value>(&text) {
                            Ok(mut parsed) if parsed.is_object() => {
                                let mut bg_restore: Option<(String, String)> = None;
                                if let Some(ui) = parsed.get_mut("ui").and_then(Value::as_object_mut) {
                                    let data = ui.remove("bg_image_data").and_then(|v| v.as_str().map(str::to_string));
                                    let ext = ui.remove("bg_image_ext").and_then(|v| v.as_str().map(str::to_string)).unwrap_or_else(|| "png".into());
                                    if let Some(data) = data { bg_restore = Some((data, ext)); }
                                }
                                let mut merged = config::merge(&config::defaults(), &config::migrate(&parsed));
                                if let Some((data, ext)) = bg_restore {
                                    restore_background_from_export(&mut merged, &data, &ext);
                                }
                                let cfg = apply_loaded_config(&st, merged);
                                json!({ "ok": true, "config": cfg, "message": "Settings imported." })
                            }
                            _ => json!({ "ok": false, "message": "That file is not an Astra settings export." }),
                        },
                        Err(e) => json!({ "ok": false, "message": format!("Could not read: {e}") }),
                    },
                };
                let _ = p.send_event(crate::UserEvent::Reply { id, payload: r.to_string() });
            });
            return None;
        }
        "reset_config" => {
            let fresh = config::merge(&config::defaults(), &Value::Null);
            let cfg = apply_loaded_config(state, fresh);
            json!({ "ok": true, "config": cfg, "message": "Settings reset. Profiles kept." })
        }

        // ---- background image picker ----
        "pick_background" => {
            let st = Arc::clone(state);
            let p = proxy.clone();
            let _ = std::thread::Builder::new().name("astra-bg".into()).spawn(move || {
                let picked = rfd::FileDialog::new()
                    .set_title("Choose background image")
                    .add_filter("Images", &["png", "jpg", "jpeg", "webp", "gif"])
                    .pick_file();
                let r = match picked {
                    None => json!({ "ok": false, "cancelled": true }),
                    Some(src) => {
                        let ext = src
                            .extension()
                            .and_then(|e| e.to_str())
                            .unwrap_or("png")
                            .to_lowercase();
                        if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif") {
                            json!({ "ok": false, "message": "Pick a PNG, JPG, WebP or GIF image." })
                        } else {
                            let dir = crate::paths::app_data_dir();
                            let _ = std::fs::create_dir_all(&dir);
                            // Remove an older background with a different extension so
                            // the /bg handler cannot serve a stale image.
                            if let Ok(entries) = std::fs::read_dir(&dir) {
                                for entry in entries.flatten() {
                                    let name = entry.file_name().to_string_lossy().to_lowercase();
                                    if name.starts_with("background.") {
                                        let _ = std::fs::remove_file(entry.path());
                                    }
                                }
                            }
                            let dest = dir.join(format!("background.{ext}"));
                            match std::fs::copy(&src, &dest) {
                                Ok(_) => {
                                    if let Ok(mut cfg) = st.config.lock() {
                                        cfg["ui"]["bg"] = json!(2);
                                        cfg["ui"]["bg_image"] = json!(dest.display().to_string());
                                        config::save_async(cfg.clone());
                                    }
                                    json!({ "ok": true, "message": "Background set." })
                                }
                                Err(e) => json!({ "ok": false, "message": format!("Could not copy image: {e}") }),
                            }
                        }
                    }
                };
                let _ = p.send_event(crate::UserEvent::Reply { id, payload: r.to_string() });
            });
            return None;
        }

        // ---- dns ----
        "dns_test" => { let st = Arc::clone(state); let p = proxy.clone(); let _ = std::thread::Builder::new().name("astra-dns".into()).spawn(move || { let r = dns::test(&st.config); let _ = p.send_event(crate::UserEvent::Reply { id, payload: r.to_string() }); }); return None; }
        "dns_status" => { let st = Arc::clone(state); let p = proxy.clone(); let _ = std::thread::Builder::new().name("astra-dns".into()).spawn(move || { let r = dns::status(&st.config); let _ = p.send_event(crate::UserEvent::Reply { id, payload: r.to_string() }); }); return None; }
        "dns_apply" => {
            let addresses: Vec<String> = args.get(0).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
            let st = Arc::clone(state); let p = proxy.clone();
            let _ = std::thread::Builder::new().name("astra-dns-apply".into()).spawn(move || { let r = dns::apply(&st.config, &addresses); let _ = p.send_event(crate::UserEvent::Reply { id, payload: r.to_string() }); });
            return None;
        }
        "dns_restore" => { let st = Arc::clone(state); let p = proxy.clone(); let _ = std::thread::Builder::new().name("astra-dns-restore".into()).spawn(move || { let r = dns::restore(&st.config); let _ = p.send_event(crate::UserEvent::Reply { id, payload: r.to_string() }); }); return None; }
        "dns_add_custom" => {
            let ip = args.get(0).and_then(|v| v.as_str()).unwrap_or("").to_string();
            let st = Arc::clone(state); let p = proxy.clone();
            let _ = std::thread::Builder::new().name("astra-dns".into()).spawn(move || { let r = dns::add_custom(&st.config, &ip); let _ = p.send_event(crate::UserEvent::Reply { id, payload: r.to_string() }); });
            return None;
        }

        // ---- launcher ----
        "launch_game" => {
            let kind = args.get(0).and_then(|v| v.as_str()).unwrap_or("uri").to_string();
            let target = args.get(1).and_then(|v| v.as_str()).unwrap_or("").to_string();
            let p = proxy.clone();
            let _ = std::thread::Builder::new().name("astra-launch".into()).spawn(move || { let r = launcher::launch(&kind, &target); let _ = p.send_event(crate::UserEvent::Reply { id, payload: r.to_string() }); });
            return None;
        }
        "detect_games" => {
            let p = proxy.clone();
            let _ = std::thread::Builder::new().name("astra-detect".into()).spawn(move || { let r = launcher::detect(); let _ = p.send_event(crate::UserEvent::Reply { id, payload: r.to_string() }); });
            return None;
        }

        // ---- processes ----
        "list_processes" => {
            let p = proxy.clone();
            let _ = std::thread::Builder::new().name("astra-procs".into()).spawn(move || {
                let extra: Vec<String> = Vec::new();
                let r = json!({ "ok": true, "items": procs::list(&extra) });
                let _ = p.send_event(crate::UserEvent::Reply { id, payload: r.to_string() });
            });
            return None;
        }
        "process_action" => {
            let pid = args.get(0).and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let action = args.get(1).and_then(|v| v.as_str()).unwrap_or("").to_string();
            let p = proxy.clone();
            let _ = std::thread::Builder::new().name("astra-procaction".into()).spawn(move || {
                let extra: Vec<String> = Vec::new();
                let r = procs::action(pid, &action, &extra);
                let _ = p.send_event(crate::UserEvent::Reply { id, payload: r.to_string() });
            });
            return None;
        }
        "open_app_data_folder" => {
            let dir = crate::paths::app_data_dir();
            let _ = std::fs::create_dir_all(&dir);
            #[cfg(windows)]
            let ok = std::process::Command::new("explorer.exe").arg(&dir).spawn().is_ok();
            #[cfg(target_os = "macos")]
            let ok = system::open_folder(&dir);
            json!({ "ok": ok, "path": dir.display().to_string() })
        }

        _ => json!(null),
    };

    Some((id, reply.to_string()))
}

/// The shape the click engine's `configure` reads, built from the canonical
/// nested config.
pub fn engine_payload(cfg: &Value) -> Value {
    let ac = &cfg["autoclicker"];
    let duty = ac["duty_cycle"]
        .as_f64()
        .or_else(|| ac["duty"].as_f64())
        .unwrap_or(45.0);
    let accuracy = ac["accuracy_mode"]
        .as_str()
        .or_else(|| ac["accuracyMode"].as_str())
        .unwrap_or("normal");
    let mode = ac["trigger_mode"]
        .as_str()
        .or_else(|| ac["mode"].as_str())
        .unwrap_or("toggle");
    json!({
        "cps": ac["cps"].as_f64().unwrap_or(12.0),
        "duty": duty,
        "accuracyMode": accuracy,
        "mode": mode,
        "button": ac["button"].as_str().unwrap_or("left"),
        "vks": ac["keybind_vks"],
        "panicVks": ac["panic_vks"],
    })
}

const B64_TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn b64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        out.push(B64_TABLE[(b[0] >> 2) as usize] as char);
        out.push(B64_TABLE[(((b[0] & 3) << 4) | (b[1] >> 4)) as usize] as char);
        out.push(if chunk.len() > 1 { B64_TABLE[(((b[1] & 15) << 2) | (b[2] >> 6)) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { B64_TABLE[(b[2] & 63) as usize] as char } else { '=' });
    }
    out
}

fn b64_decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let mut buf: u32 = 0;
    let mut bits = 0u8;
    for c in text.bytes() {
        if c == b'=' { break; }
        let val = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'\n' | b'\r' | b' ' | b'\t' => continue,
            _ => return None,
        };
        buf = (buf << 6) | val as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
            buf &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// Rebuild the picked background from an export so the config on this PC
/// points at a real file again.
fn restore_background_from_export(cfg: &mut Value, data: &str, ext: &str) {
    let ext = ext.to_ascii_lowercase();
    let ext = match ext.as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "gif" => ext,
        _ => return,
    };
    let Some(bytes) = b64_decode(data) else { return };
    if bytes.is_empty() { return; }
    let dir = crate::paths::app_data_dir();
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().to_lowercase().starts_with("background.") {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    let dest = dir.join(format!("background.{ext}"));
    if std::fs::write(&dest, bytes).is_ok() {
        if !cfg["ui"].is_object() { cfg["ui"] = json!({}); }
        cfg["ui"]["bg"] = json!(2);
        cfg["ui"]["bg_image"] = json!(dest.display().to_string());
    }
}

/// Replace the live config with an imported/reset tree and push it into every
/// runtime helper. Saved profiles are kept when the incoming tree has none.
fn apply_loaded_config(state: &Arc<AppState>, mut fresh: Value) -> Value {
    if fresh["profiles"]["list"]
        .as_array()
        .map(|a| a.is_empty())
        .unwrap_or(true)
    {
        if let Ok(cfg) = state.config.lock() {
            fresh["profiles"] = cfg["profiles"].clone();
        }
    }
    {
        let mut cfg = state.config.lock().unwrap();
        *cfg = fresh.clone();
        let _ = config::save(&cfg);
    }
    state.engine.configure(&engine_payload(&fresh));
    macros::load(&fresh);
    startup::sync(&fresh);
    let socd_on = fresh["movement"]["socd"]["enabled"]
        .as_bool()
        .unwrap_or(false);
    let _ = socd::set_enabled(&state.config, socd_on);
    profiles::set_current("");
    fresh
}

fn stats_json(s: Stats) -> serde_json::Value {
    json!({
        "active": s.active,
        "cps": s.cps,
        "clicks": s.clicks,
        "slotsDropped": s.slots_dropped,
        "panicFired": s.panic_fired,
    })
}
