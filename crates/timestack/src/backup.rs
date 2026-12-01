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

/// The folder: the one chosen, or Documents\TimeStack Backups. A test run
/// keeps its backups in its scratch folder, away from the real ones.
pub fn dir(app: &AppHandle) -> PathBuf {
    match setting(app, "backupDir").as_str().map(str::trim).filter(|d| !d.is_empty()) {
        Some(d) => PathBuf::from(d),
        None => std::env::var_os("USERPROFILE").filter(|_| crate::paths::scratch_dir().is_none()).map_or_else(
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

/// The start of the names of this copy's own backups, the only ones it
/// removes. Releases, pre-releases and the Microsoft Store copy each have
/// their own.
fn own_prefix(store: bool) -> &'static str {
    if store { Channel::STORE_BACKUP_PREFIX } else { Channel::current().backup_prefix() }
}

/// The backups this copy lists: its own, and in the Microsoft Store copy
/// also those of a release from GitHub, for people who switch.
fn listed_prefixes(store: bool) -> Vec<&'static str> {
    let mut all = vec![own_prefix(store)];
    if store {
        all.push(Channel::current().backup_prefix());
    }
    all
}

/// The time in a backup's name, if it starts with one of `prefixes`.
fn made_at<'a>(name: &'a str, prefixes: &[&str]) -> Option<&'a str> {
    prefixes.iter().find_map(|p| name.strip_prefix(p))
}

/// The backups in a folder whose names start with one of `prefixes`, newest
/// first.
fn files(dir: &Path, prefixes: &[&str]) -> Vec<BackupFile> {
    let mut out: Vec<BackupFile> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == EXT))
        .filter(|e| made_at(&e.file_name().to_string_lossy(), prefixes).is_some())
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
    out.sort_by(|a, b| made_at(&b.name, prefixes).cmp(&made_at(&a.name, prefixes)));
    out
}

/// The Backup page's state.
pub fn status(app: &AppHandle) -> Status {
    let d = dir(app);
    Status {
        dir: d.display().to_string(),
        has_password: password(app).is_some(),
        last: with_store(app, |s| s.meta("backup:last")).ok().flatten().and_then(|v| v.parse().ok()),
        files: files(&d, &listed_prefixes(crate::paths::store())),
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
    let path = d.join(format!("{}{stamp}.{EXT}", own_prefix(crate::paths::store())));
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
    for old in files(d, &[own_prefix(crate::paths::store())]).into_iter().skip(keep) {
        let _ = std::fs::remove_file(&old.path);
    }
}

/// Whether there is nothing to back up yet: no account, and nothing the
/// person made. The password may be there already, from before a new
/// install or from another copy on this PC. A backup with nothing in it
/// would then be the newest, and the first one offered to restore.
fn is_blank(app: &AppHandle) -> bool {
    with_store(app, |s| Ok(s.accounts()?.is_empty() && s.backup(0)?.is_blank())).unwrap_or(false)
}

/// Makes a backup when one is due (automatic backups on, a password set, and
/// something to back up).
pub fn run_if_due(app: &AppHandle) {
    if setting(app, "backupAuto").as_bool() == Some(false) || password(app).is_none() {
        return;
    }
    let every = if setting(app, "backupEvery").as_str() == Some("weekly") { 7 * 86_400_000 } else { 86_400_000 };
    let last: i64 = with_store(app, |s| s.meta("backup:last")).ok().flatten().and_then(|v| v.parse().ok()).unwrap_or(0);
    if now_ms() - last >= every
        && !is_blank(app)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn names(dir: &Path, prefixes: &[&str]) -> Vec<String> {
        files(dir, prefixes).into_iter().map(|f| f.name).collect()
    }

    #[test]
    fn the_store_copy_lists_those_of_releases_but_removes_only_its_own() {
        let dir = std::env::temp_dir().join(format!("timestack-backup-names-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let release = "TimeStack backup 2026-12-01 100000.tsbackup";
        let store = "TimeStack Store backup 2026-12-01 110000.tsbackup";
        let newest = "TimeStack backup 2026-12-01 120000.tsbackup";
        let preview = "TimeStack Preview backup 2026-12-01 130000.tsbackup";
        for name in [release, store, newest, preview, "TimeStack backup notes.txt", "Other 2026.tsbackup"] {
            std::fs::write(dir.join(name), "x").unwrap();
        }
        let of_store = names(&dir, &[own_prefix(true)]);
        let of_release = names(&dir, &[Channel::Stable.backup_prefix()]);
        let both = names(&dir, &[Channel::STORE_BACKUP_PREFIX, Channel::Stable.backup_prefix()]);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(of_store, [store], "the Store copy removes only its own");
        assert_eq!(of_release, [newest, release], "a release does not list or remove those of the Store copy");
        assert_eq!(both, [newest, store, release], "listed together by time, not by name, without a pre-release's");
        assert_eq!(listed_prefixes(true), [Channel::STORE_BACKUP_PREFIX, Channel::current().backup_prefix()]);
        assert_eq!(listed_prefixes(false), [Channel::current().backup_prefix()]);
    }
}
