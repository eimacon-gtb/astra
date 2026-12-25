//! macOS will not let an app send clicks or filter keys until the user allows
//! it. This module reports that state and walks the user to the right pane.
//!
//! Up to macOS 27.2 the switch is under Accessibility. macOS 27.3 split it:
//! posting input now sits under "System & App Protection Override", while
//! permission granted before the update keeps working.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Instant;

use serde_json::{json, Value};

use crate::ffi;

fn check() -> bool {
    ffi::ax_trusted() || unsafe { ffi::CGPreflightPostEventAccess() }
}

/// Cached for a second, because the click loop asks before every click.
pub fn granted() -> bool {
    static GRANTED: AtomicBool = AtomicBool::new(false);
    static CHECKED_AT: AtomicU64 = AtomicU64::new(0);
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

    // Offset by one second so the first call always checks.
    let now = START.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1000;
    if now - CHECKED_AT.load(Ordering::Relaxed).min(now) >= 1000 {
        GRANTED.store(check(), Ordering::Relaxed);
        CHECKED_AT.store(now, Ordering::Relaxed);
    }
    GRANTED.load(Ordering::Relaxed)
}

fn parse_version(text: &str) -> (u32, u32) {
    let mut parts = text.trim().split('.').map(|p| p.parse().unwrap_or(0));
    (parts.next().unwrap_or(0), parts.next().unwrap_or(0))
}

fn os_version() -> (u32, u32) {
    parse_version(&crate::system::sysctl_string("kern.osproductversion").unwrap_or_default())
}

fn pane(version: (u32, u32)) -> &'static str {
    if version >= (27, 3) {
        "System & App Protection Override"
    } else {
        "Accessibility"
    }
}

pub fn status() -> Value {
    json!({ "ok": true, "granted": granted(), "pane": pane(os_version()) })
}

/// Register Astra with macOS and open the settings pane that grants access.
pub fn request() -> Value {
    if !check() {
        let split = os_version() >= (27, 3);
        unsafe { ffi::CGRequestPostEventAccess() };
        if !split {
            ffi::ax_prompt();
        }
        let link = if split {
            "x-apple.systempreferences:com.apple.preference.security"
        } else {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
        };
        let _ = std::process::Command::new("/usr/bin/open").arg(link).status();
    }
    status()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pane_follows_the_macos_version() {
        assert_eq!(pane(parse_version("15.6.1")), "Accessibility");
        assert_eq!(pane(parse_version("27.2")), "Accessibility");
        assert_eq!(pane(parse_version("27.3")), "System & App Protection Override");
        assert_eq!(pane(parse_version("28.0\n")), "System & App Protection Override");
    }
}
