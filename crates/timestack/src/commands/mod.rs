//! Commands the window calls. Each one is small and works on the database;
//! the page draws.
//!
//! Feature doc: docs/features/03-window-shell.md

use std::sync::MutexGuard;

use jiff::civil::Date;
use serde::Serialize;
use tauri::{Emitter, Manager};
use timestack_calendar::{caldav, feed, ics, map};
use timestack_core::quickadd::{self, QuickAdd};
use timestack_core::settings::AgentSettings;
use timestack_core::{
    Account, AccountKind, Calendar, CalendarId, Countdown, DoneTask, FocusRun, FocusSession, Habit, Id, Item, Remind, Scope,
    Space, SpaceId,
};
use timestack_store::Store;

use crate::app::{self, AppState};
use crate::{quick, sync};

type Res<T> = Result<T, String>;

mod accounts;
mod assist;
mod contacts;
mod data;
mod mailbox;

pub use accounts::*;
pub use assist::*;
pub use contacts::*;
pub use data::*;
pub use mailbox::*;

fn store<'a>(state: &'a tauri::State<'_, AppState>) -> Res<MutexGuard<'a, Store>> {
    state.store.lock().map_err(|_| "The database is not available. Restart TimeStack.".to_owned())
}

fn msg(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Runs a command's work on a thread of its own. Tauri runs a command without `async`
/// on the window's thread, and the window stops drawing until it returns: a slow
/// query or a large email froze it ("Not Responding"). Commands that work on the
/// database or on mail use this; those that call the shell stay on the window's thread.
async fn off_ui<T: Send + 'static>(
    app: tauri::AppHandle,
    work: impl FnOnce(&tauri::AppHandle) -> Res<T> + Send + 'static,
) -> Res<T> {
    tauri::async_runtime::spawn_blocking(move || work(&app)).await.map_err(msg)?
}

/// [`off_ui`] for work that reads the app's state.
async fn with_state<T: Send + 'static>(
    app: tauri::AppHandle,
    work: impl FnOnce(&tauri::State<'_, AppState>) -> Res<T> + Send + 'static,
) -> Res<T> {
    off_ui(app, move |app| work(&app.state::<AppState>())).await
}

/// Runs a shell call (open a file, show it in its folder) on the window's thread, where
/// it ran before the work around it moved off that thread, and waits for it.
async fn on_ui<E: std::fmt::Display>(app: &tauri::AppHandle, work: impl FnOnce() -> Result<(), E> + Send + 'static) -> Res<()> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.run_on_main_thread(move || {
        let _ = tx.send(work().map_err(msg));
    })
    .map_err(msg)?;
    rx.await.map_err(msg)?
}

/// Everything the window needs to draw its first screen.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bootstrap {
    version: &'static str,
    data_dir: String,
    device: String,
    today: Date,
    settings: serde_json::Value,
    spaces: Vec<Space>,
    calendars: Vec<Calendar>,
    habits: Vec<Habit>,
    countdowns: Vec<Countdown>,
    /// Focus sessions, for Today's wins and streaks (docs/features/37-progress.md).
    focus: Vec<FocusSession>,
    /// The focus timer that is running or paused (docs/features/22-focus-timer.md).
    focus_run: Option<FocusRun>,
    accounts: Vec<AccountView>,
    providers: serde_json::Value,
    db_bytes: i64,
    /// The database file is encrypted on disk.
    encrypted: bool,
    /// A portable copy, whose database is left unencrypted.
    portable: bool,
    /// The Microsoft Store copy, which the Store updates.
    store: bool,
    /// The Store copy on Windows 11, whose Widgets board can show its card;
    /// Windows 10 has no Widgets board (docs/features/44-microsoft-store.md).
    widgets: bool,
}

#[tauri::command]
pub async fn bootstrap(app: tauri::AppHandle) -> Res<Bootstrap> {
    with_state(app, bootstrap_now).await
}

