//! The database file is encrypted on disk with SQLite3 Multiple Ciphers
//! (ChaCha20-Poly1305, every page) under a random 256-bit key. The key is
//! kept in the system's secret store by the exe, never in a file. An older,
//! unencrypted database is converted by writing an encrypted copy, checking
//! it, and only then putting it in place of the old file.
//!
//! Feature doc: docs/features/29-storage-backup-and-import.md

use std::fmt;
use std::io::Read;
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use zeroize::Zeroizing;

use crate::{Result, StoreError};

const KEY_LEN: usize = 32;
const PLAIN_HEADER: &[u8; 16] = b"SQLite format 3\0";

/// The database key: 32 random bytes, wiped from memory when dropped.
pub struct DbKey(Zeroizing<[u8; KEY_LEN]>);

impl fmt::Debug for DbKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DbKey(…)")
    }
}

impl DbKey {
    /// A new random key.
    ///
    /// # Errors
    /// When the system has no random source.
    pub fn generate() -> Result<Self> {
        let mut k = Zeroizing::new([0u8; KEY_LEN]);
        getrandom::fill(k.as_mut())?;
        Ok(Self(k))
    }

    /// Reads a key written by [`DbKey::to_hex`].
    #[must_use]
    pub fn from_hex(hex: &str) -> Option<Self> {
        let hex = hex.trim().as_bytes();
        if hex.len() != KEY_LEN * 2 {
            return None;
        }
        let mut k = Zeroizing::new([0u8; KEY_LEN]);
        for (i, pair) in hex.chunks(2).enumerate() {
            let s = std::str::from_utf8(pair).ok()?;
            k[i] = u8::from_str_radix(s, 16).ok()?;
        }
        Some(Self(k))
    }

    /// The key as 64 hex digits, for the secret store.
    #[must_use]
    pub fn to_hex(&self) -> Zeroizing<String> {
        const DIGITS: &[u8; 16] = b"0123456789abcdef";
        let mut s = Zeroizing::new(String::with_capacity(KEY_LEN * 2));
        for b in self.0.iter() {
            s.push(char::from(DIGITS[usize::from(b >> 4)]));
            s.push(char::from(DIGITS[usize::from(b & 15)]));
        }
        s
    }
}

/// What is on disk at a database path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileState {
    /// No file yet, or an empty one.
    Missing,
    /// An ordinary, unencrypted SQLite file.
    Plain,
    /// Anything else: an encrypted database (or not a database at all).
    Encrypted,
}

/// Looks at the first bytes of the file at `path`.
///
/// # Errors
/// When the file exists but cannot be read.
pub fn file_state(path: &Path) -> Result<FileState> {
    let mut f = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(FileState::Missing),
        Err(e) => return Err(StoreError::Key(format!("cannot read the database: {e}"))),
    };
    let mut head = [0u8; 16];
    let n = f.read(&mut head).map_err(|e| StoreError::Key(format!("cannot read the database: {e}")))?;
    Ok(match n {
        0 => FileState::Missing,
        16 if &head == PLAIN_HEADER => FileState::Plain,
        _ => FileState::Encrypted,
    })
}

/// Applies `key` to a connection just opened, and checks that it opens the
/// file. Must come before anything else is read or written.
pub(crate) fn apply_key(conn: &Connection, key: &DbKey) -> Result<()> {
    conn.pragma_update(None, "cipher", "chacha20")?;
    conn.pragma_update(None, "hexkey", &*key.to_hex())?;
    conn.query_row("SELECT count(*) FROM sqlite_master", [], |_| Ok(()))
        .map_err(|_| StoreError::Key("the database key does not open this database".into()))
}

/// A `file:` URI for `path` with the key, for `VACUUM INTO`.
fn uri_with_key(path: &Path, key: &DbKey) -> Zeroizing<String> {
    let raw = path.to_string_lossy().replace('\\', "/");
    let mut out = Zeroizing::new(String::from("file:"));
    out.push_str(if raw.starts_with('/') { "//" } else { "///" });
    for c in raw.chars() {
        if c.is_ascii_alphanumeric() || "/:-_.~".contains(c) {
            out.push(c);
        } else {
            let mut buf = [0u8; 4];
            for b in c.encode_utf8(&mut buf).bytes() {
                out.push_str(&format!("%{b:02X}"));
            }
        }
    }
    out.push_str("?cipher=chacha20&hexkey=");
    out.push_str(&key.to_hex());
    out
}

fn sidecar(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
}

/// Encrypts the unencrypted database at `path` with `key`, in place. The
/// old file is replaced only after the encrypted copy opens with the key and
/// passes SQLite's check; on any error the old file is left as it was.
///
/// # Errors
/// When the file is not an unencrypted database, the copy fails its check,
/// or the copy cannot be put in place (for example, while another program
/// has the database open).
pub fn encrypt_file(path: &Path, key: &DbKey) -> Result<()> {
    if file_state(path)? != FileState::Plain {
        return Err(StoreError::Key("the database is not an unencrypted one".into()));
    }
    let tmp = sidecar(path, ".encrypting");
    let _ = std::fs::remove_file(&tmp);
    let result = (|| -> Result<()> {
        {
            let conn = Connection::open(path)?;
            conn.busy_timeout(std::time::Duration::from_secs(5))?;
            conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
            let uri = uri_with_key(&tmp, key);
            conn.execute("VACUUM INTO ?1", [&*uri])?;
        }
        {
            let check = Connection::open(&tmp)?;
            apply_key(&check, key)?;
            let ok: String = check.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
            if ok != "ok" {
                return Err(StoreError::Key(format!("the encrypted copy failed its check: {ok}")));
            }
        }
        if file_state(&tmp)? != FileState::Encrypted {
            return Err(StoreError::Key("the copy was not encrypted".into()));
        }
        std::fs::rename(&tmp, path).map_err(|e| StoreError::Key(format!("cannot replace the database: {e}")))?;
        for s in ["-wal", "-shm"] {
            let _ = std::fs::remove_file(sidecar(path, s));
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_round_trip_and_hide_in_debug() {
        let k = DbKey::generate().unwrap();
        let back = DbKey::from_hex(&k.to_hex()).unwrap();
        assert_eq!(*k.0, *back.0, "hex round trip");
        assert_eq!(format!("{k:?}"), "DbKey(…)", "Debug shows nothing of the key");
        assert!(DbKey::from_hex("abc").is_none() && DbKey::from_hex(&"zz".repeat(32)).is_none(), "bad hex refused");
    }

    #[test]
    fn uris_escape_the_path() {
        let k = DbKey::from_hex(&"00".repeat(32)).unwrap();
        let u = uri_with_key(Path::new(r"C:\Users\A B\TimeStack\t.db"), &k);
        assert!(u.starts_with("file:///C:/Users/A%20B/TimeStack/t.db?cipher=chacha20&hexkey="), "{}", &*u);
        let u = uri_with_key(Path::new("/tmp/x?y#z.db"), &k);
        assert!(u.starts_with("file:///tmp/x%3Fy%23z.db?"), "{}", &*u);
    }
}
