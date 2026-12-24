//! App-level macOS behaviour: the menu bar and staying awake in the background.

use muda::{Menu, PredefinedMenuItem, Submenu};
use objc2_foundation::{ns_string, NSActivityOptions, NSProcessInfo};

/// Without a menu, Cmd+Q, Cmd+W and copy/paste do nothing in a Mac app.
pub fn install_menu() -> muda::Result<Menu> {
    let separator = PredefinedMenuItem::separator;
    let app = Submenu::with_items(
        "Astra",
        true,
        &[
            &PredefinedMenuItem::hide(None),
            &PredefinedMenuItem::hide_others(None),
            &PredefinedMenuItem::show_all(None),
            &separator(),
            &PredefinedMenuItem::quit(None),
        ],
    )?;
    let edit = Submenu::with_items(
        "Edit",
        true,
        &[
            &PredefinedMenuItem::undo(None),
            &PredefinedMenuItem::redo(None),
            &separator(),
            &PredefinedMenuItem::cut(None),
            &PredefinedMenuItem::copy(None),
            &PredefinedMenuItem::paste(None),
            &PredefinedMenuItem::select_all(None),
        ],
    )?;
    let window = Submenu::with_items(
        "Window",
        true,
        &[&PredefinedMenuItem::minimize(None), &PredefinedMenuItem::close_window(None)],
    )?;
    let menu = Menu::with_items(&[&app, &edit, &window])?;
    menu.init_for_nsapp();
    Ok(menu)
}

/// Opt out of App Nap for the life of the process. Astra works while the game
/// is in front, which is exactly when macOS would slow its timers down.
pub fn stay_responsive() {
    let activity = NSProcessInfo::processInfo().beginActivityWithOptions_reason(
        NSActivityOptions::UserInitiatedAllowingIdleSystemSleep | NSActivityOptions::LatencyCritical,
        ns_string!("Clicks and hotkeys run while another app is in front"),
    );
    std::mem::forget(activity);
}
