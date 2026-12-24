//! Game detection and launching for the Launch tab.
//!
//! Detection is deliberately read-only and cheap: it reads the Steam library
//! manifests, the Epic manifests, and the local Roblox install, and it never
//! starts a launcher just to ask what exists. Nothing here needs elevation.
//!
//! Launching goes through `ShellExecuteW` (or `open` on macOS), so the registered protocol handler
//! decides what happens (`roblox://`, `steam://`, `com.epicgames.launcher://`).
//! Only those three schemes are accepted — a hand-edited config cannot use this
//! to run an arbitrary shell protocol.

use std::ffi::OsStr;
#[cfg(windows)]
use std::os::windows::ffi::OsStrExt;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};
#[cfg(windows)]
use windows_sys::Win32::UI::Shell::ShellExecuteW;
#[cfg(windows)]
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

#[cfg(windows)]
use crate::system::CREATE_NO_WINDOW;

/// BedWars by Easy.gg — the experience the Launch tab offers directly.
pub const BEDWARS_PLACE_ID: &str = "6872265039";

const ALLOWED_SCHEMES: [&str; 3] = [
    "roblox://",
    "steam://",
    "com.epicgames.launcher://",
];

/// Every game this build can find, plus Roblox's two shortcuts.
pub fn detect() -> Value {
    let mut items: Vec<Value> = Vec::new();

    if roblox_installed() {
        items.push(json!({
            "id": "roblox", "name": "Roblox", "source": "Roblox",
            "detail": "Player · opens the home screen",
            "kind": "uri", "target": "roblox://",
        }));
        items.push(json!({
            "id": "bedwars", "name": "BedWars", "source": "Roblox",
            "detail": "Easy.gg · place 6872265039",
            "kind": "uri",
            "target": format!("roblox://experiences/start?placeId={BEDWARS_PLACE_ID}"),
        }));
    }

    items.extend(steam_games());
    items.extend(epic_games());

    json!({ "ok": true, "items": items, "roblox": roblox_installed() })
}

#[cfg(target_os = "macos")]
fn roblox_installed() -> bool {
    crate::system::roblox_version_dir().is_some()
}

#[cfg(windows)]
fn roblox_installed() -> bool {
    crate::system::roblox_version_dir().is_some() || protocol_installed("roblox")
}

#[cfg(windows)]
/// Is a URL protocol registered for the current user or machine?
fn protocol_installed(scheme: &str) -> bool {
    let key = format!(r"HKCU\Software\Classes\{scheme}");
    std::process::Command::new("reg.exe")
        .args(["query", &key])
        .creation_flags(CREATE_NO_WINDOW)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

#[cfg(windows)]
fn registry_value(key: &str, name: &str) -> Option<String> {
    let out = std::process::Command::new("reg.exe")
        .args(["query", key, "/v", name])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.first().map(|t| t.eq_ignore_ascii_case(name)) != Some(true) {
            continue;
        }
        // The value can contain spaces, so take everything after the type
        // marker instead of splitting the line into fields.
        for marker in ["REG_SZ", "REG_EXPAND_SZ"] {
            if let Some(pos) = line.find(marker) {
                let value = line[pos + marker.len()..].trim();
                if !value.is_empty() {
                    return Some(value.to_string());
                }
            }
        }
    }
    None
}

#[cfg(target_os = "macos")]
fn steam_roots() -> Vec<PathBuf> {
    vec![crate::paths::home_dir().join("Library/Application Support/Steam")]
}

#[cfg(windows)]
/// Steam root candidates, whether or not Steam has been run.
fn steam_roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Some(path) = registry_value(r"HKCU\Software\Valve\Steam", "SteamPath") {
        roots.push(PathBuf::from(path.replace('/', "\\")));
    }
    for key in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Ok(base) = std::env::var(key) {
            roots.push(Path::new(&base).join("Steam"));
        }
    }
    roots.sort();
    roots.dedup();
    roots
}

/// Every quoted pair on a VDF/ACF line: `"key"  "value"`.
fn quoted_tokens(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    for ch in line.chars() {
        match ch {
            '"' => {
                if in_quotes {
                    out.push(std::mem::take(&mut current));
                }
                in_quotes = !in_quotes;
            }
            _ if in_quotes => current.push(ch),
            _ => {}
        }
    }
    out
}

/// Library folders from `libraryfolders.vdf`, covering both the modern
/// `"path" "…"` layout and the older `"1" "D:\\SteamLibrary"` one.
fn library_folders(steam: &Path) -> Vec<PathBuf> {
    let vdf = steam.join("steamapps").join("libraryfolders.vdf");
    let Ok(text) = std::fs::read_to_string(&vdf) else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for line in text.lines() {
        let tokens = quoted_tokens(line);
        if tokens.len() < 2 {
            continue;
        }
        let is_path = tokens[0].eq_ignore_ascii_case("path");
        let is_numbered = tokens[0].chars().all(|c| c.is_ascii_digit());
        if is_path || is_numbered {
            let candidate = PathBuf::from(tokens[1].replace("\\\\", "\\"));
            if candidate.join("steamapps").is_dir() {
                out.push(candidate);
            }
        }
    }
    out
}

