//! Saved setting bundles ("profiles") and the Roblox auto-switch rule.
//!
//! A profile is a snapshot of the parts of the config that describe *how Astra
//! clicks and looks*: speed, duty cycle, trigger mode, accuracy mode, the
//! keybind, the CPS ceiling and the theme. Everything else (tweaks, DNS, mouse
//! tracking, launcher entries) is global, so applying a profile can never
//! silently change a machine setting.
//!
//! Applying is deliberately a two-step: `values()` reads a stored snapshot,
//! and the bridge writes it into the config and the live engine. This module
//! stays free of the engine so it can be unit tested.

use serde_json::{json, Value};

/// Names longer than this are truncated rather than rejected, so a paste from
/// a long gaming tag still produces a usable profile.
const MAX_NAME_CHARS: usize = 40;

/// Upper bound on stored profiles. Each entry is a handful of numbers, so this
/// is about keeping the picker readable, not about disk or memory.
pub const MAX_PROFILES: usize = 24;

/// Trim a user-supplied name, returning `None` when nothing usable is left.
pub fn clean_name(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let name: String = trimmed.chars().take(MAX_NAME_CHARS).collect();
    Some(name)
}

/// Snapshot the profile-owned fields out of the nested config tree.
pub fn snapshot(cfg: &Value, name: &str) -> Value {
    json!({
        "name": name,
        "autoclicker": cfg["autoclicker"].clone(),
        "ui": cfg["ui"].clone(),
        "macros": cfg["macros"].clone(),
        "socd": cfg["movement"]["socd"].clone(),
    })
}

