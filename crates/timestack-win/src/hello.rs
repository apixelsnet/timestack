//! Windows Hello for the app lock: confirms the person at the PC with their
//! PIN, fingerprint or face. TimeStack never sees or keeps any of it; Windows
//! answers only "confirmed" or not.
//!
//! Feature doc: docs/features/36-app-lock.md

use windows::Security::Credentials::UI::{UserConsentVerificationResult, UserConsentVerifier, UserConsentVerifierAvailability};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::IUserConsentVerifierInterop;
use windows::core::{HSTRING, factory};
use windows_future::IAsyncOperation;

use crate::WinError;

fn err(e: &windows::core::Error) -> WinError {
    WinError(e.message())
}

pub fn available() -> bool {
    UserConsentVerifier::CheckAvailabilityAsync()
        .and_then(|op| op.join())
        .is_ok_and(|a| a == UserConsentVerifierAvailability::Available)
}

pub fn verify(hwnd: isize, message: &str) -> Result<bool, WinError> {
    let interop = factory::<UserConsentVerifier, IUserConsentVerifierInterop>().map_err(|e| err(&e))?;
    let message = HSTRING::from(message);
    // SAFETY: `hwnd` is the handle of TimeStack's own window, alive while the
    // prompt is up; `message` is an HSTRING that outlives the call.
    let op: IAsyncOperation<UserConsentVerificationResult> =
        unsafe { interop.RequestVerificationForWindowAsync(HWND(hwnd as *mut core::ffi::c_void), &message) }
            .map_err(|e| err(&e))?;
    Ok(op.join().map_err(|e| err(&e))? == UserConsentVerificationResult::Verified)
}
