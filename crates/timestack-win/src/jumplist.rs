//! The taskbar jump list: tasks shown when the pinned or running TimeStack
//! icon is right-clicked. Each task runs `timestack.exe --uri <link>`, which
//! the running instance handles.
//!
//! Feature doc: docs/features/28-taskbar-and-widgets.md

use std::mem::ManuallyDrop;

use windows::Win32::Storage::EnhancedStorage::PKEY_Title;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx};
use windows::Win32::System::Variant::VT_LPWSTR;
use windows::Win32::UI::Shell::Common::{IObjectArray, IObjectCollection};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::{
    DestinationList, EnumerableObjectCollection, ICustomDestinationList, IShellLinkW, SetCurrentProcessExplicitAppUserModelID,
    ShellLink,
};
use windows::core::{HSTRING, Interface, PWSTR};

use crate::WinError;
use crate::toast::{AUMID, app_id};

fn err(e: windows::core::Error) -> WinError {
    WinError(e.message())
}

/// One jump list task.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Task<'a> {
    /// The label shown.
    pub title: &'a str,
    /// The `timestack:` link it opens.
    pub uri: &'a str,
}

/// Gives this process TimeStack's app ID, so the taskbar button, the jump
/// list and notifications belong together. A packaged process (the Microsoft
/// Store copy) has its package's ID already and is left as it is.
///
/// # Errors
/// When Windows refuses the ID.
pub fn set_app_id() -> Result<(), WinError> {
    if crate::packaged() {
        return Ok(());
    }
    // SAFETY: the argument is a valid, NUL-terminated wide string for the call.
    unsafe { SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(AUMID)) }.map_err(err)
}

fn link(exe: &str, task: &Task<'_>) -> Result<IShellLinkW, WinError> {
    // SAFETY: COM objects are created and used on this thread, with valid
    // wide strings; the title buffer outlives `SetValue`, which copies it, and
    // the PROPVARIANT is never cleared (it does not own the buffer).
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(err)?;
        link.SetPath(&HSTRING::from(exe)).map_err(err)?;
        link.SetArguments(&HSTRING::from(format!("--uri {}", task.uri))).map_err(err)?;
        link.SetIconLocation(&HSTRING::from(exe), 0).map_err(err)?;
        link.SetDescription(&HSTRING::from(task.title)).map_err(err)?;
        let store: IPropertyStore = link.cast().map_err(err)?;
        let mut title: Vec<u16> = task.title.encode_utf16().chain(Some(0)).collect();
        let mut value = ManuallyDrop::new(PROPVARIANT::default());
        let inner = &mut *value.Anonymous.Anonymous;
        inner.vt = VT_LPWSTR;
        inner.Anonymous.pwszVal = PWSTR(title.as_mut_ptr());
        store.SetValue(&PKEY_Title, &*value).map_err(err)?;
        store.Commit().map_err(err)?;
        Ok(link)
    }
}

/// Replaces the jump list's tasks.
///
/// # Errors
/// When Windows refuses the list.
pub fn set_tasks(exe: &str, tasks: &[Task<'_>]) -> Result<(), WinError> {
    // SAFETY: COM is started for this thread (a repeat start is harmless);
    // every object is created here and used only on this thread.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let list: ICustomDestinationList = CoCreateInstance(&DestinationList, None, CLSCTX_INPROC_SERVER).map_err(err)?;
        list.SetAppID(&HSTRING::from(app_id())).map_err(err)?;
        let mut slots = 0u32;
        let _removed: IObjectArray = list.BeginList(&raw mut slots).map_err(err)?;
        let items: IObjectCollection = CoCreateInstance(&EnumerableObjectCollection, None, CLSCTX_INPROC_SERVER).map_err(err)?;
        for t in tasks {
            items.AddObject(&link(exe, t)?).map_err(err)?;
        }
        let array: IObjectArray = items.cast().map_err(err)?;
        list.AddUserTasks(&array).map_err(err)?;
        list.CommitList().map_err(err)
    }
}
