//! The Windows Widgets card of the Microsoft Store copy: a widget provider
//! (a COM class, `CLSID` below) that the Widgets board activates through the
//! package manifest (`build/msix/AppxManifest.xml`). The card's template and
//! data come from a [`Source`] the program gives; [`refresh`] sends them again
//! to every card pinned on the board. A copy from GitHub has no package
//! identity, so it registers nothing.
//!
//! Feature doc: docs/features/28-taskbar-and-widgets.md

mod bindings;

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};

use bindings::{IWidgetProvider, IWidgetProvider_Impl, WidgetActionInvokedArgs, WidgetContext, WidgetContextChangedArgs};
use bindings::{WidgetManager, WidgetSize, WidgetUpdateRequestOptions};
use windows::Win32::Foundation::CLASS_E_NOAGGREGATION;
use windows::Win32::System::Com::{
    CLSCTX_LOCAL_SERVER, COINIT_MULTITHREADED, CoInitializeEx, CoRegisterClassObject, IClassFactory, IClassFactory_Impl,
    REGCLS_MULTIPLEUSE,
};
use windows::core::{BOOL, GUID, HSTRING, IUnknown, Interface, Ref, implement};

use crate::WinError;

/// The widget provider's class ID, as in the package manifest.
pub const CLSID: GUID = GUID::from_u128(0xd4229b38_701f_48d8_9656_815904f99b7e);

/// How big a card is on the board.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    /// Small.
    Small,
    /// Medium.
    Medium,
    /// Large.
    Large,
}

/// What the cards show and what their buttons do.
pub trait Source: Send + Sync + 'static {
    /// The Adaptive Card template.
    fn template(&self) -> String;
    /// The card's data (JSON) for a card of this size.
    fn data(&self, size: Size) -> String;
    /// A button with this verb was pressed on a card.
    fn action(&self, verb: &str);
}

static SOURCE: OnceLock<Arc<dyn Source>> = OnceLock::new();
static REFRESH: OnceLock<Mutex<Sender<()>>> = OnceLock::new();

fn err(e: &windows::core::Error) -> WinError {
    WinError(e.message())
}

/// Serves the cards from now on, when TimeStack runs from its package: the
/// provider class is registered on a thread of its own, which also sends the
/// cards again on [`refresh`]. Without a package it does nothing.
///
/// # Errors
/// When the class cannot be registered.
pub fn serve(source: Arc<dyn Source>) -> Result<(), WinError> {
    if !crate::packaged() || SOURCE.set(source).is_err() {
        return Ok(());
    }
    let (send, receive) = channel();
    let _ = REFRESH.set(Mutex::new(send));
    let (ready, started) = channel();
    std::thread::Builder::new()
        .name("widgets".into())
        .spawn(move || run(&ready, &receive))
        .map_err(|e| WinError(e.to_string()))?;
    started.recv().map_err(|e| WinError(e.to_string()))?
}

fn run(ready: &Sender<Result<(), WinError>>, refresh: &Receiver<()>) {
    // SAFETY: called once on this thread, which stays in the multithreaded
    // apartment for as long as the program runs.
    let joined = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    if let Err(e) = joined.ok() {
        let _ = ready.send(Err(err(&e)));
        return;
    }
    let factory: IClassFactory = Factory.into();
    // SAFETY: the class object is a live COM object; the registration lasts
    // as long as the program, so the cookie is not kept.
    let registered = unsafe { CoRegisterClassObject(&CLSID, &factory, CLSCTX_LOCAL_SERVER, REGCLS_MULTIPLEUSE) };
    let _ = ready.send(registered.map(|_| ()).map_err(|e| err(&e)));
    // A card the board no longer has, or a board that is not running, is
    // left for the next time.
    while refresh.recv().is_ok() {
        let _ = update_all();
    }
}

/// Sends the cards' template and data again to every card on the board.
pub fn refresh() {
    if let Some(send) = REFRESH.get()
        && let Ok(send) = send.lock()
    {
        let _ = send.send(());
    }
}

fn size(s: WidgetSize) -> Size {
    match s {
        WidgetSize::Small => Size::Small,
        WidgetSize::Large => Size::Large,
        _ => Size::Medium,
    }
}

fn update(id: &HSTRING, s: Size) -> windows::core::Result<()> {
    let Some(source) = SOURCE.get() else { return Ok(()) };
    let options = WidgetUpdateRequestOptions::CreateInstance(id)?;
    options.SetTemplate(&HSTRING::from(source.template()))?;
    options.SetData(&HSTRING::from(source.data(s)))?;
    WidgetManager::GetDefault()?.UpdateWidget(&options)
}

fn update_context(context: &WidgetContext) -> windows::core::Result<()> {
    update(&context.Id()?, size(context.Size()?))
}

fn update_all() -> windows::core::Result<()> {
    for info in WidgetManager::GetDefault()?.GetWidgetInfos()?.iter().flatten() {
        update_context(&info.WidgetContext()?)?;
    }
    Ok(())
}

#[implement(IClassFactory)]
struct Factory;

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(
        &self,
        outer: Ref<'_, IUnknown>,
        iid: *const GUID,
        object: *mut *mut core::ffi::c_void,
    ) -> windows::core::Result<()> {
        if outer.is_some() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        let provider: IWidgetProvider = Provider.into();
        // SAFETY: COM passes a valid interface ID and a place for the result.
        unsafe { provider.query(iid, object).ok() }
    }

    fn LockServer(&self, _lock: BOOL) -> windows::core::Result<()> {
        Ok(())
    }
}

/// The provider: it keeps nothing; the board says which cards there are.
#[implement(IWidgetProvider)]
struct Provider;

impl IWidgetProvider_Impl for Provider_Impl {
    fn CreateWidget(&self, context: Ref<'_, WidgetContext>) -> windows::core::Result<()> {
        update_context(context.ok()?)
    }

    fn DeleteWidget(&self, _id: &HSTRING, _state: &HSTRING) -> windows::core::Result<()> {
        Ok(())
    }

    fn OnActionInvoked(&self, args: Ref<'_, WidgetActionInvokedArgs>) -> windows::core::Result<()> {
        let args = args.ok()?;
        if let Some(source) = SOURCE.get() {
            source.action(&args.Verb()?.to_string());
        }
        update_context(&args.WidgetContext()?)
    }

    fn OnWidgetContextChanged(&self, args: Ref<'_, WidgetContextChangedArgs>) -> windows::core::Result<()> {
        update_context(&args.ok()?.WidgetContext()?)
    }

    fn Activate(&self, context: Ref<'_, WidgetContext>) -> windows::core::Result<()> {
        update_context(context.ok()?)
    }

    fn Deactivate(&self, _id: &HSTRING) -> windows::core::Result<()> {
        Ok(())
    }
}
