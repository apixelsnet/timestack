//! A settings file: TimeStack's settings and spaces as plain JSON, to carry
//! to another PC (Settings › Backup and restore › Export settings). It holds
//! no passwords, keys or accounts; on the new PC you sign in to your
//! accounts again. Settings that only make sense on one PC (start with
//! Windows, the backup folder, the app lock and the like) are left out when
//! exporting and kept as they are when importing.
//!
//! ```json
//! { "timestack": "settings", "version": 1, "exported": "2026-11-25",
//!   "settings": { "theme": "dark" }, "spaces": [ { "id": "work" } ] }
//! ```
//!
//! Feature doc: docs/features/29-storage-backup-and-import.md

use serde_json::{Map, Value, json};

use crate::Space;

/// Settings that belong to one PC: never exported, never replaced by an import.
pub const DEVICE_KEYS: [&str; 21] = [
    "autostart",
    "startMode",
    "onClose",
    "keepReady",
    "backupDir",
    "backupAuto",
    "backupEvery",
    "backupKeep",
    "mirrors",
    "updates",
    "beta",
    "jumplist",
    "taskbarFocus",
    "taskbarBadge",
    "mcpOn",
    "sigs",
    "sigProfiles",
    "sigUse",
    "welcomed",
    "appLock",
    "lockAfter",
];

const KIND: &str = "settings";
const VERSION: u64 = 1;

/// The file for `settings` and `spaces`, made on `date`.
#[must_use]
pub fn to_file(settings: &Value, spaces: &[Space], date: &str) -> Value {
    let mut s = settings.as_object().cloned().unwrap_or_default();
    for k in DEVICE_KEYS {
        s.remove(k);
    }
    json!({ "timestack": KIND, "version": VERSION, "exported": date, "settings": s, "spaces": spaces })
}

/// What a settings file holds.
#[derive(Debug)]
pub struct SettingsFile {
    /// The settings, without device keys.
    pub settings: Map<String, Value>,
    /// The spaces, in order.
    pub spaces: Vec<Space>,
}

/// Reads a settings file.
///
/// # Errors
/// When the text is not a TimeStack settings file, or is from a newer version.
pub fn from_file(text: &str) -> Result<SettingsFile, String> {
    let v: Value = serde_json::from_str(text).map_err(|_| "This is not a TimeStack settings file.".to_owned())?;
    if v.get("timestack").and_then(Value::as_str) != Some(KIND) {
        return Err("This is not a TimeStack settings file.".to_owned());
    }
    if v.get("version").and_then(Value::as_u64).is_none_or(|n| n > VERSION) {
        return Err("This settings file is from a newer TimeStack. Update TimeStack first.".to_owned());
    }
    let mut settings = v.get("settings").and_then(Value::as_object).cloned().unwrap_or_default();
    for k in DEVICE_KEYS {
        settings.remove(k);
    }
    let spaces: Vec<Space> = match v.get("spaces") {
        Some(s) => serde_json::from_value(s.clone()).map_err(|e| format!("The spaces in this file cannot be read: {e}"))?,
        None => Vec::new(),
    };
    Ok(SettingsFile { settings, spaces })
}

/// This PC's settings with an imported file's laid over them; this PC's
/// device settings stay.
#[must_use]
pub fn merge(local: &Value, imported: &Map<String, Value>) -> Value {
    let mut out = imported.clone();
    if let Some(l) = local.as_object() {
        for k in DEVICE_KEYS {
            match l.get(k) {
                Some(v) => {
                    out.insert(k.to_owned(), v.clone());
                }
                None => {
                    out.remove(k);
                }
            }
        }
    }
    Value::Object(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::space::default_spaces;

    #[test]
    fn a_file_carries_settings_and_spaces_but_not_this_pcs_own() {
        let here = json!({"theme": "dark", "autostart": false, "appLock": true, "backupDir": "D:\\Backups", "lead": 15});
        let file = to_file(&here, &default_spaces(), "2026-11-25");
        let text = file.to_string();
        assert!(!text.contains("autostart") && !text.contains("appLock") && !text.contains("Backups"), "device keys left out");
        let read = from_file(&text).unwrap();
        assert_eq!(read.spaces.len(), 3, "spaces carried");
        assert_eq!(read.settings.get("lead"), Some(&json!(15)), "settings carried");

        let there = json!({"theme": "light", "autostart": true, "welcomed": true});
        let merged = merge(&there, &read.settings);
        assert_eq!(merged["theme"], "dark", "imported setting wins");
        assert_eq!(merged["autostart"], true, "this PC's start with Windows stays");
        assert_eq!(merged["welcomed"], true, "this PC's device keys stay");
        assert!(merged.get("appLock").is_none(), "no app lock brought over");
    }

    #[test]
    fn other_files_are_refused() {
        assert!(from_file("not json").is_err(), "not JSON");
        assert!(from_file(r#"{"timestack":"backup","version":1}"#).is_err(), "another kind");
        assert!(from_file(r#"{"timestack":"settings","version":9}"#).is_err(), "newer version");
        let sneaky = r#"{"timestack":"settings","version":1,"settings":{"appLock":false,"theme":"dark"}}"#;
        assert!(from_file(sneaky).unwrap().settings.get("appLock").is_none(), "a file cannot turn off the app lock");
    }
}
