//! "Open at login" as a LaunchAgent in the user's own Library. No helper and no
//! administrator rights: deleting the file is the whole uninstall story.

use std::path::{Path, PathBuf};

use serde_json::Value;

const LABEL: &str = "com.eimacon.astra.login";

fn agent_path() -> PathBuf {
    crate::paths::home_dir().join("Library/LaunchAgents").join(format!("{LABEL}.plist"))
}

/// The `.app` this process runs from, when it is somewhere permanent.
fn installed_bundle(exe: &Path) -> Result<PathBuf, String> {
    let bundle = exe
        .ancestors()
        .find(|p| p.extension().is_some_and(|e| e == "app"))
        .ok_or("Open at login needs the packaged Astra app.")?;
    // Opened from the disk image, or run by macOS from a temporary copy.
    if bundle.starts_with("/Volumes") || bundle.to_string_lossy().contains("/AppTranslocation/") {
        return Err("Move Astra to your Applications folder first.".into());
    }
    Ok(bundle.to_path_buf())
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn plist_for(bundle: &Path) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>{LABEL}</string>
  <key>ProgramArguments</key>
  <array><string>/usr/bin/open</string><string>{}</string></array>
  <key>RunAtLoad</key><true/>
</dict>
</plist>
"#,
        escape(&bundle.display().to_string())
    )
}

pub fn enable() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("Could not locate Astra: {e}"))?;
    let text = plist_for(&installed_bundle(&exe)?);
    let path = agent_path();
    if std::fs::read_to_string(&path).is_ok_and(|old| old == text) {
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("Could not add the login item: {e}"))?;
    }
    std::fs::write(&path, text).map_err(|e| format!("Could not add the login item: {e}"))
}

pub fn disable() -> Result<(), String> {
    match std::fs::remove_file(agent_path()) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("Could not remove the login item: {e}"))
        }
        _ => Ok(()),
    }
}

/// Reconcile the login item with the saved setting at every launch, so moving
/// the app repairs itself.
pub fn sync(config: &Value) {
    let result = if config["startup"]["launch_at_login"].as_bool().unwrap_or(false) {
        enable()
    } else {
        disable()
    };
    if let Err(e) = result {
        eprintln!("[Astra] {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_permanent_bundle_can_open_at_login() {
        let ok = installed_bundle(Path::new("/Applications/Astra.app/Contents/MacOS/Astra"));
        assert_eq!(ok, Ok(PathBuf::from("/Applications/Astra.app")));
        for bad in [
            "/Volumes/Astra/Astra.app/Contents/MacOS/Astra",
            "/private/var/folders/x/T/AppTranslocation/1/d/Astra.app/Contents/MacOS/Astra",
            "/Users/me/astra/target/release/Astra",
        ] {
            assert!(installed_bundle(Path::new(bad)).is_err(), "{bad}");
        }
    }

    #[test]
    fn paths_are_escaped_in_the_plist() {
        assert!(plist_for(Path::new("/Apps/A & B/Astra.app")).contains("/Apps/A &amp; B/Astra.app"));
    }
}
