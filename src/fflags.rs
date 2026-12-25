//! Roblox FastFlag presets, shared by both platforms.
//!
//! Since late 2025 the Roblox client only honours flags on Roblox's own
//! allowlist, so some of these (the FPS cap among them) may have no effect.

use std::path::PathBuf;

use crate::system;

/// The FastFlag preset from Nile V4.
fn fflag_preset() -> serde_json::Value {
    serde_json::json!({
        "DFIntTaskSchedulerTargetFps": 240,
        "DFFlagTextureQualityOverrideEnabled": true,
        "DFIntTextureQualityOverride": 0,
        "FIntDebugForceMSAASamples": 0,
        "FIntFRMMinGrassDistance": 0,
        "FIntFRMMaxGrassDistance": 0,
        "FIntRenderGrassDetailStrands": 0,
        "FFlagDebugDisableOTAMaterialTexture": true,
        "FIntDebugTextureManagerSkipMips": -1,
        "FFlagDebugSkyGray": true,
        "FFlagDisablePostFx": true,
        "FIntRenderShadowIntensity": 0,
        "DFIntDebugFRMQualityLevelOverride": 1,
        "DFIntDebugRestrictGCDistance": 1,
        "FIntTerrainArraySliceSize": 4,
        "FFlagFastGPULightCulling3": true,
        "FFlagDebugForceFSMCPULightCulling": true,
        "DFIntMaxFrameBufferSize": 4,
        "FIntRenderShadowmapBias": 75,
        "FIntRenderGrassHeightScaler": 0,
        "FIntCameraMaxZoomDistance": 16384,
        "FIntRobloxGuiBlurIntensity": 0,
        "FIntRomarkStartWithGraphicQualityLevel": 1,
        "FFlagFixGraphicsQuality": true,
        "FFlagCommitToGraphicsQualityFix": true,
        "DFFlagDisableDPIScale": true
    })
}

/// Resolve the FPS cap index (0..3) to a target FPS value.
pub fn fps_cap_value(cap: i64) -> i64 {
    match cap {
        0 => 60,
        1 => 144,
        2 => 240,
        3 => 9999,
        _ => 240,
    }
}

/// Build the FastFlag preset for the given options.
pub fn fflag_preset_opts(cap: i64, low_gfx: bool) -> serde_json::Value {
    let mut merged = serde_json::Map::new();
    merged.insert("DFIntTaskSchedulerTargetFps".to_string(), serde_json::json!(fps_cap_value(cap)));
    if low_gfx {
        if let serde_json::Value::Object(preset) = fflag_preset() {
            for (k, v) in preset {
                if k != "DFIntTaskSchedulerTargetFps" {
                    merged.insert(k, v);
                }
            }
        }
    }
    serde_json::Value::Object(merged)
}

/// Write the preset into the user's `ClientAppSettings.json`, keeping any
/// existing custom flags and backing the file up first.
pub fn apply_fflags(close_if_running: bool, opts: &serde_json::Value) -> (bool, String, Option<String>) {
    let running = !system::roblox_pids().is_empty();
    if running && !close_if_running {
        return (
            false,
            "Roblox is running. Restart Roblox before applying FastFlags.".to_string(),
            None,
        );
    }
    if running {
        system::close_roblox();
        std::thread::sleep(std::time::Duration::from_millis(800));
    }

    let Some(path) = system::client_settings_path(true) else {
        return (
            false,
            "Roblox desktop player installation was not found.".to_string(),
            None,
        );
    };
    let shown = path.display().to_string();

    let mut merged = serde_json::Map::new();
    if path.is_file() {
        let backup = PathBuf::from(format!("{shown}.astra-backup"));
        let _ = std::fs::copy(&path, &backup);
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Ok(serde_json::Value::Object(existing)) =
                serde_json::from_str::<serde_json::Value>(&text)
            {
                merged = existing;
            }
        }
    }

    let cap = opts.get("cap").and_then(|v| v.as_i64()).unwrap_or(3);
    let low_gfx = opts.get("low_gfx").and_then(|v| v.as_bool()).unwrap_or(false);
    if let serde_json::Value::Object(preset) = fflag_preset_opts(cap, low_gfx) {
        for (k, v) in preset {
            merged.insert(k, v);
        }
    }

    let body = serde_json::to_string_pretty(&serde_json::Value::Object(merged))
        .unwrap_or_else(|_| "{}".to_string());
    let tmp = PathBuf::from(format!("{shown}.tmp"));
    let write = std::fs::write(&tmp, body).and_then(|_| std::fs::rename(&tmp, &path));
    match write {
        Ok(()) => (
            true,
            "Performance FastFlags applied. Reopen Roblox to use them.".to_string(),
            Some(shown),
        ),
        Err(e) => {
            let hint = if cfg!(target_os = "macos") && e.kind() == std::io::ErrorKind::PermissionDenied {
                " Allow Astra under System Settings > Privacy & Security > App Management, then try again."
            } else {
                ""
            };
            (false, format!("FastFlags failed: {e}.{hint}"), Some(shown))
        }
    }
}
