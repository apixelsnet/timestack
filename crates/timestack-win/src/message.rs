//! A plain Windows message box, for when TimeStack cannot start and has no
//! window of its own to say why.

use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MB_SETFOREGROUND, MessageBoxW};
use windows::core::HSTRING;

pub(crate) fn error(title: &str, text: &str) {
    let title = HSTRING::from(title);
    let text = HSTRING::from(text);
    // SAFETY: both strings are HSTRINGs that outlive the call, and no owner
    // window is passed; MessageBoxW blocks until the box is closed.
    unsafe { MessageBoxW(None, &text, &title, MB_OK | MB_ICONERROR | MB_SETFOREGROUND) };
}
