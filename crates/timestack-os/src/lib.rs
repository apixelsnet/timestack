//! What TimeStack needs from the operating system, as traits. Each system
//! has its own side: `timestack-win` for Windows, `timestack-mac` for
//! macOS and `timestack-linux` for Linux.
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

/// Secrets apart from the real ones in the same store: every key ends in
/// `/` and a name. For test runs, which must not read, replace or remove
/// the real ones.
pub struct ScopedSecrets {
    inner: Box<dyn Secrets>,
    scope: String,
}

impl ScopedSecrets {
    /// The secrets in `inner` whose keys end in `/` and `scope`.
    #[must_use]
    pub fn new(inner: Box<dyn Secrets>, scope: String) -> Self {
        Self { inner, scope }
    }

    fn key(&self, key: &str) -> String {
        format!("{key}/{}", self.scope)
    }
}

impl Secrets for ScopedSecrets {
    fn get(&self, key: &str) -> Result<Option<String>, SecretError> {
        self.inner.get(&self.key(key))
    }

    fn set(&self, key: &str, secret: &str) -> Result<(), SecretError> {
        self.inner.set(&self.key(key), secret)
    }

    fn delete(&self, key: &str) -> Result<(), SecretError> {
        self.inner.delete(&self.key(key))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scoped_secrets_leave_the_real_ones() {
        let real = MemorySecrets::default();
        real.set("TimeStack/backup-password", "real").unwrap();
        let s = ScopedSecrets::new(Box::new(real), "test".to_owned());
        assert_eq!(s.get("TimeStack/backup-password").unwrap(), None, "the real one is not read");
        s.set("TimeStack/backup-password", "mine").unwrap();
        assert_eq!(s.get("TimeStack/backup-password").unwrap().as_deref(), Some("mine"), "its own");
        let name = "TimeStack/backup-password/test";
        assert_eq!(s.inner.get(name).unwrap().as_deref(), Some("mine"), "the name in the store");
        s.delete("TimeStack/backup-password").unwrap();
        assert_eq!(s.get("TimeStack/backup-password").unwrap(), None, "removed");
        let left = s.inner.get("TimeStack/backup-password").unwrap();
        assert_eq!(left.as_deref(), Some("real"), "the real one is neither replaced nor removed");
    }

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
