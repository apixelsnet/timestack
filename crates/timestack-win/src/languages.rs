//! The languages chosen in Windows Settings › Time & language › Language & region,
//! most preferred first, through WinRT (no `unsafe`).

use windows::System::UserProfile::GlobalizationPreferences;

/// BCP-47 tags such as `de-DE`; empty when Windows does not answer.
pub fn preferred() -> Vec<String> {
    GlobalizationPreferences::Languages().map(|list| list.into_iter().map(|tag| tag.to_string()).collect()).unwrap_or_default()
}
