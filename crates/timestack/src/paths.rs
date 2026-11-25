//! Where TimeStack keeps its files.
//!
//! Feature doc: docs/features/01-foundation.md

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

/// The data folder: `%LOCALAPPDATA%\TimeStack`; a `data` folder beside the
/// program for a portable copy; or `TIMESTACK_DATA_DIR` when set (for tests
/// on a scratch folder). Created when missing.
pub fn data_dir() -> Result<PathBuf> {
    let dir = if let Some(dir) = std::env::var_os("TIMESTACK_DATA_DIR") {
        PathBuf::from(dir)
    } else if let Some(dir) = portable_dir() {
        dir
    } else {
        system_dir()?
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

/// The data folder each system expects: `%LOCALAPPDATA%\\TimeStack` on
/// Windows, `~/Library/Application Support/TimeStack` on macOS, and
/// `$XDG_DATA_HOME/timestack` (`~/.local/share/timestack`) on Linux.
fn system_dir() -> Result<PathBuf> {
    if cfg!(windows) {
        let base = std::env::var_os("LOCALAPPDATA").context("LOCALAPPDATA is not set")?;
        return Ok(PathBuf::from(base).join("TimeStack"));
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).context("HOME is not set")?;
    if cfg!(target_os = "macos") {
        return Ok(home.join("Library").join("Application Support").join("TimeStack"));
    }
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(".local").join("share"));
    Ok(data.join("timestack"))
}

/// The database file in the data folder.
pub fn database(dir: &Path) -> PathBuf {
    dir.join("timestack.db")
}
