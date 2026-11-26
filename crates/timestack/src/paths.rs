//! Where TimeStack keeps its files. Releases and pre-releases have their
//! own data folders (`TimeStack`, `TimeStack Preview`); on start, a build
//! takes over the other folder's data when that is the newer copy
//! (`timestack_core::channel`).
//!
//! Feature doc: docs/features/01-foundation.md, docs/features/30-packaging-and-updates.md

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use timestack_core::channel::{self, Channel, DataMark, Folder};
use timestack_core::update::Version;

/// The data folder: `%LOCALAPPDATA%\TimeStack` (`TimeStack Preview` for a
/// pre-release); a `data` folder beside the program for a portable copy; or
/// `TIMESTACK_DATA_DIR` when set (for tests on a scratch folder). Created
/// when missing.
pub fn data_dir() -> Result<PathBuf> {
    let dir = if let Some(dir) = std::env::var_os("TIMESTACK_DATA_DIR") {
        PathBuf::from(dir)
    } else if let Some(dir) = portable_dir() {
        dir
    } else {
        system_dir(Channel::current())?
    };
    std::fs::create_dir_all(&dir).with_context(|| format!("cannot create {}", dir.display()))?;
    Ok(dir)
}

fn portable_dir() -> Option<PathBuf> {
    std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join("data"))).filter(|d| d.is_dir())
}

/// Whether this is a portable copy: its data folder is beside the program,
/// to be carried to other PCs.
pub fn portable() -> bool {
    std::env::var_os("TIMESTACK_DATA_DIR").is_none() && portable_dir().is_some()
}

/// The data folder each system expects for a channel: `%LOCALAPPDATA%\\TimeStack`
/// on Windows, `~/Library/Application Support/TimeStack` on macOS, and
/// `$XDG_DATA_HOME/timestack` (`~/.local/share/timestack`) on Linux; with
/// ` Preview` (`-preview` on Linux) for pre-releases.
fn system_dir(channel: Channel) -> Result<PathBuf> {
    if cfg!(windows) {
        let base = std::env::var_os("LOCALAPPDATA").context("LOCALAPPDATA is not set")?;
        return Ok(PathBuf::from(base).join(channel.folder_name(false)));
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).context("HOME is not set")?;
    if cfg!(target_os = "macos") {
        return Ok(home.join("Library").join("Application Support").join(channel.folder_name(false)));
    }
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(".local").join("share"));
    Ok(data.join(channel.folder_name(true)))
}

/// The database file in the data folder.
pub fn database(dir: &Path) -> PathBuf {
    dir.join("timestack.db")
}

/// Before the app opens anything in `dir`: takes over the other channel's
/// data when it is the newer copy, then notes this build in `dir`. Only for
/// the system folder (not a portable copy or `TIMESTACK_DATA_DIR`). Returns
/// the folder the data came from, when it was taken.
///
/// # Errors
/// When the other folder cannot be copied; `dir` is then as it was.
pub fn carry_over(dir: &Path) -> Result<Option<PathBuf>> {
    if std::env::var_os("TIMESTACK_DATA_DIR").is_some() || portable() {
        return Ok(None);
    }
    let other = system_dir(Channel::current().other())?;
    carry_over_from(dir, &other, Version::current(), jiff::Timestamp::now().as_millisecond())
}

fn folder(dir: &Path) -> Folder {
    if !database(dir).is_file() {
        return Folder::Empty;
    }
    std::fs::read_to_string(dir.join(DataMark::FILE))
        .ok()
        .and_then(|t| DataMark::parse(&t))
        .map_or(Folder::Unmarked, Folder::Marked)
}

/// The data folder's last copy before it took the other channel's data.
fn previous(dir: &Path) -> PathBuf {
    let mut name = dir.file_name().unwrap_or_default().to_os_string();
    name.push(".previous");
    dir.with_file_name(name)
}

