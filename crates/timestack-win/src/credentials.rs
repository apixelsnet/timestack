//! Windows Credential Manager as TimeStack's secret store.
//!
//! Feature doc: docs/features/06-caldav-and-ics.md

use timestack_os::{SecretError, Secrets};
use windows::Win32::Foundation::ERROR_NOT_FOUND;
use windows::Win32::Security::Credentials::{
    CRED_FLAGS, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW, CredWriteW,
};
use windows::core::{PCWSTR, PWSTR};

/// Generic credentials of the signed-in user, one per account.
#[derive(Clone, Copy, Debug, Default)]
pub struct CredentialManager;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn not_found(e: &windows::core::Error) -> bool {
    e.code() == ERROR_NOT_FOUND.to_hresult()
}

impl Secrets for CredentialManager {
    fn get(&self, key: &str) -> Result<Option<String>, SecretError> {
        let name = wide(key);
        let mut cred: *mut CREDENTIALW = std::ptr::null_mut();
        // SAFETY: `name` is a NUL-terminated UTF-16 string that outlives the
        // call; `cred` receives a pointer the system allocates.
        let read = unsafe { CredReadW(PCWSTR(name.as_ptr()), CRED_TYPE_GENERIC, None, &raw mut cred) };
        match read {
            Err(e) if not_found(&e) => return Ok(None),
            Err(e) => return Err(SecretError(e.message())),
            Ok(()) => {}
        }
        if cred.is_null() {
            return Err(SecretError("Credential Manager returned no credential".into()));
        }
        // SAFETY: CredReadW succeeded and `cred` is not null, so it points to a valid CREDENTIALW
        // whose blob has CredentialBlobSize writable bytes, ours until
        // CredFree; the blob is copied, then zeroed and freed.
        let text = unsafe {
            let c = &*cred;
            let len = usize::try_from(c.CredentialBlobSize).unwrap_or(0);
            let bytes =
                if c.CredentialBlob.is_null() || len == 0 { &[][..] } else { std::slice::from_raw_parts(c.CredentialBlob, len) };
            let text = String::from_utf8_lossy(bytes).into_owned();
            if !c.CredentialBlob.is_null() {
                std::ptr::write_bytes(c.CredentialBlob, 0, len);
            }
            CredFree(cred.cast());
            text
        };
        Ok(Some(text))
    }

    fn set(&self, key: &str, secret: &str) -> Result<(), SecretError> {
        let mut name = wide(key);
        let mut blob = secret.as_bytes().to_vec();
        let size = u32::try_from(blob.len()).map_err(|_| SecretError("the secret is too long".into()))?;
        let cred = CREDENTIALW {
            Flags: CRED_FLAGS(0),
            Type: CRED_TYPE_GENERIC,
            TargetName: PWSTR(name.as_mut_ptr()),
            CredentialBlobSize: size,
            CredentialBlob: blob.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            ..Default::default()
        };
        // SAFETY: `cred` points at `name` and `blob`, which live until the
        // call returns; the system copies them.
        let written = unsafe { CredWriteW(&raw const cred, 0) }.map_err(|e| SecretError(e.message()));
        zeroize::Zeroize::zeroize(&mut blob);
        written
    }

    fn delete(&self, key: &str) -> Result<(), SecretError> {
        let name = wide(key);
        // SAFETY: `name` is a NUL-terminated UTF-16 string that outlives the call.
        match unsafe { CredDeleteW(PCWSTR(name.as_ptr()), CRED_TYPE_GENERIC, None) } {
            Err(e) if !not_found(&e) => Err(SecretError(e.message())),
            _ => Ok(()),
        }
    }
}