fn bootstrap_now(state: &tauri::State<'_, AppState>) -> Res<Bootstrap> {
    let s = store(state)?;
    Ok(Bootstrap {
        version: env!("CARGO_PKG_VERSION"),
        data_dir: state.data_dir.display().to_string(),
        device: s.device().to_owned(),
        today: jiff::ZonedDateTime::now().date(),
        settings: s.settings().map_err(msg)?,
        spaces: s.spaces().map_err(msg)?,
        calendars: s.calendars().map_err(msg)?,
        habits: s.habits().map_err(msg)?,
        countdowns: s.countdowns().map_err(msg)?,
        focus: s.focus_sessions().map_err(msg)?,
        focus_run: crate::focus::current(&s).map_err(msg)?,
        accounts: AccountView::all(s.accounts().map_err(msg)?, &s),
        providers: crate::providers::available(),
        db_bytes: s.size_bytes().unwrap_or(0),
        encrypted: timestack_store::crypt::file_state(&crate::paths::database(&state.data_dir))
            .is_ok_and(|f| f == timestack_store::FileState::Encrypted),
        portable: crate::paths::portable(),
        store: crate::paths::store(),
        widgets: crate::paths::store() && timestack_win::windows_build().is_some_and(|b| b >= 22000),
    })
}

/// The page has drawn: show the window without a white flash.
#[tauri::command]
pub fn ready(window: tauri::WebviewWindow) {
    let _ = window.show();
    let _ = window.set_focus();
    crate::focus::refresh();
}

/// The window shows a language: the tray menu, notifications and the sign-in
/// page follow it at once. At the next start the program finds it again
/// from the Language setting and Windows' languages.
#[tauri::command]
pub fn language_shown(lang: &str) {
    crate::lang::set(lang);
}

/// The languages chosen in Windows, most preferred first, for the Language
/// setting's "Windows language".
#[tauri::command]
pub fn windows_languages() -> Vec<String> {
    timestack_win::preferred_languages()
}

/// The accent color chosen in Windows, for Settings › Appearance › Accent
/// color › Match Windows.
#[derive(Debug, Serialize)]
pub struct WindowsAccent {
    light: String,
    dark: String,
}

#[tauri::command]
pub fn windows_accent() -> Option<WindowsAccent> {
    timestack_win::accent().map(|a| WindowsAccent { light: a.light, dark: a.dark })
}

#[tauri::command]
pub async fn items_between(app: tauri::AppHandle, from: Date, to: Date) -> Res<Vec<Item>> {
    with_state(app, move |state| store(state)?.items_between(from, to).map_err(msg)).await
}

#[tauri::command]
pub async fn open_tasks(app: tauri::AppHandle) -> Res<Vec<Item>> {
    with_state(app, |state| store(state)?.open_tasks().map_err(msg)).await
}

/// Saves an item; a CalDAV event also goes to its server.
#[tauri::command]
pub async fn save_item(app: tauri::AppHandle, mut item: Item, scope: Option<Scope>) -> Res<Item> {
    if item.calendar.as_str() == timestack_store::BIRTHDAYS {
        return Err("Birthdays come from Contacts; change the person's birthday there.".to_owned());
    }
    // Join opens the link in the browser: only an https link is kept.
    item.meeting = timestack_core::meeting::checked(&item.meeting).unwrap_or_default();
    item.travel = item.travel.filter(|t| *t > 0).map(|t| t.min(600));
    if let Some(Remind::Before(minutes)) = &mut item.remind {
        *minutes = (*minutes).min(REMIND_MAX);
    }
    let before = sync::with_store(&app, |s| s.item(item.series.as_ref().unwrap_or(&item.id)))?;
    guests_allowed(&app, &item, before.as_ref())?;
    // Some times of an item that repeats here. Without a scope it is checked off, or changed as a whole.
    if let (Some(scope), true, None) = (scope, item.series.is_some(), &item.remote) {
        let id = Id::generate().map_err(msg)?;
        return sync::with_store(&app, |s| s.change_times(&item, scope, id));
    }
    let scope = scope.unwrap_or_default();
    // Every time of a series changes at the server first: this time comes back with the next sync.
    if scope == Scope::All && item.remote.as_ref().is_some_and(|r| r.recurring) {
        sync::push_scoped(&app, &item, scope, before.as_ref())
            .await
            .map_err(|e| format!("The server did not take the change: {e}"))?;
        sync::with_store(&app, |s| s.remind_series(&item))?;
        return Ok(item);
    }
    let saved = sync::with_store(&app, |s| s.put_item(&item))?;
    let pushed = sync::push_scoped(&app, &saved, scope, before.as_ref())
        .await
        .map_err(|e| format!("Saved on this PC, but the server did not take the change: {e}"))?;
    Ok(pushed.unwrap_or(saved))
}

/// The longest time before its start that an item can remind, in minutes.
const REMIND_MAX: u16 = timestack_core::reminders::AHEAD_DAYS * 24 * 60;

