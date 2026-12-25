//! "Start with Windows", implemented as the one thing Windows actually reads:
//! a value under `HKCU\...\CurrentVersion\Run`.
//!
//! Nothing is scheduled, no service is installed and no administrator rights are
//! needed — the entry simply names the exe to start when this user signs in, and
//! Task Manager's Startup tab shows it like any other app. Removing the value is
//! the whole uninstall story, which is why it is kept in one place here.

use serde_json::Value;
use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ,
};

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

/// The value name. Task Manager shows this in its Startup list.
pub const VALUE_NAME: &str = "Astra";

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Owns an HKEY so every early return closes it.
struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { RegCloseKey(self.0) };
        }
    }
}

fn open(access: u32) -> Option<Key> {
    let path = wide(RUN_KEY);
    let mut handle: HKEY = std::ptr::null_mut();
    let status = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, path.as_ptr(), 0, access, &mut handle) };
    (status == ERROR_SUCCESS && !handle.is_null()).then_some(Key(handle))
}

/// Read one string value from the Run key.
fn read_entry(name: &str) -> Option<String> {
    let key = open(KEY_READ)?;
    let name = wide(name);

    let mut kind: u32 = 0;
    let mut size: u32 = 0;
    let status = unsafe {
        RegQueryValueExW(
            key.0,
            name.as_ptr(),
            std::ptr::null_mut(),
            &mut kind,
            std::ptr::null_mut(),
            &mut size,
        )
    };
    if status != ERROR_SUCCESS || size == 0 {
        return None;
    }

    let mut buffer = vec![0u16; (size as usize / 2) + 1];
    let mut size = (buffer.len() * 2) as u32;
    let status = unsafe {
        RegQueryValueExW(
            key.0,
            name.as_ptr(),
            std::ptr::null_mut(),
            &mut kind,
            buffer.as_mut_ptr() as *mut u8,
            &mut size,
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }

    let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    let text = String::from_utf16_lossy(&buffer[..len]);
    (!text.trim().is_empty()).then_some(text)
}

fn write_entry(name: &str, command: &str) -> Result<(), String> {
    let path = wide(RUN_KEY);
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
        return Err(format!("Windows refused the startup entry (error {status})."));
    }
    let key = Key(handle);

    let name = wide(name);
    let command = wide(command);
    let status = unsafe {
        RegSetValueExW(
            key.0,
            name.as_ptr(),
            0,
            REG_SZ,
            command.as_ptr() as *const u8,
            (command.len() * 2) as u32,
        )
    };
    if status != ERROR_SUCCESS {
        return Err(format!("Windows refused the startup entry (error {status})."));
    }
    Ok(())
}

fn delete_entry(name: &str) -> Result<(), String> {
    let Some(key) = open(KEY_READ | KEY_WRITE) else {
        return Ok(());
    };
    let name = wide(name);
    let status = unsafe { RegDeleteValueW(key.0, name.as_ptr()) };
    // Already gone is success: this runs on every launch when the setting is off.
    if status == ERROR_SUCCESS || status == ERROR_FILE_NOT_FOUND {
        Ok(())
    } else {
        Err(format!(
            "Windows refused to remove the startup entry (error {status})."
        ))
    }
}

/// The command Windows would run, if the entry exists.
pub fn registered_command() -> Option<String> {
    read_entry(VALUE_NAME)
}

fn exe_path() -> Result<std::path::PathBuf, String> {
    std::env::current_exe().map_err(|e| format!("Could not locate NileV4.exe: {e}"))
}

fn command_for(exe: &std::path::Path) -> String {
    // Quoted because the usual install path is under the user profile and can
    // contain spaces ("C:\Users\First Last\AppData\...").
    format!("\"{}\"", exe.display())
}

/// Compare the registered command with a path, ignoring quotes and case.
fn same_target(command: &str, exe: &std::path::Path) -> bool {
    let normalise = |text: &str| {
        text.trim()
            .trim_matches('"')
            .replace('/', "\\")
            .to_ascii_lowercase()
    };
    normalise(command) == normalise(&exe.display().to_string())
}

/// Add or refresh the Run entry for this exe.
pub fn enable() -> Result<(), String> {
    let exe = exe_path()?;
    write_entry(VALUE_NAME, &command_for(&exe))
}

/// Remove the Run entry, if it is there.
pub fn disable() -> Result<(), String> {
    delete_entry(VALUE_NAME)
}

/// Reconcile the Run entry with the saved setting.
///
/// Called at every launch, so the entry always names the exe the user actually
/// runs: moving the folder, updating in place or switching between a portable
/// copy and the installed one repairs itself instead of breaking silently.
///
/// When the setting is off the entry is only removed if it points at *this*
/// exe, so a portable copy cannot delete the startup entry of an installed one.
pub fn sync(cfg: &Value) {
    let wanted = cfg["startup"]["launch_at_login"].as_bool().unwrap_or(false);
    if wanted {
        if let Err(error) = enable() {
            eprintln!("[Nile V4] {error}");
        }
        return;
    }

    let Ok(exe) = exe_path() else { return };
    match registered_command() {
        Some(command) if same_target(&command, &exe) => {
            if let Err(error) = disable() {
                eprintln!("[Nile V4] {error}");
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn commands_are_quoted_for_paths_with_spaces() {
        let command = command_for(Path::new(
            r"C:\Users\First Last\AppData\Local\Programs\NileV4\NileV4.exe",
        ));
        assert!(command.starts_with('"') && command.ends_with('"'));
    }

    #[test]
    fn quoted_and_unquoted_paths_match_case_insensitively() {
        let exe = Path::new(r"C:\Apps\NileV4\NileV4.exe");
        assert!(same_target(r#""C:\Apps\NileV4\NileV4.exe""#, exe));
        assert!(same_target(r"C:\apps\nilev4\NILEV4.EXE", exe));
        assert!(same_target(r#"  "C:/Apps/NileV4/NileV4.exe"  "#, exe));
    }

    #[test]
    fn another_copy_is_not_this_copy() {
        let exe = Path::new(r"C:\Apps\NileV4\NileV4.exe");
        assert!(!same_target(r#""D:\Old\NileV4.exe""#, exe));
        // An entry with arguments is not something this code wrote.
        assert!(!same_target(r#""C:\Apps\NileV4\NileV4.exe" --restarted"#, exe));
    }

    /// The real thing: write, read back and remove a value under the same key
    /// Windows reads at sign-in. Uses a self-test value name so it can never
    /// touch the entry the app manages.
    #[test]
    fn run_entry_round_trips() {
        const PROBE: &str = "NileV4 SelfTest";
        let _ = delete_entry(PROBE);
        assert!(read_entry(PROBE).is_none(), "probe should start absent");

        let command = r#""C:\Nowhere\NileV4.exe""#;
        write_entry(PROBE, command).expect("write Run value");
        assert_eq!(read_entry(PROBE).as_deref(), Some(command));

        delete_entry(PROBE).expect("delete Run value");
        assert!(read_entry(PROBE).is_none(), "probe should be removed again");
    }
}
