//! Windows notifications (toasts). For a copy from GitHub, which is not
//! packaged, the app's ID and name are registered under HKCU; the Microsoft
//! Store copy has them from its package manifest. Buttons open links of the
//! copy that shows them (`timestack_core::links`), which Windows passes back
//! to `timestack.exe --uri <link>`.
//!
//! Feature doc: docs/features/26-reminders.md

use std::path::Path;

use windows::Data::Xml::Dom::XmlDocument;
use windows::UI::Notifications::{
    NotificationSetting, ToastNotification, ToastNotificationManager, ToastNotificationMode, ToastNotifier,
};
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_FILENAME, SND_NODEFAULT, SND_SYSTEM};
use windows::Win32::UI::Shell::{QUNS_ACCEPTS_NOTIFICATIONS, SHQueryUserNotificationState};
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
/// package manifest instead, with a scheme of its own, so this does nothing
/// there.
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

/// Text made safe for toast XML. Characters XML does not allow are left out:
/// with one of them in a subject, Windows refuses the whole toast.
#[must_use]
pub fn escape(s: &str) -> String {
    let allowed = |c: &char| !matches!(c, '\0'..='\x08' | '\x0b' | '\x0c' | '\x0e'..='\x1f' | '\u{fffe}' | '\u{ffff}');
    let s: String = s.chars().filter(allowed).collect();
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// What a toast plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Audio<'a> {
    /// The sound of every toast.
    Default,
    /// Nothing.
    Silent,
    /// Another sound of Windows, such as `ms-winsoundevent:Notification.Mail`.
    Windows(&'a str),
}

/// A button: its label and the link it opens.
pub type Action<'a> = (&'a str, &'a str);

/// The XML of a toast with a title, a line, buttons, an optional link opened
/// by clicking the toast itself, and its sound.
#[must_use]
pub fn xml(title: &str, line: &str, launch: &str, actions: &[Action<'_>], audio: Audio<'_>) -> String {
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
    match audio {
        Audio::Default => {}
        Audio::Silent => x.push_str("<audio silent=\"true\"/>"),
        Audio::Windows(name) => x.push_str(&format!("<audio src=\"{}\"/>", escape(name))),
    }
    x.push_str("</toast>");
    x
}

fn err(e: windows::core::Error) -> WinError {
    WinError(e.message())
}

fn notifier() -> Result<ToastNotifier, WinError> {
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(app_id())).map_err(err)
}

fn show_on(notifier: &ToastNotifier, toast_xml: &str) -> Result<(), WinError> {
    let doc = XmlDocument::new().map_err(err)?;
    doc.LoadXml(&HSTRING::from(toast_xml)).map_err(err)?;
    let toast = ToastNotification::CreateToastNotification(&doc).map_err(err)?;
    notifier.Show(&toast).map_err(err)
}

/// Shows a toast. Call on a thread with COM initialized (the app's main thread).
///
/// # Errors
/// When Windows refuses the toast (for example, notifications are off).
pub fn show(toast_xml: &str) -> Result<(), WinError> {
    show_on(&notifier()?, toast_xml)
}

fn mode() -> windows::core::Result<ToastNotificationMode> {
    ToastNotificationManager::GetDefault()?.NotificationMode()
}

/// Whether Windows tells when Do Not Disturb is on (since Windows 11 24H2).
/// Without it, a sound file could play during Do Not Disturb.
#[must_use]
pub fn tells_do_not_disturb() -> bool {
    mode().is_ok()
}

/// Whether nothing holds back the sound of a toast now: TimeStack's
/// notifications are on, Do Not Disturb is off, and no full-screen app or
/// presentation is in the way. When Windows does not say, it counts as held back.
fn sound_allowed(notifier: &ToastNotifier) -> bool {
    // SAFETY: the call takes no pointer from here; it only returns a state.
    let state = unsafe { SHQueryUserNotificationState() };
    notifier.Setting() == Ok(NotificationSetting::Enabled)
        && mode() == Ok(ToastNotificationMode::Unrestricted)
        && state == Ok(QUNS_ACCEPTS_NOTIFICATIONS)
}

/// Shows a toast and plays a .wav file. Windows plays no file for an app that
/// is not packaged, so the toast shown is `silent` and the file plays from
/// here, as a system sound. When something holds back sounds, or Windows does
/// not say, `normal` is shown instead, and Windows decides what plays.
/// Call on the same thread as [`show`].
///
/// # Errors
/// When Windows refuses the toast, or cannot play the file.
pub fn show_with_file(normal: &str, silent: &str, file: &Path) -> Result<(), WinError> {
    let notifier = notifier()?;
    if !sound_allowed(&notifier) {
        return show_on(&notifier, normal);
    }
    show_on(&notifier, silent)?;
    let name = HSTRING::from(file);
    // SAFETY: `name` ends in a zero and lives until the call returns, which
    // reads it before it starts to play; no module is used.
    let played = unsafe { PlaySoundW(&name, None, SND_FILENAME | SND_ASYNC | SND_NODEFAULT | SND_SYSTEM) };
    if played.as_bool() { Ok(()) } else { Err(WinError("The sound file could not be played.".to_owned())) }
}
