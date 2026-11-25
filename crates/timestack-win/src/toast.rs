//! Windows notifications (toasts) for an app that is not packaged: the app's
//! ID and name are registered under HKCU, and buttons open `timestack://`
//! links, which Windows passes back to `timestack.exe --uri <link>`.
//!
//! Feature doc: docs/features/26-reminders.md

use windows::Data::Xml::Dom::XmlDocument;
use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
use windows::core::HSTRING;

use crate::{WinError, registry};

/// TimeStack's application user model ID.
pub const AUMID: &str = "net.apixels.timestack";

/// Registers the app's notification name and icon, and the `timestack:`
/// link scheme that runs `exe`. Run at every start: it follows the exe if
/// it moved.
///
/// # Errors
/// When the registry cannot be written.
pub fn register(exe: &str, icon: &str) -> Result<(), WinError> {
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
    let notifier = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(AUMID)).map_err(err)?;
    notifier.Show(&toast).map_err(err)
}
