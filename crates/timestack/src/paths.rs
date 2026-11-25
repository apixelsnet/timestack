//! Where TimeStack keeps its files.
//!
//! Feature doc: docs/features/01-foundation.md

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

/// The data folder: `%LOCALAPPDATA%\TimeStack`; a `data` folder beside the
/// program for a portable copy; or `TIMESTACK_DATA_DIR` when set (for tests
/// on a scratch folder). Created when missing.
pub fn data_dir() -> Result<PathBuf> {
    let portable = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join("data"))).filter(|d| d.is_dir());
    let dir = if let Some(dir) = std::env::var_os("TIMESTACK_DATA_DIR") {
        PathBuf::from(dir)
    } else if let Some(dir) = portable {
        dir
    } else {
        let base = std::env::var_os("LOCALAPPDATA").context("LOCALAPPDATA is not set")?;
        PathBuf::from(base).join("TimeStack")
    };
    std::fs::create_dir_all(&dir).with_context(|| format!("cannot create {}", dir.display()))?;
    Ok(dir)
}

/// The database file in the data folder.
pub fn database(dir: &Path) -> PathBuf {
    dir.join("timestack.db")
}
