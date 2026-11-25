//! What TimeStack needs from the operating system, as traits. Each system
//! has its own side: `timestack-win` for Windows; macOS and Linux later
//! (docs/features/33-macos.md, docs/features/34-linux.md).
//!
//! Feature doc: docs/features/06-caldav-and-ics.md

use std::collections::HashMap;
use std::sync::Mutex;

/// The secret store could not be used.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("secret store: {0}")]
pub struct SecretError(pub String);

/// Passwords and tokens, kept by the operating system (Windows Credential
/// Manager, macOS Keychain, Secret Service), never in TimeStack's files.
pub trait Secrets: Send + Sync {
    /// The secret under `key`, if there is one.
    ///
    /// # Errors
    /// When the store cannot be read.
    fn get(&self, key: &str) -> Result<Option<String>, SecretError>;

    /// Keeps `secret` under `key`, replacing an older one.
    ///
    /// # Errors
    /// When the store cannot be written.
    fn set(&self, key: &str, secret: &str) -> Result<(), SecretError>;

    /// Removes the secret under `key`; no error when there is none.
    ///
    /// # Errors
    /// When the store cannot be written.
    fn delete(&self, key: &str) -> Result<(), SecretError>;
}

/// Secrets in memory, for tests and systems without a store.
#[derive(Default)]
pub struct MemorySecrets(Mutex<HashMap<String, String>>);

impl Secrets for MemorySecrets {
    fn get(&self, key: &str) -> Result<Option<String>, SecretError> {
        let map = self.0.lock().map_err(|_| SecretError("poisoned".into()))?;
        Ok(map.get(key).cloned())
    }

    fn set(&self, key: &str, secret: &str) -> Result<(), SecretError> {
        let mut map = self.0.lock().map_err(|_| SecretError("poisoned".into()))?;
        map.insert(key.to_owned(), secret.to_owned());
        Ok(())
    }

    fn delete(&self, key: &str) -> Result<(), SecretError> {
        let mut map = self.0.lock().map_err(|_| SecretError("poisoned".into()))?;
        map.remove(key);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_round_trip() {
        let s = MemorySecrets::default();
        assert_eq!(s.get("a").unwrap(), None, "empty");
        s.set("a", "pw").unwrap();
        assert_eq!(s.get("a").unwrap().as_deref(), Some("pw"), "kept");
        s.delete("a").unwrap();
        s.delete("a").unwrap();
        assert_eq!(s.get("a").unwrap(), None, "removed");
    }
}
