//! Encrypted backups to a folder (a network share reaches a home server):
//! made on demand or every day or week, the oldest removed past the number
//! kept, and restored with the password. The password is kept in Windows
//! Credential Manager so automatic backups can run.
//!
//! Feature doc: docs/features/29-storage-backup-and-import.md

use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, Manager};
use timestack_core::channel::Channel;
use timestack_store::backup::{self, Backup, Restored};

use crate::app::AppState;
use crate::sync::with_store;

const SECRET: &str = "TimeStack/backup-password";
const EXT: &str = "tsbackup";

/// One backup file.
#[derive(Clone, Debug, Serialize)]
pub struct BackupFile {
    /// Its full path.
    pub path: String,
    /// Its file name.
    pub name: String,
    /// Its size in bytes.
    pub bytes: u64,
    /// When it was written (Unix ms).
    pub at: i64,
}

/// What the Backup page shows.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// The folder backups go to.
    pub dir: String,
    /// Whether a password is set.
    pub has_password: bool,
    /// The last backup (Unix ms), if any.
    pub last: Option<i64>,
    /// Backups in the folder, newest first.
    pub files: Vec<BackupFile>,
}

fn setting(app: &AppHandle, key: &str) -> serde_json::Value {
    with_store(app, |s| s.settings()).ok().and_then(|v| v.get(key).cloned()).unwrap_or_default()
}

/// The folder: the one chosen, or Documents\TimeStack Backups.
pub fn dir(app: &AppHandle) -> PathBuf {
    match setting(app, "backupDir").as_str().map(str::trim).filter(|d| !d.is_empty()) {
        Some(d) => PathBuf::from(d),
        None => std::env::var_os("USERPROFILE").map_or_else(
            || app.state::<AppState>().data_dir.join("backups"),
            |h| PathBuf::from(h).join("Documents").join("TimeStack Backups"),
        ),
    }
}

fn password(app: &AppHandle) -> Option<String> {
    app.state::<AppState>().secrets.get(SECRET).ok().flatten().filter(|p| !p.is_empty())
}

/// Sets or clears the backup password.
pub fn set_password(app: &AppHandle, password: &str) -> Result<(), String> {
    let secrets = &app.state::<AppState>().secrets;
    if password.is_empty() { secrets.delete(SECRET) } else { secrets.set(SECRET, password) }.map_err(|e| e.to_string())
}

fn now_ms() -> i64 {
    jiff::Timestamp::now().as_millisecond()
}

/// This build's backups in a folder, newest first. Releases and
/// pre-releases name theirs differently, so one never lists or removes the
/// other's.
pub fn files(dir: &Path) -> Vec<BackupFile> {
    let prefix = Channel::current().backup_prefix();
    let mut out: Vec<BackupFile> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == EXT))
        .filter(|e| e.file_name().to_string_lossy().starts_with(prefix))
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            let at = meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis();
            Some(BackupFile {
                path: e.path().display().to_string(),
                name: e.file_name().to_string_lossy().into_owned(),
                bytes: meta.len(),
                at: i64::try_from(at).unwrap_or(i64::MAX),
            })
        })
        .collect();
    out.sort_by(|a, b| b.name.cmp(&a.name));
    out
}

/// The Backup page's state.
pub fn status(app: &AppHandle) -> Status {
    let d = dir(app);
    Status {
        dir: d.display().to_string(),
        has_password: password(app).is_some(),
        last: with_store(app, |s| s.meta("backup:last")).ok().flatten().and_then(|v| v.parse().ok()),
        files: files(&d),
    }
}

/// Makes a backup now; returns its path.
pub fn run(app: &AppHandle) -> Result<PathBuf, String> {
    let pw = password(app).ok_or_else(|| "Set a backup password first.".to_owned())?;
    let made = now_ms();
    let b = with_store(app, |s| s.backup(made))?;
    let plain = serde_json::to_vec(&b).map_err(|e| e.to_string())?;
    let sealed = backup::seal(&plain, &pw).map_err(|e| e.to_string())?;
    let d = dir(app);
    std::fs::create_dir_all(&d).map_err(|e| format!("The backup folder cannot be made: {e}"))?;
    let stamp = jiff::ZonedDateTime::now().strftime("%Y-%m-%d %H%M%S").to_string();
    let path = d.join(format!("{}{stamp}.{EXT}", Channel::current().backup_prefix()));
    std::fs::write(&path, sealed).map_err(|e| format!("The backup cannot be written: {e}"))?;
    with_store(app, |s| s.set_meta("backup:last", Some(&made.to_string())))?;
    prune(app, &d);
    Ok(path)
}

fn prune(app: &AppHandle, d: &Path) {
    let keep = match setting(app, "backupKeep").as_str() {
        Some("7") => 7,
        Some("all") => usize::MAX,
        _ => 30,
    };
    for old in files(d).into_iter().skip(keep) {
        let _ = std::fs::remove_file(&old.path);
    }
}

/// Makes a backup when one is due (automatic backups on, a password set).
pub fn run_if_due(app: &AppHandle) {
    if setting(app, "backupAuto").as_bool() == Some(false) || password(app).is_none() {
        return;
    }
    let every = if setting(app, "backupEvery").as_str() == Some("weekly") { 7 * 86_400_000 } else { 86_400_000 };
    let last: i64 = with_store(app, |s| s.meta("backup:last")).ok().flatten().and_then(|v| v.parse().ok()).unwrap_or(0);
    if now_ms() - last >= every
        && let Err(e) = run(app)
    {
        tracing::warn!("backup: {e}");
    }
}

/// Restores a backup file with its password.
pub fn restore(app: &AppHandle, path: &Path, pw: &str) -> Result<Restored, String> {
    let sealed = std::fs::read(path).map_err(|e| format!("The backup cannot be read: {e}"))?;
    let plain = backup::open(&sealed, pw).map_err(|e| e.to_string())?;
    let b: Backup = serde_json::from_slice(&plain).map_err(|_| "This backup cannot be read.".to_owned())?;
    let r = with_store(app, |s| s.restore(&b))?;
    // The password that opened it becomes the one for new backups, if none is set.
    if password(app).is_none() {
        let _ = set_password(app, pw);
    }
    Ok(r)
}