fn steam_games() -> Vec<Value> {
    let mut roots = steam_roots();
    roots.retain(|root| root.is_dir());

    let mut libraries: Vec<PathBuf> = roots.clone();
    for root in &roots {
        libraries.extend(library_folders(root));
    }
    libraries.sort();
    libraries.dedup();

    let mut items = Vec::new();
    for library in libraries {
        let apps = library.join("steamapps");
        let Ok(entries) = std::fs::read_dir(&apps) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = path.file_name().and_then(OsStr::to_str).unwrap_or("");
            if !name.starts_with("appmanifest_") || !name.ends_with(".acf") {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let mut app_id = String::new();
            let mut title = String::new();
            for line in text.lines() {
                let tokens = quoted_tokens(line);
                if tokens.len() < 2 {
                    continue;
                }
                if tokens[0] == "appid" {
                    app_id = tokens[1].clone();
                } else if tokens[0] == "name" {
                    title = tokens[1].clone();
                }
            }
            if app_id.is_empty() || title.is_empty() {
                continue;
            }
            items.push(json!({
                "id": format!("steam-{app_id}"),
                "name": title,
                "source": "Steam",
                "detail": format!("app {app_id}"),
                "kind": "uri",
                "target": format!("steam://rungameid/{app_id}"),
            }));
        }
    }
    items.sort_by_key(|item| item["name"].as_str().unwrap_or("").to_ascii_lowercase());
    items.dedup_by(|a, b| a["id"] == b["id"]);
    items
}

fn epic_games() -> Vec<Value> {
    #[cfg(target_os = "macos")]
    let manifests = crate::paths::home_dir()
        .join("Library/Application Support/Epic/EpicGamesLauncher/Data/Manifests");
    #[cfg(windows)]
    let manifests = PathBuf::from(r"C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests");
    let Ok(entries) = std::fs::read_dir(&manifests) else {
        return Vec::new();
    };

    let mut items = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(OsStr::to_str) != Some("item") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(manifest) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        if manifest["bIsIncomplete"].as_bool().unwrap_or(false) {
            continue;
        }
        let (Some(title), Some(app)) = (
            manifest["DisplayName"].as_str(),
            manifest["AppName"].as_str(),
        ) else {
            continue;
        };
        items.push(json!({
            "id": format!("epic-{app}"),
            "name": title,
            "source": "Epic",
            "detail": app,
            "kind": "uri",
            "target": format!("com.epicgames.launcher://apps/{app}?action=launch&silent=true"),
        }));
    }
    items.sort_by_key(|item| item["name"].as_str().unwrap_or("").to_ascii_lowercase());
    items
}

/// `open` exits non-zero when nothing handles the link or file.
#[cfg(target_os = "macos")]
fn shell_open(target: &str) -> bool {
    std::process::Command::new("/usr/bin/open")
        .arg(target)
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

#[cfg(windows)]
fn shell_open(target: &str) -> bool {
    let operation: Vec<u16> = OsStr::new("open")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let file: Vec<u16> = OsStr::new(target)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    // ShellExecuteW returns a value > 32 on success (the old ShellExecute
    // contract), so this is not a plain BOOL.
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            operation.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    result as isize > 32
}

/// A `.app` is a folder, so `is_file` alone would reject every Mac app.
fn is_app_bundle(target: &str) -> bool {
    cfg!(target_os = "macos") && target.ends_with(".app") && Path::new(target).is_dir()
}

/// Launch one entry produced by `detect` (or a custom exe).
pub fn launch(kind: &str, target: &str) -> Value {
    let target = target.trim();
    if target.is_empty() {
        return json!({ "ok": false, "message": "Nothing to launch." });
    }

    match kind {
        "exe" => {
            if !(Path::new(target).is_file() || is_app_bundle(target)) {
                return json!({
                    "ok": false,
                    "message": format!("{target} is not there any more. Re-add the game."),
                });
            }
            if shell_open(target) {
                json!({ "ok": true, "message": "Launching…" })
            } else {
                json!({ "ok": false, "message": "That file could not be started." })
            }
        }
        "uri" => {
            let lower = target.to_ascii_lowercase();
            if !ALLOWED_SCHEMES.iter().any(|s| lower.starts_with(s)) {
                return json!({ "ok": false, "message": "Unsupported launch link." });
            }
            if shell_open(target) {
                json!({ "ok": true, "message": "Launching…" })
            } else {
                json!({
                    "ok": false,
                    "message": "That game's launcher is not installed (the link had no handler).",
                })
            }
        }
        other => json!({ "ok": false, "message": format!("Unknown launch kind '{other}'.") }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vdf_tokens_split_key_and_value() {
        assert_eq!(
            quoted_tokens("\t\t\"path\"\t\t\"C:\\\\Games\\\\Steam\""),
            vec!["path".to_string(), "C:\\\\Games\\\\Steam".to_string()]
        );
        assert_eq!(
            quoted_tokens("\"appid\"\t\t\"730\""),
            vec!["appid".to_string(), "730".to_string()]
        );
        assert!(quoted_tokens("\t\"0\"").len() == 1);
    }

    #[test]
    fn unsupported_schemes_are_refused() {
        for bad in ["file:///C:/Windows/System32/cmd.exe", "javascript:alert(1)", "cmd://x"] {
            let result = launch("uri", bad);
            assert_eq!(result["ok"], json!(false), "{bad} should be refused");
        }
    }

    #[test]
    fn missing_executables_are_refused() {
        let result = launch("exe", r"C:\definitely-not-here\nope.exe");
        assert_eq!(result["ok"], json!(false));
    }

    #[test]
    fn empty_targets_are_refused() {
        assert_eq!(launch("uri", "   ")["ok"], json!(false));
    }

    #[test]
    fn bedwars_link_uses_the_published_place() {
        assert_eq!(BEDWARS_PLACE_ID, "6872265039");
    }
}
