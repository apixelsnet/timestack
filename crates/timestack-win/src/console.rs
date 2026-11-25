//! The parent terminal's console.

use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};

pub(crate) fn attach_parent() -> bool {
    // SAFETY: AttachConsole takes a process ID by value and no pointers; it
    // fails harmlessly when the parent has no console or one is attached.
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) }.is_ok()
}