fn carry_over_from(dir: &Path, other: &Path, me: Version, now_ms: i64) -> Result<Option<PathBuf>> {
    let took = channel::take_other(folder(dir), folder(other), me);
    if took {
        let prev = previous(dir);
        if prev.exists() {
            std::fs::remove_dir_all(&prev).with_context(|| format!("cannot remove {}", prev.display()))?;
        }
        if dir.exists() {
            std::fs::rename(dir, &prev).with_context(|| format!("cannot move {} aside", dir.display()))?;
        }
        if let Err(e) = copy_data(other, dir) {
            let _ = std::fs::remove_dir_all(dir);
            let _ = std::fs::rename(&prev, dir);
            return Err(e.context(format!("cannot copy {}", other.display())));
        }
    }
    std::fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    let mark = DataMark { version: me, at_ms: now_ms };
    std::fs::write(dir.join(DataMark::FILE), mark.to_text()).with_context(|| format!("cannot write in {}", dir.display()))?;
    Ok(took.then(|| other.to_owned()))
}

/// Copies a data folder, without its logs and its note.
fn copy_data(from: &Path, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        if name == "logs" || name == DataMark::FILE {
            continue;
        }
        copy_tree(&entry.path(), &to.join(name))?;
    }
    Ok(())
}

fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    if from.is_dir() {
        std::fs::create_dir_all(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            copy_tree(&entry.path(), &to.join(entry.file_name()))?;
        }
    } else {
        std::fs::copy(from, to)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> Version {
        s.parse().unwrap()
    }

    fn scratch() -> (PathBuf, PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!("timestack-paths-{}", timestack_core::Id::generate().unwrap()));
        std::fs::create_dir_all(&root).unwrap();
        (root.join("TimeStack"), root.join("TimeStack Preview"), root)
    }

    fn put(dir: &Path, name: &str, text: &str) {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join(name), text).unwrap();
    }

    fn read(dir: &Path, name: &str) -> String {
        std::fs::read_to_string(dir.join(name)).unwrap_or_default()
    }

    #[test]
    fn updates_carry_the_data_from_release_to_preview_to_release() {
        let (stable, preview, root) = scratch();
        put(&stable, "timestack.db", "release data");
        put(&stable.join("logs"), "timestack.log", "release log");

        // A release starts: its own data, now noted.
        assert_eq!(carry_over_from(&stable, &preview, v("0.2.1"), 10).unwrap(), None);
        assert!(read(&stable, DataMark::FILE).starts_with("0.2.1"), "noted");

        // Updated to a preview: it starts from a copy, without the logs.
        assert_eq!(carry_over_from(&preview, &stable, v("0.3.0-beta.1"), 20).unwrap(), Some(stable.clone()));
        assert_eq!(read(&preview, "timestack.db"), "release data");
        assert!(!preview.join("logs").exists(), "logs stay with their folder");
        assert_eq!(read(&stable, "timestack.db"), "release data", "the release's folder is untouched");
        put(&preview, "timestack.db", "preview data");

        // The next preview keeps its own; the release after it continues from it.
        assert_eq!(carry_over_from(&preview, &stable, v("0.3.0-beta.2"), 30).unwrap(), None);
        assert_eq!(carry_over_from(&stable, &preview, v("0.3.0"), 40).unwrap(), Some(preview.clone()));
        assert_eq!(read(&stable, "timestack.db"), "preview data");
        assert_eq!(read(&previous(&stable), "timestack.db"), "release data", "the replaced copy is kept once");
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn an_older_release_keeps_its_own_data() {
        let (stable, preview, root) = scratch();
        put(&stable, "timestack.db", "release data");
        carry_over_from(&stable, &preview, v("0.2.1"), 10).unwrap();
        carry_over_from(&preview, &stable, v("0.3.0-beta.1"), 20).unwrap();
        put(&preview, "timestack.db", "preview data");

        assert_eq!(carry_over_from(&stable, &preview, v("0.2.1"), 30).unwrap(), None, "a newer build wrote the preview's data");
        assert_eq!(read(&stable, "timestack.db"), "release data");
        assert!(!previous(&stable).exists());
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn nothing_to_take_starts_empty() {
        let (stable, preview, root) = scratch();
        assert_eq!(carry_over_from(&preview, &stable, v("0.3.0-beta.1"), 1).unwrap(), None);
        assert!(!database(&preview).exists());
        assert!(preview.join(DataMark::FILE).is_file());
        std::fs::remove_dir_all(&root).ok();
    }
}
