//! Windows calls TimeStack makes outside Tauri. Every `unsafe` block of the
//! project lives in this crate. On other systems each call does nothing.
//!
//! Feature doc: docs/features/02-agent-and-cli.md

#[cfg(windows)]
mod console;
#[cfg(windows)]
mod credentials;
#[cfg(windows)]
mod hello;
#[cfg(windows)]
pub mod jumplist;
#[cfg(windows)]
mod message;
#[cfg(windows)]
mod registry;
#[cfg(windows)]
pub mod toast;

#[cfg(windows)]
pub use credentials::CredentialManager;

/// Whether Windows Hello (a PIN, fingerprint or face) is set up and can
/// confirm the person at the PC. Always false on other systems.
#[must_use]
pub fn hello_available() -> bool {
    #[cfg(windows)]
    {
        hello::available()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Asks Windows Hello to confirm the person at the PC, over the window
/// `hwnd`, with `message` shown in the prompt. Blocks until they answer;
/// returns whether they were confirmed.
///
/// # Errors
/// When Windows Hello cannot be asked (not set up, or on another system).
pub fn hello_verify(hwnd: isize, message: &str) -> Result<bool, WinError> {
    #[cfg(windows)]
    {
        hello::verify(hwnd, message)
    }
    #[cfg(not(windows))]
    {
        let _ = (hwnd, message);
        Err(WinError("Windows Hello is only on Windows".into()))
    }
}

/// Shows `text` in a message box with an error icon and waits until it is
/// closed. Does nothing on other systems.
pub fn show_error(title: &str, text: &str) {
    #[cfg(windows)]
    message::error(title, text);
    #[cfg(not(windows))]
    let _ = (title, text);
}

/// A Windows call failed.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("{0}")]
pub struct WinError(pub String);

/// Connects standard output to the console of the terminal that started
/// TimeStack, so `timestack add` and `timestack agenda` can print. The exe
/// is a windowed program and has no console of its own. Returns whether a
/// console was attached.
#[must_use]
pub fn attach_parent_console() -> bool {
    #[cfg(windows)]
    {
        console::attach_parent()
    }
    #[cfg(not(windows))]
    {
        false
    }
}
