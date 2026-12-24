//! Windows calls TimeStack makes outside Tauri. Every `unsafe` block of the
//! project lives in this crate. On other systems each call does nothing.
//!
//! Feature doc: docs/features/02-agent-and-cli.md

#[cfg(windows)]
mod accent;
#[cfg(windows)]
mod console;
#[cfg(windows)]
mod credentials;
#[cfg(windows)]
mod hello;
#[cfg(windows)]
pub mod jumplist;
#[cfg(windows)]
mod languages;
#[cfg(windows)]
mod message;
#[cfg(windows)]
mod package;
#[cfg(windows)]
mod registry;
#[cfg(windows)]
pub mod toast;
#[cfg(windows)]
pub mod widgets;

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

/// The languages chosen in Windows, most preferred first (BCP-47 tags such
/// as `de-DE`). Empty on other systems.
#[must_use]
pub fn preferred_languages() -> Vec<String> {
    #[cfg(windows)]
    {
        languages::preferred()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

/// The accent color chosen in Windows, as `#RRGGBB`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Accent {
    /// Its shade for a light theme.
    pub light: String,
    /// Its shade for a dark theme.
    pub dark: String,
}

/// The accent color chosen in Windows. `None` on other systems.
#[must_use]
pub fn accent() -> Option<Accent> {
    #[cfg(windows)]
    {
        accent::current()
    }
    #[cfg(not(windows))]
    {
        None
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

/// The package family name when TimeStack runs from its Microsoft Store
/// (MSIX) package; `None` for a copy from GitHub, and on other systems.
#[must_use]
pub fn package_family() -> Option<&'static str> {
    #[cfg(windows)]
    {
        package::family()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Whether TimeStack runs from its Microsoft Store (MSIX) package.
#[must_use]
pub fn packaged() -> bool {
    package_family().is_some()
}

/// Windows' build number, such as 19045 for Windows 10 22H2 or 26100 for
/// Windows 11 24H2 (Windows 11 starts at 22000). None off Windows, or when
/// Windows does not say.
#[must_use]
pub fn windows_build() -> Option<u32> {
    #[cfg(windows)]
    {
        // DeviceFamilyVersion is the four parts of the version in one number,
        // 16 bits each: major, minor, build, revision.
        let info = windows::System::Profile::AnalyticsInfo::VersionInfo().ok()?;
        let version: u64 = info.DeviceFamilyVersion().ok()?.to_string().parse().ok()?;
        u32::try_from((version >> 16) & 0xFFFF).ok()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Whether Windows started this packaged run through its startup task (at
/// sign-in). Always false for a copy from GitHub.
#[must_use]
pub fn launched_at_startup() -> bool {
    #[cfg(windows)]
    {
        packaged() && package::launched_at_startup()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Whether the packaged copy's startup task (start with Windows) is on.
///
/// # Errors
/// When TimeStack is not packaged, or the task cannot be read.
pub fn startup_task_enabled() -> Result<bool, WinError> {
    #[cfg(windows)]
    if packaged() {
        return package::startup_enabled();
    }
    Err(WinError("only the Microsoft Store copy has a startup task".into()))
}

/// Turns the packaged copy's startup task (start with Windows) on or off.
///
/// # Errors
/// When TimeStack is not packaged, or Windows keeps the task as it is.
pub fn set_startup_task(on: bool) -> Result<(), WinError> {
    #[cfg(windows)]
    if packaged() {
        return package::set_startup(on);
    }
    let _ = on;
    Err(WinError("only the Microsoft Store copy has a startup task".into()))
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
