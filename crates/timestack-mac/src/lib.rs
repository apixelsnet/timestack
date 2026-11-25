//! The macOS side of TimeStack's OS layer: secrets in the Keychain,
//! and desktop notifications. On other systems every call is refused.
//!
//! Feature doc: docs/features/33-macos.md

use timestack_os::{SecretError, Secrets};

/// The service name secrets are kept under.
#[cfg(target_os = "macos")]
const SERVICE: &str = "TimeStack";

/// Secrets in the Keychain.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemSecrets;

#[cfg(target_os = "macos")]
fn entry(key: &str) -> Result<keyring::Entry, SecretError> {
    keyring::Entry::new(SERVICE, key).map_err(|e| SecretError(e.to_string()))
}

#[cfg(target_os = "macos")]
impl Secrets for SystemSecrets {
    fn get(&self, key: &str) -> Result<Option<String>, SecretError> {
        match entry(key)?.get_password() {
            Ok(s) => Ok(Some(s)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(SecretError(e.to_string())),
        }
    }

    fn set(&self, key: &str, secret: &str) -> Result<(), SecretError> {
        entry(key)?.set_password(secret).map_err(|e| SecretError(e.to_string()))
    }

    fn delete(&self, key: &str) -> Result<(), SecretError> {
        match entry(key)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(SecretError(e.to_string())),
        }
    }
}

#[cfg(not(target_os = "macos"))]
impl Secrets for SystemSecrets {
    fn get(&self, _key: &str) -> Result<Option<String>, SecretError> {
        Err(SecretError("the Keychain is only on macOS".to_owned()))
    }

    fn set(&self, _key: &str, _secret: &str) -> Result<(), SecretError> {
        Err(SecretError("the Keychain is only on macOS".to_owned()))
    }

    fn delete(&self, _key: &str) -> Result<(), SecretError> {
        Err(SecretError("the Keychain is only on macOS".to_owned()))
    }
}

/// Shows a desktop notification.
///
/// # Errors
/// When the desktop has no notification service.
pub fn notify(title: &str, body: &str) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        notify_rust::Notification::new()
            .appname("TimeStack")
            .summary(title)
            .body(body)
            .show()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (title, body);
        Err("these notifications are only on macOS".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_or_works_without_panicking() {
        // Without a running secret service or desktop (as in a build
        // container) the calls return errors rather than panic.
        let s = SystemSecrets;
        let _ = s.get("TimeStack/test-missing");
        let _ = notify("TimeStack", "test");
    }
}
