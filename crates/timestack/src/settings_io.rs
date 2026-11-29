//! Export settings and Import settings (Settings › Backup and restore, and
//! the first-start setup): the settings file of `timestack_core::settings_file`,
//! written to Downloads and read from a file you pick. There is no sync
//! server: on another PC you import the file and sign in to your accounts
//! again.
//!
//! Feature doc: docs/features/29-storage-backup-and-import.md

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use timestack_core::settings::AgentSettings;
use timestack_core::settings_file;

use crate::sync::with_store;

/// Writes the settings file to Downloads (or the temporary folder) and
/// returns its path.
pub fn export(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    let (settings, spaces) = with_store(app, |s| Ok((s.settings()?, s.spaces()?)))?;
    let today = jiff::ZonedDateTime::now().date().to_string();
    let file = settings_file::to_file(&settings, &spaces, &today);
    let text = serde_json::to_string_pretty(&file).map_err(|e| e.to_string())?;
    let dir = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(|h| std::path::PathBuf::from(h).join("Downloads"))
        .filter(|d| d.is_dir())
        .unwrap_or_else(std::env::temp_dir);
    let path = dir.join(format!("TimeStack settings {today}.json"));
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    tracing::info!("settings exported");
    Ok(path)
}

/// What an import brought in.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Imported {
    /// How many settings were set.
    settings: usize,
    /// How many spaces were added or updated.
    spaces: usize,
}

/// Reads a settings file's text and puts its settings and spaces in place,
/// keeping this PC's own settings.
/// Returns the quick add shortcut when the file changed it, for the caller to
/// register on the window's thread.
pub fn import(app: &AppHandle, text: &str) -> Result<(Imported, Option<String>), String> {
    let file = settings_file::from_file(text)?;
    let before = with_store(app, |s| s.settings())?;
    let merged = settings_file::merge(&before, &file.settings);
    let spaces = file.spaces.len();
    with_store(app, |s| {
        s.put_settings(&merged)?;
        for sp in &file.spaces {
            s.put_space(sp)?;
        }
        Ok(())
    })?;
    let (old, new) = (AgentSettings::from_json(&before), AgentSettings::from_json(&merged));
    let key = (old.global_key != new.global_key).then_some(new.global_key);
    let _ = app.emit("data-changed", ());
    tracing::info!(spaces, "settings imported");
    Ok((Imported { settings: file.settings.len(), spaces }, key))
}