/// Guests can be changed only on your own events, on a calendar whose server
/// sends the invitations (docs/features/45-guests.md). Guests an event
/// already had are kept whatever its calendar.
fn guests_allowed(app: &tauri::AppHandle, item: &Item, before: Option<&Item>) -> Res<()> {
    if !crate::providers::guests_changed(before, item) {
        return Ok(());
    }
    if !item.organizer.is_empty() {
        return Err(format!("This event is {}'s; only they can change its guests.", item.organizer));
    }
    let cal = sync::with_store(app, |s| s.calendars())?.into_iter().find(|c| c.id == item.calendar);
    if !cal.is_some_and(|c| c.invites) {
        return Err(NO_INVITES.to_owned());
    }
    if let Some(bad) = item.guests.iter().find(|g| !timestack_core::contact::is_address(&g.address)) {
        return Err(format!("{} is not an email address.", bad.address));
    }
    Ok(())
}

/// Why a calendar cannot have guests; the window says the same.
const NO_INVITES: &str = "This calendar cannot send invitations. Use a Google, Outlook or Fastmail calendar.";

/// When each guest is busy, `days` days from the start of `from`, as the
/// server of `calendar` shares it. Asked only while the event window is open
/// with guests in it.
#[tauri::command]
pub async fn free_busy(app: tauri::AppHandle, calendar: CalendarId, guests: Vec<String>, from: Date, days: u8) -> Res<FreeBusy> {
    let guests: Vec<String> = guests.iter().map(|g| g.trim().to_lowercase()).filter(|g| g.contains('@')).take(20).collect();
    let cal = sync::with_store(&app, |s| s.calendars())?
        .into_iter()
        .find(|c| c.id == calendar)
        .ok_or_else(|| "The calendar is gone.".to_owned())?;
    let none = |note: &str| FreeBusy {
        people: guests.iter().map(|g| PersonBusy { address: g.clone(), busy: None }).collect(),
        note: Some(note.to_owned()),
    };
    if guests.is_empty() {
        return Ok(FreeBusy { people: Vec::new(), note: None });
    }
    if !matches!(cal.source, timestack_core::Source::Google | timestack_core::Source::Microsoft) {
        return Ok(none(&crate::lang::t("This calendar does not show when guests are free.")));
    }
    let account = sync::with_store(&app, |s| s.accounts())?
        .into_iter()
        .find(|a| cal.id.as_str().split(':').next() == Some(a.id.as_str()))
        .ok_or_else(|| "The account of this calendar is gone.".to_owned())?;
    let tz = jiff::tz::TimeZone::system();
    let start = tz.to_timestamp(from.at(0, 0, 0, 0)).map_err(msg)?;
    let end =
        tz.to_timestamp(from.saturating_add(jiff::Span::new().days(i64::from(days.clamp(1, 14)))).at(0, 0, 0, 0)).map_err(msg)?;
    let (busy, note) = crate::providers::free_busy(&app, &cal, &account, &guests, start, end).await?;
    Ok(FreeBusy {
        people: busy
            .into_iter()
            .map(|b| PersonBusy { address: b.address, busy: b.busy.map(|v| v.into_iter().map(|(s, e)| [s, e]).collect()) })
            .collect(),
        note,
    })
}

/// When guests are busy, for the event window.
#[derive(serde::Serialize)]
pub struct FreeBusy {
    people: Vec<PersonBusy>,
    note: Option<String>,
}

/// When one guest is busy: start and end in Unix milliseconds; `None` when
/// not shared.
#[derive(serde::Serialize)]
pub struct PersonBusy {
    address: String,
    busy: Option<Vec<[i64; 2]>>,
}

/// Deletes an item, or one time of a repeating item; an event of an account
/// also on its server. With `scope` all, every time of a Google or Microsoft
/// event that repeats.
#[tauri::command]
pub async fn delete_item(app: tauri::AppHandle, id: Id, scope: Option<Scope>) -> Res<()> {
    if id.as_str().starts_with("birthday:") {
        return Err("Birthdays come from Contacts; change the person's birthday there.".to_owned());
    }
    let item = sync::with_store(&app, |s| s.item(&id))?;
    if let (Some(scope), None) = (scope, &item) {
        return sync::with_store(&app, |s| s.delete_times(&id, scope));
    }
    if scope == Some(Scope::All)
        && let Some(it) = item.as_ref().filter(|i| i.remote.as_ref().is_some_and(|r| r.recurring))
    {
        return sync::push_delete_series(&app, it).await.map_err(|e| format!("The server did not delete it: {e}"));
    }
    sync::with_store(&app, |s| s.delete_item(&id))?;
    if let Some(it) = item {
        sync::push_delete(&app, &it).await.map_err(|e| format!("Deleted on this PC, but the server did not take it: {e}"))?;
    }
    Ok(())
}

