//! The Linux side of TimeStack's OS layer: secrets in the Secret Service (GNOME Keyring, KWallet),
//! and desktop notifications. On other systems every call is refused.
//!
//! Feature doc: docs/features/34-linux.md

use timestack_os::{SecretError, Secrets};

/// The service name secrets are kept under.
#[cfg(target_os = "linux")]
const SERVICE: &str = "TimeStack";

/// Secrets in the Secret Service (GNOME Keyring, KWallet).
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemSecrets;

#[cfg(target_os = "linux")]
fn entry(key: &str) -> Result<keyring::Entry, SecretError> {
    keyring::Entry::new(SERVICE, key).map_err(|e| SecretError(e.to_string()))
}

/// The Secret Service client blocks on its own runtime, which cannot run
/// inside TimeStack's async runtime: each call runs on a short-lived thread.
#[cfg(target_os = "linux")]
fn off_runtime<T: Send>(f: impl FnOnce() -> T + Send) -> Result<T, SecretError> {
    std::thread::scope(|s| s.spawn(f).join()).map_err(|_| SecretError("the Secret Service call failed".to_owned()))
}

#[cfg(target_os = "linux")]
impl Secrets for SystemSecrets {
    fn get(&self, key: &str) -> Result<Option<String>, SecretError> {
        match off_runtime(|| entry(key).map(|e| e.get_password()))?? {
            Ok(s) => Ok(Some(s)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(SecretError(e.to_string())),
        }
    }

    fn set(&self, key: &str, secret: &str) -> Result<(), SecretError> {
        off_runtime(|| entry(key).map(|e| e.set_password(secret)))??.map_err(|e| SecretError(e.to_string()))
    }

    fn delete(&self, key: &str) -> Result<(), SecretError> {
        match off_runtime(|| entry(key).map(|e| e.delete_credential()))?? {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(SecretError(e.to_string())),
        }
    }
}

#[cfg(not(target_os = "linux"))]
impl Secrets for SystemSecrets {
    fn get(&self, _key: &str) -> Result<Option<String>, SecretError> {
        Err(SecretError("the Secret Service (GNOME Keyring, KWallet) is only on Linux".to_owned()))
    }

    fn set(&self, _key: &str, _secret: &str) -> Result<(), SecretError> {
        Err(SecretError("the Secret Service (GNOME Keyring, KWallet) is only on Linux".to_owned()))
    }

    fn delete(&self, _key: &str) -> Result<(), SecretError> {
        Err(SecretError("the Secret Service (GNOME Keyring, KWallet) is only on Linux".to_owned()))
    }
}

/// Shows a desktop notification.
///
/// # Errors
/// When the desktop has no notification service.
pub fn notify(title: &str, body: &str) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        let (title, body) = (title.to_owned(), body.to_owned());
        std::thread::spawn(move || {
            notify_rust::Notification::new()
                .appname("TimeStack")
                .summary(&title)
                .body(&body)
                .show()
                .map(|_| ())
                .map_err(|e| e.to_string())
        })
        .join()
        .map_err(|_| "the notification service failed".to_owned())?
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (title, body);
        Err("these notifications are only on Linux".to_owned())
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