/// Stored profiles, always as an array even if the file was hand-edited.
pub fn list(cfg: &Value) -> Vec<Value> {
    cfg["profiles"]["list"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

pub fn find(cfg: &Value, name: &str) -> Option<Value> {
    list(cfg)
        .into_iter()
        .find(|entry| entry["name"].as_str().map(|n| n.eq_ignore_ascii_case(name)).unwrap_or(false))
}

/// Save the current settings under `name`, replacing a same-named profile.
/// Returns false when the name is unusable or the list is full.
pub fn upsert(cfg: &mut Value, name: &str) -> bool {
    let Some(name) = clean_name(name) else {
        return false;
    };
    let entry = snapshot(cfg, &name);

    if !cfg["profiles"].is_object() {
        cfg["profiles"] = json!({ "list": [], "auto": { "enabled": false, "name": "" } });
    }

    let existing = list(cfg);
    let position = existing.iter().position(|p| {
        p["name"]
            .as_str()
            .map(|n| n.eq_ignore_ascii_case(&name))
            .unwrap_or(false)
    });

    let mut next = existing;
    match position {
        Some(index) => next[index] = entry,
        None => {
            if next.len() >= MAX_PROFILES {
                return false;
            }
            next.push(entry);
        }
    }
    next.sort_by_key(|p| p["name"].as_str().unwrap_or("").to_ascii_lowercase());
    cfg["profiles"]["list"] = Value::Array(next);
    true
}

/// Remove a profile, and clear the auto-switch rule when it pointed at it.
pub fn remove(cfg: &mut Value, name: &str) -> bool {
    let existing = list(cfg);
    let kept: Vec<Value> = existing
        .into_iter()
        .filter(|p| {
            !p["name"]
                .as_str()
                .map(|n| n.eq_ignore_ascii_case(name))
                .unwrap_or(false)
        })
        .collect();
    cfg["profiles"]["list"] = Value::Array(kept);

    if cfg["profiles"]["auto"]["name"]
        .as_str()
        .map(|n| n.eq_ignore_ascii_case(name))
        .unwrap_or(false)
    {
        // Turn the rule off as well as clearing its name: an armed switch that
        // points at nothing is a confusing state to come back to.
        cfg["profiles"]["auto"]["name"] = json!("");
        cfg["profiles"]["auto"]["enabled"] = json!(false);
    }
    true
}

/// The auto-switch rule as `(enabled, name)`.
pub fn auto_rule(cfg: &Value) -> (bool, String) {
    (
        cfg["profiles"]["auto"]["enabled"].as_bool().unwrap_or(false),
        cfg["profiles"]["auto"]["name"]
            .as_str()
            .unwrap_or("")
            .to_string(),
    )
}

/// Set the auto-switch rule. A rule that names no existing profile is stored
/// but reported as off, so a deleted profile cannot leave a dangling apply.
pub fn set_auto(cfg: &mut Value, enabled: bool, name: &str) -> Value {
    let known = find(cfg, name).is_some();
    let name = if known { name } else { "" };
    if !cfg["profiles"].is_object() {
        cfg["profiles"] = json!({ "list": [] });
    }
    if !cfg["profiles"]["auto"].is_object() {
        cfg["profiles"]["auto"] = json!({ "enabled": false, "name": "" });
    }
    cfg["profiles"]["auto"]["enabled"] = json!(enabled && known);
    cfg["profiles"]["auto"]["name"] = json!(name);
    json!({ "enabled": enabled && known, "name": name })
}

/// One-line summary used by the picker rows.
pub fn summary(entry: &Value) -> String {
    let cps = entry["autoclicker"]["cps"].as_f64().unwrap_or(0.0);
    let duty = entry["autoclicker"]["duty_cycle"].as_f64().unwrap_or(0.0);
    let trigger = entry["autoclicker"]["trigger_mode"].as_str().unwrap_or("toggle");
    let accuracy = entry["autoclicker"]["accuracy_mode"].as_str().unwrap_or("normal");
    format!("{cps:.2} CPS · duty {duty:.0}% · {trigger} · {accuracy}")
}

// ---------------------------------------------------------------------------
// Which profile the engine is currently running, so the page can re-sync its
// controls after an automatic switch. Written by the bridge, read by the
// stats poll (one IPC hop the page already makes).
// ---------------------------------------------------------------------------

use std::sync::Mutex;

static CURRENT: Mutex<String> = Mutex::new(String::new());

pub fn set_current(name: &str) {
    if let Ok(mut slot) = CURRENT.lock() {
        if slot.as_str() == name {
            return;
        }
        slot.clear();
        slot.push_str(name);
    }
}

pub fn current() -> String {
    CURRENT.lock().map(|s| s.clone()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config;

    fn base() -> Value {
        config::merge(&config::defaults(), &Value::Null)
    }

    #[test]
    fn snapshot_captures_the_clicker_and_theme() {
        let mut cfg = base();
        cfg["autoclicker"]["cps"] = json!(250.0);
        cfg["autoclicker"]["duty_cycle"] = json!(12.0);
        cfg["ui"]["theme"] = json!(2);
        let entry = snapshot(&cfg, "Bedwars");
        assert_eq!(entry["name"], json!("Bedwars"));
        assert_eq!(entry["autoclicker"]["cps"], json!(250.0));
        assert_eq!(entry["autoclicker"]["duty_cycle"], json!(12.0));
        assert_eq!(entry["ui"]["theme"], json!(2));
    }

    #[test]
    fn upsert_replaces_case_insensitively_and_sorts() {
        let mut cfg = base();
        cfg["autoclicker"]["cps"] = json!(50.0);
        assert!(upsert(&mut cfg, "bedwars"));
        cfg["autoclicker"]["cps"] = json!(300.0);
        assert!(upsert(&mut cfg, "BedWars"));
        assert!(upsert(&mut cfg, "Main"));
        let names: Vec<String> = list(&cfg)
            .iter()
            .map(|p| p["name"].as_str().unwrap_or("").to_string())
            .collect();
        assert_eq!(names, vec!["BedWars", "Main"]);
        assert_eq!(find(&cfg, "BEDWARS").unwrap()["autoclicker"]["cps"], json!(300.0));
    }

    #[test]
    fn blank_names_are_rejected() {
        let mut cfg = base();
        assert!(!upsert(&mut cfg, "   "));
        assert!(list(&cfg).is_empty());
    }

    #[test]
    fn removing_the_auto_profile_clears_the_rule() {
        let mut cfg = base();
        assert!(upsert(&mut cfg, "Bedwars"));
        set_auto(&mut cfg, true, "Bedwars");
        assert_eq!(auto_rule(&cfg), (true, "Bedwars".to_string()));
        remove(&mut cfg, "bedwars");
        assert_eq!(auto_rule(&cfg), (false, String::new()));
    }

    #[test]
    fn auto_rule_refuses_an_unknown_profile() {
        let mut cfg = base();
        let applied = set_auto(&mut cfg, true, "Nope");
        assert_eq!(applied["enabled"], json!(false));
        assert_eq!(auto_rule(&cfg).0, false);
    }

    #[test]
    fn list_cap_is_enforced() {
        let mut cfg = base();
        for i in 0..MAX_PROFILES {
            assert!(upsert(&mut cfg, &format!("p{i}")));
        }
        assert!(!upsert(&mut cfg, "one-too-many"));
        assert_eq!(list(&cfg).len(), MAX_PROFILES);
    }
}