#[tauri::command]
pub async fn search_items(app: tauri::AppHandle, query: String) -> Res<Vec<Item>> {
    with_state(app, move |state| store(state)?.search(&query, 50).map_err(msg)).await
}

#[tauri::command]
pub async fn parse_quick(app: tauri::AppHandle, text: String) -> Res<QuickAdd> {
    with_state(app, move |state| Ok(quickadd::parse(&text, quick::context(&state.agent_settings(), crate::lang::current()))))
        .await
}

#[tauri::command]
pub async fn quick_add(app: tauri::AppHandle, text: String, space: Option<SpaceId>) -> Res<Item> {
    with_state(app, move |state| {
        let q = quickadd::parse(&text, quick::context(&state.agent_settings(), crate::lang::current()));
        let mut s = store(state)?;
        let spaces = s.spaces().map_err(msg)?;
        let item = quick::item_from(&q, Id::generate().map_err(msg)?, &spaces, space.as_ref());
        s.put_item(&item).map_err(msg)
    })
    .await
}

#[tauri::command]
pub fn new_id() -> Res<Id> {
    Id::generate().map_err(msg)
}

#[tauri::command]
pub async fn save_space(app: tauri::AppHandle, space: Space) -> Res<()> {
    if space.name.trim().is_empty() {
        return Err("A space needs a name.".to_owned());
    }
    if space.schedule.0.iter().flatten().any(|r| !r.is_valid()) {
        return Err("Each day's hours must start before they end.".to_owned());
    }
    with_state(app, move |state| store(state)?.put_space(&space).map_err(msg)).await
}

#[tauri::command]
pub async fn delete_space(app: tauri::AppHandle, id: SpaceId) -> Res<()> {
    with_state(app, move |state| store(state)?.delete_space(&id).map_err(msg)).await
}

#[tauri::command]
pub async fn reorder_spaces(app: tauri::AppHandle, ids: Vec<SpaceId>) -> Res<()> {
    with_state(app, move |state| store(state)?.reorder_spaces(&ids).map_err(msg)).await
}

#[tauri::command]
pub async fn save_calendar(app: tauri::AppHandle, calendar: Calendar) -> Res<()> {
    with_state(app, move |state| store(state)?.put_calendar(&calendar).map_err(msg)).await
}

