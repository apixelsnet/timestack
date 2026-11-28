//! Windows notifications (toasts). For a copy from GitHub, which is not
//! packaged, the app's ID and name are registered under HKCU; the Microsoft
//! Store copy has them from its package manifest. Buttons open `timestack://`
//! links, which Windows passes back to `timestack.exe --uri <link>`.
//!
//! Feature doc: docs/features/26-reminders.md

use windows::Data::Xml::Dom::XmlDocument;
use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
use windows::core::HSTRING;

use crate::{WinError, registry};

/// TimeStack's application user model ID, for a copy from GitHub.
pub const AUMID: &str = "net.apixels.timestack";

/// The application's ID in the package manifest (`Application Id`).
const PACKAGE_APP: &str = "TimeStack";

/// The app ID notifications, the taskbar and the jump list use: the
/// package's (`<family>!TimeStack`) for the Microsoft Store copy, else [`AUMID`].
#[must_use]
pub fn app_id() -> String {
    crate::package_family().map_or_else(|| AUMID.to_owned(), |f| format!("{f}!{PACKAGE_APP}"))
}

/// Registers the app's notification name and icon, and the `timestack:`
/// link scheme that runs `exe`. Run at every start of a copy from GitHub: it
/// follows the exe if it moved. The Microsoft Store copy declares both in its
/// package manifest instead, so this does nothing there.
///
/// # Errors
/// When the registry cannot be written.
pub fn register(exe: &str, icon: &str) -> Result<(), WinError> {
    if crate::packaged() {
        return Ok(());
    }
    let app = format!("Software\\Classes\\AppUserModelId\\{AUMID}");
    registry::set_string(&app, Some("DisplayName"), "TimeStack")?;
    registry::set_string(&app, Some("IconUri"), icon)?;
    registry::set_string("Software\\Classes\\timestack", None, "URL:TimeStack")?;
    registry::set_string("Software\\Classes\\timestack", Some("URL Protocol"), "")?;
    registry::set_string("Software\\Classes\\timestack\\shell\\open\\command", None, &format!("\"{exe}\" --uri \"%1\""))
}

/// Removes what [`register`] added (for uninstall).
pub fn unregister() {
    registry::delete_tree(&format!("Software\\Classes\\AppUserModelId\\{AUMID}"));
    registry::delete_tree("Software\\Classes\\timestack");
}

/// Text made safe for toast XML.
#[must_use]
pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// A button: its label and the link it opens.
pub type Action<'a> = (&'a str, &'a str);

/// The XML of a toast with a title, a line, buttons and an optional link
/// opened by clicking the toast itself.
#[must_use]
pub fn xml(title: &str, line: &str, launch: &str, actions: &[Action<'_>], silent: bool) -> String {
    let mut x = format!(
        "<toast launch=\"{}\" activationType=\"protocol\"><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual>",
        escape(launch),
        escape(title),
        escape(line)
    );
    if !actions.is_empty() {
        x.push_str("<actions>");
        for (label, link) in actions {
            x.push_str(&format!(
                "<action content=\"{}\" activationType=\"protocol\" arguments=\"{}\"/>",
                escape(label),
                escape(link)
            ));
        }
        x.push_str("</actions>");
    }
    if silent {
        x.push_str("<audio silent=\"true\"/>");
    }
    x.push_str("</toast>");
    x
}

/// Shows a toast. Call on a thread with COM initialized (the app's main thread).
///
/// # Errors
/// When Windows refuses the toast (for example, notifications are off).
pub fn show(toast_xml: &str) -> Result<(), WinError> {
    let err = |e: windows::core::Error| WinError(e.message());
    let doc = XmlDocument::new().map_err(err)?;
    doc.LoadXml(&HSTRING::from(toast_xml)).map_err(err)?;
    let toast = ToastNotification::CreateToastNotification(&doc).map_err(err)?;
    let notifier = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(app_id())).map_err(err)?;
    notifier.Show(&toast).map_err(err)
}
