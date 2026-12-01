//! Opens the database, encrypted with a key kept in the system's secret
//! store (Windows Credential Manager). The tray app converts an older,
//! unencrypted database on its first start; the command line and the MCP
//! server only read, so they open whatever is there.
//!
//! When the secret store cannot be used at all, a new or unencrypted
//! database stays unencrypted rather than locking you out; an encrypted one
//! is never opened without its key. A portable copy is not encrypted either:
//! its data folder is carried to other PCs, and the key would stay behind in
//! this PC's credential store.
//!
//! Feature doc: docs/features/29-storage-backup-and-import.md

use std::path::Path;

use anyhow::{Context, Result, anyhow};
use sha2::Digest;
use timestack_os::Secrets;
use timestack_store::{DbKey, FileState, LogCopier, Store, Upgrade, crypt};
use zeroize::Zeroizing;

/// The key's name in the secret store. Test runs on a scratch folder
/// (`TIMESTACK_DATA_DIR`) get their own, so they never touch the real one.
fn key_name() -> String {
    const NAME: &str = "TimeStack/database-key";
    match std::env::var_os("TIMESTACK_DATA_DIR") {
        Some(dir) => {
            let hash = sha2::Sha256::digest(dir.to_string_lossy().as_bytes());
            let short: String = hash.iter().take(8).map(|b| format!("{b:02x}")).collect();
            format!("{NAME}/{short}")
        }
        None => NAME.to_owned(),
    }
}

fn stored_key(secrets: &dyn Secrets) -> Result<Option<DbKey>> {
    let hex = secrets.get(&key_name()).map_err(|e| anyhow!("{e}"))?.map(Zeroizing::new);
    Ok(hex.and_then(|h| DbKey::from_hex(&h)))
}

/// The stored key, or a new one kept in the secret store first.
fn key_or_new(secrets: &dyn Secrets) -> Result<DbKey> {
    if let Some(k) = stored_key(secrets)? {
        return Ok(k);
    }
    let key = DbKey::generate()?;
    secrets.set(&key_name(), &key.to_hex()).map_err(|e| anyhow!("{e}"))?;
    // Read it back: the key in use is the one the store kept.
    stored_key(secrets)?.context("the secret store did not keep the database key")
}

/// Opens the database at `path`. With `convert`, an unencrypted one is
/// encrypted first. With `encrypt` off (a portable copy), a new or
/// unencrypted database stays so.
///
/// # Errors
/// When an encrypted database has no key on this PC, or the database cannot
/// be opened.
pub fn open(path: &Path, secrets: &dyn Secrets, convert: bool, encrypt: bool) -> Result<Store> {
    open_watched(path, secrets, convert, encrypt, &mut |_| {})
}

/// [`open`], telling `watch` how a long schema upgrade goes.
///
/// # Errors
/// As for [`open`].
pub fn open_watched(
    path: &Path,
    secrets: &dyn Secrets,
    convert: bool,
    encrypt: bool,
    watch: &mut dyn FnMut(Upgrade),
) -> Result<Store> {
    match crypt::file_state(path)? {
        FileState::Encrypted => {
            let key = stored_key(secrets).ok().flatten().context(
                "the database is encrypted and cannot be opened on this PC. On a new PC, restore a backup or import your settings instead of copying the data folder",
            )?;
            Ok(Store::open_watched(path, Some(&key), watch)?)
        }
        FileState::Missing | FileState::Plain if !encrypt => Ok(Store::open_watched(path, None, watch)?),
        FileState::Missing => match key_or_new(secrets) {
            Ok(key) => Ok(Store::open_watched(path, Some(&key), watch)?),
            Err(e) => {
                tracing::warn!("database not encrypted, the credential store cannot be used: {e:#}");
                Ok(Store::open_watched(path, None, watch)?)
            }
        },
        FileState::Plain if convert => {
            let converted =
                key_or_new(secrets).and_then(|k| crypt::encrypt_file(path, &k).map(|()| k).map_err(anyhow::Error::from));
            match converted {
                Ok(key) => {
                    tracing::info!("database encrypted");
                    Ok(Store::open_watched(path, Some(&key), watch)?)
                }
                Err(e) => {
                    tracing::warn!("database stays unencrypted for now: {e:#}");
                    Ok(Store::open_watched(path, None, watch)?)
                }
            }
        }
        FileState::Plain => Ok(Store::open_watched(path, None, watch)?),
    }
}

/// A [`LogCopier`] for the open database at `path`.
///
/// # Errors
/// When the database has no key on this PC, or cannot be opened again.
pub fn log_copier(path: &Path, secrets: &dyn Secrets) -> Result<LogCopier> {
    let key = match crypt::file_state(path)? {
        FileState::Encrypted => Some(stored_key(secrets)?.context("the database key is missing")?),
        FileState::Missing | FileState::Plain => None,
    };
    Ok(LogCopier::open(path, key.as_ref())?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_and_old_databases_end_up_encrypted() {
        let dir = std::env::temp_dir().join(format!("timestack-db-{}", timestack_core::Id::generate().unwrap()));
        std::fs::create_dir_all(&dir).unwrap();
        let secrets = timestack_os::MemorySecrets::default();

        let new = dir.join("new.db");
        drop(open(&new, &secrets, false, true).unwrap());
        assert_eq!(crypt::file_state(&new).unwrap(), FileState::Encrypted, "a new database is encrypted");
        drop(open(&new, &secrets, false, true).unwrap());

        let portable = dir.join("portable.db");
        drop(open(&portable, &secrets, true, false).unwrap());
        assert_eq!(crypt::file_state(&portable).unwrap(), FileState::Plain, "a portable copy stays readable elsewhere");

        let old = dir.join("old.db");
        drop(Store::open(&old).unwrap());
        drop(open(&old, &secrets, false, true).unwrap());
        assert_eq!(crypt::file_state(&old).unwrap(), FileState::Plain, "readers do not convert");
        drop(open(&old, &secrets, true, true).unwrap());
        assert_eq!(crypt::file_state(&old).unwrap(), FileState::Encrypted, "the tray app converts");

        let elsewhere = timestack_os::MemorySecrets::default();
        assert!(open(&old, &elsewhere, true, true).is_err(), "no key, no database");
        std::fs::remove_dir_all(&dir).ok();
    }
}
