//! Values under HKEY_CURRENT_USER.

use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey, RegCreateKeyExW, RegDeleteTreeW,
    RegSetValueExW,
};
use windows::core::PCWSTR;

use crate::WinError;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Sets a string value (`name` `None` is the key's default value), creating the key.
pub(crate) fn set_string(subkey: &str, name: Option<&str>, value: &str) -> Result<(), WinError> {
    let key_name = wide(subkey);
    let mut key = HKEY::default();
    // SAFETY: `key_name` is NUL-terminated and outlives the call; `key`
    // receives a handle that is closed below.
    let made = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(key_name.as_ptr()),
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &raw mut key,
            None,
        )
    };
    if made != ERROR_SUCCESS {
        return Err(WinError(format!("cannot create HKCU\\{subkey} ({})", made.0)));
    }
    let value_name = name.map(wide);
    let data: Vec<u8> = wide(value).iter().flat_map(|u| u.to_le_bytes()).collect();
    let name_ptr = value_name.as_ref().map_or_else(PCWSTR::null, |n| PCWSTR(n.as_ptr()));
    // SAFETY: `key` is open for writing; the name and data buffers outlive the call.
    let set = unsafe { RegSetValueExW(key, name_ptr, None, REG_SZ, Some(&data)) };
    // SAFETY: `key` was opened above and is closed once.
    let _ = unsafe { RegCloseKey(key) };
    if set != ERROR_SUCCESS {
        return Err(WinError(format!("cannot write HKCU\\{subkey} ({})", set.0)));
    }
    Ok(())
}

/// Removes a key and everything under it; no error when it is missing.
pub(crate) fn delete_tree(subkey: &str) {
    let key_name = wide(subkey);
    // SAFETY: `key_name` is NUL-terminated and outlives the call.
    let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(key_name.as_ptr())) };
}
