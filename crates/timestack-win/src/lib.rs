//! Windows calls TimeStack makes outside Tauri. Every `unsafe` block of the
//! project lives in this crate. On other systems each call does nothing.
//!
//! Feature doc: docs/features/02-agent-and-cli.md

#[cfg(windows)]
mod console;
#[cfg(windows)]
mod credentials;
#[cfg(windows)]
pub mod jumplist;
#[cfg(windows)]
mod registry;
#[cfg(windows)]
pub mod toast;

#[cfg(windows)]
pub use credentials::CredentialManager;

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