/// Saves the settings off the window's thread (the database may be busy with a
/// sync), then applies start with Windows, the jump list and the shortcut on it.
#[tauri::command]
pub async fn save_settings(app: tauri::AppHandle, settings: serde_json::Value) -> Res<()> {
    if !settings.is_object() {
        return Err("Settings must be an object.".to_owned());
    }
    let after = AgentSettings::from_json(&settings);
    let before = with_state(app.clone(), move |state| {
        let before = state.agent_settings();
        store(state)?.put_settings(&settings).map_err(msg)?;
        Ok(before)
    })
    .await?;
    let handle = app.clone();
    on_ui(&app, move || {
        app::sync_autostart(&handle, after.autostart);
        if before.taskbar_focus != after.taskbar_focus {
            crate::focus::refresh();
        }
        if before.jumplist != after.jumplist {
            app::sync_jumplist(after.jumplist);
        }
        if before.global_key != after.global_key
            && let Some(problem) = app::register_shortcut(&handle, &after.global_key)
        {
            return Err(problem);
        }
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn reset_settings(app: tauri::AppHandle) -> Res<()> {
    with_state(app.clone(), |state| store(state)?.reset_settings().map_err(msg)).await?;
    let handle = app.clone();
    on_ui(&app, move || {
        app::sync_autostart(&handle, AgentSettings::default().autostart);
        Ok::<(), String>(())
    })
    .await
}

#[tauri::command]
pub async fn save_habit(app: tauri::AppHandle, habit: Habit) -> Res<()> {
    with_state(app, move |state| store(state)?.put_habit(&habit).map_err(msg)).await
}

#[tauri::command]
pub async fn delete_habit(app: tauri::AppHandle, id: Id) -> Res<()> {
    with_state(app, move |state| store(state)?.delete_habit(&id).map_err(msg)).await
}

/// Keeps one run of the focus timer (docs/features/37-progress.md).
#[tauri::command]
pub async fn save_focus(app: tauri::AppHandle, session: FocusSession) -> Res<()> {
    with_state(app, move |state| store(state)?.put_focus(&session).map_err(msg)).await
}

/// Starts, pauses, lengthens or (with none) clears the focus timer
/// (docs/features/22-focus-timer.md).
#[tauri::command]
pub async fn save_focus_run(app: tauri::AppHandle, run: Option<FocusRun>) -> Res<()> {
    with_state(app, move |state| crate::focus::set(&mut *store(state)?, run.as_ref()).map_err(msg)).await
}

/// A small picture of the unread count for the taskbar icon, drawn by the page.
#[derive(Debug, serde::Deserialize)]
pub struct Badge {
    /// Its width and height, in pixels.
    size: u32,
    /// Its pixels: red, green, blue and opacity, row by row.
    rgba: Vec<u8>,
    /// The number, for systems that draw it themselves.
    count: i64,
}

/// Shows the unread count on the window's taskbar icon, or takes it off
/// (docs/features/28-taskbar-and-widgets.md).
#[tauri::command]
pub fn taskbar_badge(app: tauri::AppHandle, badge: Option<Badge>) -> Res<()> {
    let Some(window) = app.get_webview_window(app::MAIN) else { return Ok(()) };
    if badge.as_ref().is_some_and(|b| b.size > 64 || b.rgba.len() != b.size as usize * b.size as usize * 4) {
        return Err("The badge is not a picture of its size.".to_owned());
    }
    tracing::debug!(count = badge.as_ref().map(|b| b.count), "taskbar badge");
    #[cfg(windows)]
    {
        let icon = badge.map(|b| tauri::image::Image::new_owned(b.rgba, b.size, b.size));
        window.set_overlay_icon(icon).map_err(msg)
    }
    #[cfg(not(windows))]
    {
        window.set_badge_count(badge.map(|b| b.count)).map_err(msg)
    }
}

/// Every checked-off task, for records, milestones and the mosaic.
#[tauri::command]
pub async fn done_tasks(app: tauri::AppHandle) -> Res<Vec<DoneTask>> {
    with_state(app, |state| store(state)?.done_tasks().map_err(msg)).await
}

#[tauri::command]
pub async fn save_countdown(app: tauri::AppHandle, countdown: Countdown) -> Res<()> {
    with_state(app, move |state| store(state)?.put_countdown(&countdown).map_err(msg)).await
}

#[tauri::command]
pub async fn delete_countdown(app: tauri::AppHandle, id: Id) -> Res<()> {
    with_state(app, move |state| store(state)?.delete_countdown(&id).map_err(msg)).await
}

/// Pages TimeStack links to; anything else is refused.
const LINKS: [&str; 5] = [
    "https://github.com/apixelsnet/timestack",
    // The website, with the privacy policy (docs/features/46-website.md).
    "https://timestack.apixels.net",
    "https://buymeacoffee.com/pixelsthecoder",
    // TimeStack in the Microsoft Store (About in a copy from GitHub).
    "ms-windows-store://pdp/?ProductId=9N7JBBP5X65G",
    // Downloads and updates in the Microsoft Store (the Store copy's About).
    "ms-windows-store://downloadsandupdates",
];

/// Whether a link is one of TimeStack's own pages, or under one.
fn is_ours(url: &str) -> bool {
    LINKS.iter().any(|base| url == *base || url.starts_with(&format!("{base}/")))
}

#[tauri::command]
pub fn open_link(url: String) -> Res<()> {
    if !is_ours(&url) {
        return Err("TimeStack opens only its own pages.".to_owned());
    }
    tauri_plugin_opener::open_url(url, None::<&str>).map_err(msg)
}

#[tauri::command]
pub fn open_data_folder(state: tauri::State<'_, AppState>) -> Res<()> {
    tauri_plugin_opener::open_path(state.data_dir.display().to_string(), None::<&str>).map_err(msg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_open_only_the_projects_own_pages() {
        for ours in [
            "https://timestack.apixels.net/privacy/",
            "https://github.com/apixelsnet/timestack",
            "https://github.com/apixelsnet/timestack/blob/main/LICENSE",
        ] {
            assert!(is_ours(ours), "{ours}");
        }
        for other in [
            "https://timestack.apixels.net.example.com/privacy/",
            "https://timestack.apixels.net@example.com/",
            "http://timestack.apixels.net/privacy/",
            "https://github.com/apixelsnet/timestack-other",
        ] {
            assert!(!is_ours(other), "{other}");
        }
    }
}
