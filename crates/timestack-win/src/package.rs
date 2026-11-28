//! The Microsoft Store copy: TimeStack runs from an MSIX package, which gives
//! it a package identity. The same exe runs without one when installed from
//! GitHub; everything here answers "not packaged" there.
//!
//! A packaged TimeStack starts with Windows through the package's startup task
//! (`TimeStackStartup` in `build/msix/AppxManifest.xml`), since Windows ignores
//! a packaged app's Run key.
//!
//! Feature doc: docs/features/44-microsoft-store.md

use std::sync::OnceLock;

use windows::ApplicationModel::Activation::ActivationKind;
use windows::ApplicationModel::{AppInstance, StartupTask, StartupTaskState};
use windows::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS};
use windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFamilyName;
use windows::core::{HSTRING, PWSTR};

use crate::WinError;

/// The startup task's ID in the package manifest.
const STARTUP_TASK: &str = "TimeStackStartup";

fn err(e: &windows::core::Error) -> WinError {
    WinError(e.message())
}

/// The package family name, such as `apixels.TimeStack_8wekyb3d8bbwe`, or
/// `None` when TimeStack runs without a package. Asked once.
pub fn family() -> Option<&'static str> {
    static FAMILY: OnceLock<Option<String>> = OnceLock::new();
    FAMILY.get_or_init(read_family).as_deref()
}

fn read_family() -> Option<String> {
    let mut len = 0u32;
    // SAFETY: with no buffer, the call only writes the length it needs to `len`.
    let first = unsafe { GetCurrentPackageFamilyName(&raw mut len, None) };
    if first != ERROR_INSUFFICIENT_BUFFER || len == 0 {
        // APPMODEL_ERROR_NO_PACKAGE: not packaged.
        return None;
    }
    let mut buf = vec![0u16; len as usize];
    // SAFETY: `buf` holds `len` wide characters, as the first call asked for,
    // and outlives the call.
    let done = unsafe { GetCurrentPackageFamilyName(&raw mut len, Some(PWSTR(buf.as_mut_ptr()))) };
    if done != ERROR_SUCCESS {
        return None;
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16(&buf[..end]).ok().filter(|f| !f.is_empty())
}

/// Whether Windows started this run through the startup task (at sign-in).
pub fn launched_at_startup() -> bool {
    AppInstance::GetActivatedEventArgs().and_then(|a| a.Kind()).is_ok_and(|k| k == ActivationKind::StartupTask)
}

fn task() -> Result<StartupTask, WinError> {
    StartupTask::GetAsync(&HSTRING::from(STARTUP_TASK)).and_then(|op| op.join()).map_err(|e| err(&e))
}

/// Whether the startup task is on.
///
/// # Errors
/// When the package has no such task.
pub fn startup_enabled() -> Result<bool, WinError> {
    let state = task()?.State().map_err(|e| err(&e))?;
    Ok(matches!(state, StartupTaskState::Enabled | StartupTaskState::EnabledByPolicy))
}

/// Turns the startup task on or off. Windows keeps it off when the person
/// turned it off in Settings › Apps › Startup, or a policy does; that is
/// reported as an error.
///
/// # Errors
/// When the task cannot be changed.
pub fn set_startup(on: bool) -> Result<(), WinError> {
    let task = task()?;
    if !on {
        return task.Disable().map_err(|e| err(&e));
    }
    let state = task.RequestEnableAsync().and_then(|op| op.join()).map_err(|e| err(&e))?;
    match state {
        StartupTaskState::Enabled | StartupTaskState::EnabledByPolicy => Ok(()),
        StartupTaskState::DisabledByUser => {
            Err(WinError("turned off in Windows Settings › Apps › Startup; turn it on there".into()))
        }
        StartupTaskState::DisabledByPolicy => Err(WinError("turned off by a policy on this PC".into())),
        _ => Err(WinError("Windows kept it off".into())),
    }
}
