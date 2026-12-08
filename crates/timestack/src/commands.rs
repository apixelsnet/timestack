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
    Account, AccountKind, Calendar, CalendarId, Countdown, DoneTask, FocusSession, Habit, Id, Item, Scope, Space, SpaceId,
};
use timestack_store::Store;

use crate::app::{self, AppState};
use crate::{quick, sync};

type Res<T> = Result<T, String>;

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
    accounts: Vec<AccountView>,
    providers: serde_json::Value,
    db_bytes: i64,
    /// The database file is encrypted on disk.
    encrypted: bool,
    /// A portable copy, whose database is left unencrypted.
    portable: bool,
    /// The Microsoft Store copy, which the Store updates.
    store: bool,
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
        accounts: AccountView::all(s.accounts().map_err(msg)?, &s),
        providers: crate::providers::available(),
        db_bytes: s.size_bytes().unwrap_or(0),
        encrypted: timestack_store::crypt::file_state(&crate::paths::database(&state.data_dir))
            .is_ok_and(|f| f == timestack_store::FileState::Encrypted),
        portable: crate::paths::portable(),
        store: crate::paths::store(),
    })
}

/// The page has drawn: show the window without a white flash.
#[tauri::command]
pub fn ready(window: tauri::WebviewWindow) {
    let _ = window.show();
    let _ = window.set_focus();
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
    let scope = scope.unwrap_or_default();
    let before = sync::with_store(&app, |s| s.item(&item.id))?;
    guests_allowed(&app, &item, before.as_ref())?;
    // Every time of a series changes at the server first: this time comes back with the next sync.
    if scope == Scope::All && item.remote.as_ref().is_some_and(|r| r.recurring) {
        sync::push_scoped(&app, &item, scope, before.as_ref())
            .await
            .map_err(|e| format!("The server did not take the change: {e}"))?;
        return Ok(item);
    }
    let saved = sync::with_store(&app, |s| s.put_item(&item))?;
    let pushed = sync::push_scoped(&app, &saved, scope, before.as_ref())
        .await
        .map_err(|e| format!("Saved on this PC, but the server did not take the change: {e}"))?;
    Ok(pushed.unwrap_or(saved))
}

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
    with_state(app, move |state| Ok(quickadd::parse(&text, jiff::ZonedDateTime::now().date(), state.agent_settings().ev_len)))
        .await
}

#[tauri::command]
pub async fn quick_add(app: tauri::AppHandle, text: String, space: Option<SpaceId>) -> Res<Item> {
    with_state(app, move |state| {
        let q = quickadd::parse(&text, jiff::ZonedDateTime::now().date(), state.agent_settings().ev_len);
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
const LINKS: [&str; 4] = [
    "https://github.com/apixelsnet/timestack",
    "https://buymeacoffee.com/pixelsthecoder",
    // TimeStack in the Microsoft Store (About in a copy from GitHub).
    "ms-windows-store://pdp/?ProductId=9N7JBBP5X65G",
    // Downloads and updates in the Microsoft Store (the Store copy's About).
    "ms-windows-store://downloadsandupdates",
];

#[tauri::command]
pub fn open_link(url: String) -> Res<()> {
    if !LINKS.iter().any(|base| url == *base || url.starts_with(&format!("{base}/"))) {
        return Err("TimeStack opens only its own pages.".to_owned());
    }
    tauri_plugin_opener::open_url(url, None::<&str>).map_err(msg)
}

#[tauri::command]
pub fn open_data_folder(state: tauri::State<'_, AppState>) -> Res<()> {
    tauri_plugin_opener::open_path(state.data_dir.display().to_string(), None::<&str>).map_err(msg)
}

// ------------------------------------------------------------ accounts (docs/features/06-caldav-and-ics.md)

#[tauri::command]
pub async fn accounts(app: tauri::AppHandle) -> Res<Vec<AccountView>> {
    with_state(app, |state| {
        let s = store(state)?;
        Ok(AccountView::all(s.accounts().map_err(msg)?, &s))
    })
    .await
}

/// An account as the window shows it: with whether it is syncing now, so a
/// long first sync reads "Syncing…" rather than "Not synced yet", and what it
/// must be signed in again for. Neither is stored with the account: both are
/// of this PC.
#[derive(Serialize)]
pub struct AccountView {
    #[serde(flatten)]
    account: Account,
    syncing: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    renew: Option<Renew>,
}

/// What an account must be signed in again for (docs/features/21-tasks.md).
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Renew {
    /// Its sign-in allows only reading tasks, which are kept in step.
    Tasks,
}

impl AccountView {
    fn all(list: Vec<Account>, s: &Store) -> Vec<Self> {
        list.into_iter()
            .map(|account| Self {
                syncing: sync::is_syncing(account.id.as_str()),
                renew: crate::task_sync::needs_sign_in(s, &account).unwrap_or(false).then_some(Renew::Tasks),
                account,
            })
            .collect()
    }
}

fn new_account(kind: AccountKind, name: String, url: String, user: String, space: Option<SpaceId>) -> Res<Account> {
    Ok(Account {
        id: Id::generate().map_err(msg)?,
        kind,
        name,
        url,
        user,
        space,
        synced: 0,
        error: None,
        mail: false,
        smtp: String::new(),
        login: String::new(),
        aliases: Vec::new(),
        manual: false,
    })
}

/// Signs in to a CalDAV server, keeps the password in the secret store and
/// syncs its calendars.
#[tauri::command]
pub async fn add_caldav(
    app: tauri::AppHandle,
    url: String,
    user: String,
    password: String,
    space: Option<SpaceId>,
) -> Res<Account> {
    let base = url::Url::parse(url.trim()).map_err(|_| "Type the server address, starting with https://.".to_owned())?;
    let password = zeroize::Zeroizing::new(password);
    let client = caldav::Client::new(&base, user.trim(), &password).map_err(msg)?;
    let found = client.discover(&base).await.map_err(msg)?;
    let host = base.host_str().unwrap_or("CalDAV").trim_start_matches("caldav.").to_owned();
    let name = if host.contains("icloud") {
        "iCloud".to_owned()
    } else if host.contains("fastmail") {
        "Fastmail".to_owned()
    } else {
        host
    };
    let account = new_account(AccountKind::CalDav, name, base.to_string(), user.trim().to_owned(), space)?;
    {
        let state = app.state::<AppState>();
        state.secrets.set(&account.secret_key(), &password).map_err(msg)?;
    }
    sync::with_store(&app, |s| s.put_account(&account))?;
    tracing::info!(calendars = found.len(), "CalDAV account added");
    sync::sync_account(&app, account.clone()).await?;
    Ok(account)
}

/// Subscribes to a calendar link.
#[tauri::command]
pub async fn add_ics(app: tauri::AppHandle, url: String, name: String, space: Option<SpaceId>) -> Res<Account> {
    let link = feed::normalize(&url).map_err(msg)?;
    let name = if name.trim().is_empty() { link.host_str().unwrap_or("Calendar").to_owned() } else { name.trim().to_owned() };
    let account = new_account(AccountKind::Ics, name, link.to_string(), String::new(), space)?;
    sync::with_store(&app, |s| s.put_account(&account))?;
    if let Err(e) = sync::sync_account(&app, account.clone()).await {
        let _ = sync::with_store(&app, |s| s.delete_account(&account.id));
        return Err(e);
    }
    Ok(account)
}

/// Adds the events of a calendar file to the "On this PC" calendar. Returns how many.
#[tauri::command]
pub async fn import_ics(app: tauri::AppHandle, text: String, space: Option<SpaceId>) -> Res<usize> {
    with_state(app, move |state| {
        let events = ics::parse(&text);
        if events.is_empty() {
            return Err("No events found in that file.".to_owned());
        }
        let mut items = map::to_local_items(&events, &CalendarId::local(), &jiff::tz::TimeZone::system());
        let mut s = store(state)?;
        for it in &mut items {
            it.space.clone_from(&space);
            s.put_item(it).map_err(msg)?;
        }
        Ok(items.len())
    })
    .await
}

#[tauri::command]
pub async fn remove_account(app: tauri::AppHandle, id: Id) -> Res<()> {
    with_state(app.clone(), move |state| {
        let mut s = store(state)?;
        if let Some(a) = s.accounts().map_err(msg)?.into_iter().find(|a| a.id == id) {
            state.secrets.delete(&a.secret_key()).map_err(msg)?;
        }
        s.delete_account(&id).map_err(msg)
    })
    .await?;
    // Its email goes in the background.
    crate::erase::wake(&app);
    Ok(())
}

/// The removed accounts with email on this PC.
#[tauri::command]
pub async fn mail_removed(app: tauri::AppHandle) -> Res<Vec<timestack_store::RemovedMail>> {
    off_ui(app, crate::erase::status).await
}

/// Deletes the email of these removed accounts from this PC, in the background.
#[tauri::command]
pub async fn mail_removed_delete(app: tauri::AppHandle, accounts: Vec<Id>) -> Res<()> {
    off_ui(app, move |app| crate::erase::removed(app, &accounts)).await
}

/// Syncs every account now; returns the problems, if any.
#[tauri::command]
pub async fn sync_now(app: tauri::AppHandle) -> Res<Vec<String>> {
    Ok(sync::sync_all(&app).await)
}

/// Syncs one account now, also one synced only when asked; returns its
/// problem, if any.
#[tauri::command]
pub async fn sync_one(app: tauri::AppHandle, id: Id) -> Res<Option<String>> {
    let account = sync::with_store(&app, |s| s.accounts())?.into_iter().find(|a| a.id == id);
    let Some(account) = account else { return Err("The account is gone.".to_owned()) };
    let problem = sync::sync_account(&app, account).await.err();
    let _ = crate::mirror::run(&app).await;
    Ok(problem)
}

/// Syncs an account every few minutes (`manual` false) or only when asked.
#[tauri::command]
pub async fn set_manual_sync(app: tauri::AppHandle, id: Id, manual: bool) -> Res<()> {
    off_ui(app, move |app| {
        sync::with_store(app, |s| match s.accounts()?.into_iter().find(|a| a.id == id) {
            Some(now) => s.put_account(&Account { manual, ..now }),
            None => Ok(()),
        })?;
        let _ = app.emit("accounts-changed", ());
        Ok(())
    })
    .await
}

/// Signs in to Google or Microsoft in the browser and adds the account.
/// Returns once the account is saved: the first sync (calendars and up to
/// 2000 recent messages) can take minutes, so it runs on its own and the
/// window hears `data-changed` when it ends; a problem shows under the account.
#[tauri::command]
pub async fn sign_in(app: tauri::AppHandle, provider: String, space: Option<SpaceId>) -> Res<Account> {
    let kind = match provider.as_str() {
        "google" => AccountKind::Google,
        "microsoft" => AccountKind::Microsoft,
        _ => return Err("Unknown provider.".to_owned()),
    };
    let account = crate::providers::sign_in(&app, kind, space).await?;
    let first = account.clone();
    tauri::async_runtime::spawn(async move {
        let _ = sync::sync_account(&app, first).await;
    });
    Ok(account)
}

/// Signs an account in again through the browser, keeping the account and
/// its email, then syncs it, which sends task changes that waited. Returns
/// what is still missing, such as the permission to change tasks when it was
/// left out on the provider's page.
#[tauri::command]
pub async fn sign_in_again(app: tauri::AppHandle, id: Id) -> Res<Option<String>> {
    let account = crate::providers::sign_in_again(&app, &id).await?;
    let still = sync::with_store(&app, |s| crate::task_sync::needs_sign_in(s, &account))?;
    let _ = app.emit("data-changed", ());
    let again = account.clone();
    tauri::async_runtime::spawn(async move {
        let _ = sync::sync_account(&app, again).await;
        let _ = app.emit("data-changed", ());
    });
    Ok(still.then(|| {
        format!(
            "{} still does not let TimeStack change tasks. Sign in again and allow TimeStack to change your tasks.",
            account.name
        )
    }))
}

/// Shows a sample reminder the way Windows will.
#[tauri::command]
pub fn test_reminder(app: tauri::AppHandle) {
    crate::reminders::test(&app);
}

fn notice_event(name: &str) -> Res<timestack_core::sounds::Event> {
    timestack_core::sounds::Event::named(name).ok_or_else(|| "Unknown notification.".to_owned())
}

/// Which notifications have a sound file, and whether one can be chosen.
#[tauri::command]
pub async fn own_sounds(app: tauri::AppHandle) -> Res<crate::notices::OwnSounds> {
    off_ui(app, |app| Ok(crate::notices::own_sounds(app))).await
}

/// Keeps a copy of a sound file (base64) for a kind of notification, or
/// removes it.
#[tauri::command]
pub async fn keep_own_sound(app: tauri::AppHandle, event: String, data: Option<String>) -> Res<()> {
    use timestack_core::sounds::{MAX_BYTES, WavError};
    off_ui(app, move |app| {
        let event = notice_event(&event)?;
        let Some(data) = data else { return crate::notices::keep_own(app, event, None) };
        // Checked before it is decoded: base64 takes 4 characters for 3 bytes.
        if data.len() > MAX_BYTES / 3 * 4 + 8 {
            return Err(WavError::Large.to_string());
        }
        let bytes = timestack_mail::b64::decode(&data).ok_or_else(|| WavError::Format.to_string())?;
        crate::notices::keep_own(app, event, Some(&bytes))
    })
    .await
}

/// Shows a notification of a kind, to hear its sound.
#[tauri::command]
pub async fn test_sound(app: tauri::AppHandle, event: String) -> Res<()> {
    off_ui(app, move |app| {
        crate::notices::test(app, notice_event(&event)?);
        Ok(())
    })
    .await
}

// ------------------------------------------------------------ mail (docs/features/14-19)

/// Sets the other addresses a mailbox sends from, from a typed or pasted
/// list (one per line, or separated by commas).
#[tauri::command]
pub async fn set_aliases(app: tauri::AppHandle, id: Id, text: String) -> Res<Account> {
    off_ui(app, move |app| crate::mail::set_aliases(app, &id, &text)).await
}

/// Adds an IMAP mailbox once it signs in. Returns then: the first sync (up
/// to 2000 recent messages) runs on its own, as for Google and Microsoft.
#[tauri::command]
pub async fn add_imap(app: tauri::AppHandle, mailbox: crate::mail::NewMailbox) -> Res<Account> {
    let account = crate::mail::add_imap(&app, mailbox).await?;
    let first = account.clone();
    tauri::async_runtime::spawn(async move {
        let _ = sync::sync_account(&app, first).await;
    });
    Ok(account)
}

/// The most emails one page of a list holds; the window asks for the next page as
/// the list is scrolled to its end.
const PAGE_MAX: u32 = 200;

/// A page of a mail list: `limit` emails (at most [`PAGE_MAX`]) from `offset`.
#[tauri::command]
#[allow(clippy::too_many_arguments, reason = "each argument is one filter of the list the window asks for")]
pub async fn mail_list(
    app: tauri::AppHandle,
    folder: String,
    accounts: Vec<String>,
    unread: bool,
    starred: bool,
    files: bool,
    plan: Option<bool>,
    query: String,
    offset: u32,
    limit: Option<u32>,
    space_accounts: Option<Vec<String>>,
) -> Res<Vec<timestack_core::mail::Message>> {
    let limit = limit.unwrap_or(PAGE_MAX).clamp(1, PAGE_MAX);
    let plan = plan.unwrap_or(false);
    let q = timestack_store::MailQuery {
        folder,
        accounts,
        unread,
        starred,
        files,
        plan,
        query,
        limit,
        offset,
        space_accounts,
        ..Default::default()
    };
    off_ui(app, move |app| {
        let q = scoped(app, q);
        sync::with_store(app, |s| s.messages(&q))
    })
    .await
}

/// Unread emails a saved search finds, up to 1,000, for the folder pane
/// (docs/features/10-filters-and-lenses.md).
#[tauri::command]
pub async fn mail_unread_count(
    app: tauri::AppHandle,
    accounts: Vec<String>,
    query: String,
    space_accounts: Option<Vec<String>>,
) -> Res<u32> {
    let q = timestack_store::MailQuery {
        folder: "all".into(),
        accounts,
        query,
        space_accounts,
        unread: true,
        limit: 1000,
        ..Default::default()
    };
    off_ui(app, move |app| {
        let q = scoped(app, q);
        sync::with_store(app, |s| s.message_ids(&q)).map(|ids| u32::try_from(ids.len()).unwrap_or(u32::MAX))
    })
    .await
}

/// A list's query with the folders of your own its `in:` words name, found
/// by name and by path in the accounts it lists
/// (docs/features/10-filters-and-lenses.md).
fn scoped(app: &tauri::AppHandle, mut q: timestack_store::MailQuery) -> timestack_store::MailQuery {
    use timestack_core::mailsearch::{self, Word};
    let own = |w: &Word| matches!(w, Word::In(name) if mailsearch::standard_folder(name).is_none());
    if mailsearch::parse(&q.query).iter().any(own) {
        let accounts: Vec<Id> = if q.accounts.is_empty() {
            sync::with_store(app, |s| s.accounts()).unwrap_or_default().into_iter().map(|a| a.id).collect()
        } else {
            q.accounts.iter().map(Id::from_string).collect()
        };
        q.named = crate::folders::named(app, &accounts);
    }
    q
}

/// The emails of Today's **Email that needs you**.
#[tauri::command]
pub async fn mail_needs(app: tauri::AppHandle, accounts: Vec<String>) -> Res<Vec<timestack_core::mail::Message>> {
    with_state(app, move |state| {
        let now = jiff::ZonedDateTime::now();
        let minute = u16::try_from(i32::from(now.hour()) * 60 + i32::from(now.minute())).unwrap_or(0);
        let s = store(state)?;
        crate::needs::list(&s, accounts, now.date(), minute).map_err(msg)
    })
    .await
}

/// Unread and total emails by account and list, for the folder pane.
#[tauri::command]
pub async fn mail_folder_counts(app: tauri::AppHandle, accounts: Vec<String>) -> Res<Vec<timestack_store::FolderCount>> {
    with_state(app, move |state| store(state)?.folder_counts(&accounts).map_err(msg)).await
}

/// The folders of your own of these accounts.
#[tauri::command]
pub async fn mail_own_folders(app: tauri::AppHandle, accounts: Vec<Id>) -> Res<Vec<crate::folders::OwnFolder>> {
    off_ui(app, move |app| Ok(crate::folders::listed(app, &accounts))).await
}

fn mail_account(app: &tauri::AppHandle, id: &Id) -> Res<timestack_core::Account> {
    sync::with_store(app, |s| s.accounts())?
        .into_iter()
        .find(|a| a.id == *id && a.mail)
        .ok_or_else(|| "That mailbox is no longer here.".to_owned())
}

/// Makes a folder of your own, at the top or in `parent`.
#[tauri::command]
pub async fn mail_folder_new(app: tauri::AppHandle, account: Id, name: String, parent: Option<String>) -> Res<()> {
    let account = mail_account(&app, &account)?;
    crate::folders::create(&app, &account, &name, parent.as_deref()).await
}

/// Renames a folder of your own.
#[tauri::command]
pub async fn mail_folder_rename(app: tauri::AppHandle, account: Id, folder: String, name: String) -> Res<()> {
    let account = mail_account(&app, &account)?;
    crate::folders::rename(&app, &account, &folder, &name).await
}

/// Deletes a folder of your own, with the folders in it.
#[tauri::command]
pub async fn mail_folder_delete(app: tauri::AppHandle, account: Id, folder: String) -> Res<()> {
    let account = mail_account(&app, &account)?;
    crate::folders::delete(&app, &account, &folder).await
}

/// A message's cleaned HTML and text, and its conversation.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MailBody {
    html: String,
    text: String,
    thread: Vec<timestack_core::mail::Message>,
    /// For an encrypted or signed email: what opening it found (docs/features/43-encrypted-email.md).
    secure: Option<crate::secure::Opened>,
}

#[tauri::command]
pub async fn mail_body(app: tauri::AppHandle, id: Id) -> Res<MailBody> {
    off_ui(app, move |app| mail_body_now(app, &id)).await
}

fn mail_body_now(app: &tauri::AppHandle, id: &Id) -> Res<MailBody> {
    let (mut html, mut text, m, thread, raw) = sync::with_store(app, |s| {
        let (html, text) = s.message_body(id)?.unwrap_or_default();
        let m = s.message(id)?;
        let thread = match &m {
            Some(m) => s.thread(&m.thread)?.into_iter().filter(|x| x.id != m.id).collect(),
            None => Vec::new(),
        };
        let raw = match &m {
            Some(m) if m.protection != timestack_core::mail::Protection::Plain => s.message_raw(&m.id)?,
            _ => None,
        };
        Ok((html, text, m, thread, raw))
    })?;
    let mut secure = None;
    if let Some(m) = m.filter(|m| m.protection != timestack_core::mail::Protection::Plain) {
        // The store is not held while decrypting.
        let (h, t, opened) = crate::secure::open(app, &m, raw.as_deref());
        if m.protection == timestack_core::mail::Protection::Encrypted {
            html = h;
            text = t;
        }
        secure = Some(opened);
    }
    Ok(MailBody { html, text, thread, secure })
}

/// Marks every unread email of a list read (Mark all as read), in the background: the
/// same list and every filter of `mail_list`, also beyond the pages shown.
#[tauri::command]
#[allow(clippy::too_many_arguments, reason = "each argument is one filter of the list the window asks for")]
pub async fn mail_read_all(
    app: tauri::AppHandle,
    folder: String,
    accounts: Vec<String>,
    starred: bool,
    files: bool,
    plan: bool,
    query: String,
    space_accounts: Option<Vec<String>>,
) -> Res<crate::mark::Marked> {
    let q = timestack_store::MailQuery { folder, accounts, starred, files, plan, query, space_accounts, ..Default::default() };
    let q = off_ui(app.clone(), move |app| Ok(scoped(app, q))).await?;
    crate::mark::read_all(&app, q).await
}

/// Marks these emails read or unread and says what changed. `copies`: also the other
/// copies of an email delivered more than once; not for Undo, which puts back only
/// what was changed.
#[tauri::command]
pub async fn mail_mark(app: tauri::AppHandle, ids: Vec<Id>, read: bool, copies: bool) -> Res<crate::mark::Marked> {
    use crate::mark::{Copies, Mark};
    let mark = if read { Mark::Read } else { Mark::Unread };
    let copies = if copies { Copies::Along } else { Copies::Left };
    // A task of its own: it goes on when the window is closed or reloaded.
    tauri::async_runtime::spawn(async move { crate::mark::mark(&app, &ids, mark, copies).await }).await.map_err(msg)?
}

#[tauri::command]
pub async fn mail_action(app: tauri::AppHandle, ids: Vec<Id>, action: String) -> Res<Vec<crate::mail::Moved>> {
    crate::mail::action(&app, &ids, &action).await
}

/// Moves emails back to the folders they were in (Undo of a move).
#[tauri::command]
pub async fn mail_move_back(app: tauri::AppHandle, moved: Vec<crate::mail::Moved>) -> Res<()> {
    crate::mail::move_back(&app, &moved).await
}

#[tauri::command]
pub async fn mail_send(app: tauri::AppHandle, draft: crate::mail::DraftIn) -> Res<String> {
    off_ui(app, move |app| crate::mail::queue(app, &draft)).await
}

/// Keeps an email being written in Drafts (a new draft without `id`); returns its ID.
#[tauri::command]
pub async fn mail_draft_save(app: tauri::AppHandle, id: Option<Id>, draft: crate::mail::DraftIn) -> Res<Id> {
    off_ui(app, move |app| crate::mail::save_draft(app, id.as_ref(), &draft)).await
}

/// The composer's copy of a draft kept on this PC; none for any other email.
#[tauri::command]
pub async fn mail_draft_open(app: tauri::AppHandle, id: Id) -> Res<Option<String>> {
    off_ui(app, move |app| crate::mail::open_draft(app, &id)).await
}

/// Removes a draft kept on this PC.
#[tauri::command]
pub async fn mail_draft_delete(app: tauri::AppHandle, id: Id) -> Res<()> {
    off_ui(app, move |app| crate::mail::delete_draft(app, &id)).await
}

/// Takes a message out of the outbox; returns its draft for the composer.
#[tauri::command]
pub async fn mail_unsend(app: tauri::AppHandle, id: String) -> Res<Option<String>> {
    off_ui(app, move |app| {
        crate::mail::forget_send_error(&id);
        let draft = sync::with_store(app, |s| s.unqueue_mail(&id))?.map(|o| o.draft);
        if draft.is_some() {
            // Not sent: nothing to wait for.
            crate::people::done(app, &id)?;
        }
        Ok(draft)
    })
    .await
}

/// A message waiting in the outbox, with why its last try failed.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OutboxItem {
    #[serde(flatten)]
    outgoing: timestack_store::Outgoing,
    /// Why the last try failed; none before a try or after one that worked.
    error: Option<String>,
}

/// Everything waiting to be sent, soonest first.
#[tauri::command]
pub async fn mail_outbox(app: tauri::AppHandle) -> Res<Vec<OutboxItem>> {
    with_state(app, |state| {
        let list = store(state)?.outbox().map_err(msg)?;
        Ok(list.into_iter().map(|o| OutboxItem { error: crate::mail::send_error(&o.id), outgoing: o }).collect())
    })
    .await
}

/// Sends a waiting message now instead of at its time; false when it already went.
#[tauri::command]
pub async fn mail_send_now(app: tauri::AppHandle, id: String) -> Res<bool> {
    off_ui(app, move |app| crate::mail::send_now(app, &id)).await
}

/// Saves an attachment to the data folder and opens it. Reading a large email and
/// writing its file run off the window's thread; opening the file runs on it.
#[tauri::command]
pub async fn mail_attachment(app: tauri::AppHandle, id: Id, index: usize) -> Res<()> {
    let (path, safe) = off_ui(app.clone(), move |app| save_attachment(app, &id, index)).await?;
    // A file that runs code is shown in its folder, never started by a click in an email.
    if runs_code(&safe) {
        on_ui(&app, move || tauri_plugin_opener::reveal_item_in_dir(&path)).await?;
        return Err(format!(
            "{safe} can run programs on this PC, so TimeStack shows it in its folder instead of opening it. Open it only if you trust the sender."
        ));
    }
    on_ui(&app, move || tauri_plugin_opener::open_path(path.display().to_string(), None::<&str>)).await
}

/// Writes an attachment to the data folder; returns its path and safe file name.
fn save_attachment(app: &tauri::AppHandle, id: &Id, index: usize) -> Res<(std::path::PathBuf, String)> {
    let state = app.state::<AppState>();
    let (m, raw) = sync::with_store(app, |s| Ok((s.message(id)?, s.message_raw(id)?)))?;
    let m = m.ok_or_else(|| "That email is gone.".to_owned())?;
    let raw = raw.ok_or_else(|| "The file is not kept on this PC; it is older than the offline mail setting.".to_owned())?;
    let (name, bytes) = if m.protection == timestack_core::mail::Protection::Encrypted {
        crate::secure::attachment(app, &m, &raw, index)?
    } else {
        let a = m.attachments.iter().find(|a| a.index == index).ok_or_else(|| "That attachment is gone.".to_owned())?;
        let bytes = timestack_mail::parse::attachment(&raw, index).ok_or_else(|| "The file could not be read.".to_owned())?;
        (a.name.clone(), bytes)
    };
    let safe: String =
        name.chars().map(|c| if c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | ' ') { c } else { '_' }).collect();
    let dir = state.data_dir.join("attachments").join(id.as_str());
    std::fs::create_dir_all(&dir).map_err(msg)?;
    let path = dir.join(safe.trim_start_matches('.'));
    std::fs::write(&path, bytes).map_err(msg)?;
    // Marked as downloaded from the internet, as a browser does, so SmartScreen and Office's
    // Protected View check it; the file stays usable if the mark cannot be written.
    #[cfg(windows)]
    let _ = std::fs::write(format!("{}:Zone.Identifier", path.display()), "[ZoneTransfer]\r\nZoneId=3\r\n");
    Ok((path, safe))
}

/// Whether a file name's type runs code or changes the system when opened: programs,
/// scripts, installers, shortcuts, disk images and the like.
fn runs_code(name: &str) -> bool {
    const TYPES: [&str; 4] = [
        "exe com scr pif bat cmd ps1 psm1 psd1 vbs vbe js jse wsf wsh hta",
        "msi msp mst msix msixbundle appx appxbundle appinstaller application",
        "lnk url website reg cpl inf scf jar gadget chm iso img vhd vhdx xll",
        "settingcontent-ms library-ms search-ms diagcab msc sys dll ocx",
    ];
    let lower = name.trim_end_matches(['.', ' ']).to_lowercase();
    lower.rsplit_once('.').is_some_and(|(_, ext)| TYPES.iter().flat_map(|l| l.split_whitespace()).any(|t| t == ext))
}

/// Makes a task from an email, for today.
#[tauri::command]
pub async fn mail_to_task(app: tauri::AppHandle, id: Id) -> Res<Item> {
    with_state(app, move |state| mail_to_task_now(state, &id)).await
}

fn mail_to_task_now(state: &tauri::State<'_, AppState>, id: &Id) -> Res<Item> {
    let mut s = store(state)?;
    let mut m = s.message(id).map_err(msg)?.ok_or_else(|| "That email is gone.".to_owned())?;
    let accounts = s.accounts().map_err(msg)?;
    let space = accounts.iter().find(|a| a.id == m.account).and_then(|a| a.space.clone());
    let mut it = Item::new(
        Id::generate().map_err(msg)?,
        format!("Reply: {}", m.subject),
        CalendarId::local(),
        jiff::ZonedDateTime::now().date(),
    );
    it.kind = timestack_core::ItemKind::Task;
    it.icon = timestack_core::Icon::Task;
    it.space = space;
    it.from_email = true;
    it.notes = format!("From {} <{}>: {}", m.from.label(), m.from.address, m.snippet);
    let it = s.put_item(&it).map_err(msg)?;
    m.tasked = true;
    s.update_message(&m).map_err(msg)?;
    Ok(it)
}

/// The folders of a mail account: path and role.
#[tauri::command]
pub async fn mail_folders(app: tauri::AppHandle, account: Id) -> Res<Vec<(String, String)>> {
    off_ui(app, move |app| {
        let a = sync::with_store(app, |s| s.accounts())?
            .into_iter()
            .find(|a| a.id == account)
            .ok_or_else(|| "No such account.".to_owned())?;
        Ok(crate::mail::folders(app, &a))
    })
    .await
}

/// Opens a link from an email in the browser or mail app: http, https and mailto only.
#[tauri::command]
pub fn open_url(url: String) -> Res<()> {
    let ok = url.starts_with("https://") || url.starts_with("http://") || url.starts_with("mailto:");
    if !ok || url.chars().any(char::is_control) {
        return Err("Only web and mail links open from TimeStack.".to_owned());
    }
    tauri_plugin_opener::open_url(url, None::<&str>).map_err(msg)
}

/// Answers an invitation: `yes`, `maybe` or `no`.
#[tauri::command]
pub async fn mail_invite(app: tauri::AppHandle, id: Id, answer: String) -> Res<Option<Item>> {
    off_ui(app, move |app| crate::mail::answer_invite(app, &id, &answer)).await
}

#[tauri::command]
pub async fn mail_unsubscribe(app: tauri::AppHandle, id: Id) -> Res<String> {
    crate::mail::unsubscribe(&app, &id).await
}

/// Automatic replies on Gmail and Outlook mailboxes; returns the problems.
#[tauri::command]
pub async fn mail_auto_reply(
    app: tauri::AppHandle,
    on: bool,
    from: String,
    to: String,
    message: String,
    accounts: Vec<String>,
) -> Res<Vec<String>> {
    Ok(crate::mail::set_auto_reply(&app, on, &from, &to, &message, &accounts).await)
}

// ------------------------------------------------------------ live sync, holds, export (24, 25)

/// Makes the "TimeStack · Space" calendar at a Google or Microsoft account; returns its ID.
#[tauri::command]
pub async fn mirror_calendar(app: tauri::AppHandle, account: Id, name: String) -> Res<String> {
    let a = sync::with_store(&app, |s| s.accounts())?
        .into_iter()
        .find(|a| a.id == account)
        .ok_or_else(|| "No such account.".to_owned())?;
    crate::mirror::create_calendar(&app, &a, &name).await
}

/// Brings live sync and busy holds up to date now; returns the problems.
#[tauri::command]
pub async fn mirror_now(app: tauri::AppHandle) -> Res<Vec<String>> {
    Ok(crate::mirror::run(&app).await)
}

/// Saves a space's events (or all) as an .ics file in Downloads and shows it.
#[tauri::command]
pub async fn export_ics(app: tauri::AppHandle, space: Option<String>) -> Res<String> {
    let path = off_ui(app.clone(), move |app| crate::mirror::export(app, space.as_deref())).await?;
    let shown = path.clone();
    let _ = on_ui(&app, move || tauri_plugin_opener::reveal_item_in_dir(&shown)).await;
    Ok(path.display().to_string())
}

// ------------------------------------------------------------ task imports (21)

/// How many tasks an import added, and how many were there already.
#[derive(serde::Serialize)]
pub struct Imported {
    added: usize,
    skipped: usize,
}

/// Imports open tasks from Google Tasks or Microsoft To Do (with an
/// account) or Todoist (with an API token, not kept) into a space.
#[tauri::command]
pub async fn import_tasks(
    app: tauri::AppHandle,
    account: Option<Id>,
    token: Option<String>,
    space: Option<SpaceId>,
) -> Res<Imported> {
    use timestack_calendar::tasks::{self, Source};
    let (source, token) = match (&account, token) {
        (Some(id), _) => {
            let a = sync::with_store(&app, |s| s.accounts())?
                .into_iter()
                .find(|a| &a.id == id)
                .ok_or_else(|| "No such account.".to_owned())?;
            let source = match a.kind {
                AccountKind::Google => Source::Google,
                AccountKind::Microsoft => Source::Microsoft,
                _ => return Err("Tasks come from Google, Microsoft or Todoist.".to_owned()),
            };
            (source, crate::providers::access_token(&app, &a).await?)
        }
        (None, Some(t)) if !t.trim().is_empty() => (Source::Todoist, t.trim().to_owned()),
        _ => return Err("Paste your Todoist API token.".to_owned()),
    };
    let found = tasks::fetch_with(crate::net::api(&app), source, &token, &crate::providers::tasks_base(source)).await.map_err(
        |e| match e {
            timestack_calendar::CalendarError::Auth if source == Source::Todoist => {
                "Todoist did not accept that token.".to_owned()
            }
            timestack_calendar::CalendarError::Auth => "The account needs to be signed in again to read its tasks.".to_owned(),
            e => e.to_string(),
        },
    )?;
    let today = jiff::ZonedDateTime::now().date();
    let (mut added, mut skipped) = (0, 0);
    let linked = account.as_ref().filter(|_| source != Source::Todoist);
    for t in &found {
        if sync::with_store(&app, |s| s.item(&crate::task_sync::item_id(t)))?.is_some() {
            skipped += 1;
            continue;
        }
        let it = crate::task_sync::new_item(t, space.clone(), linked, today);
        sync::with_store(&app, |s| s.put_item(&it))?;
        added += 1;
    }
    // Google and Microsoft tasks stay in step from now on.
    if let Some(id) = linked {
        crate::task_sync::start(&app, id, space, &found)?;
    }
    Ok(Imported { added, skipped })
}

/// Accounts whose tasks are kept in step with Google Tasks or Microsoft To Do.
#[tauri::command]
pub async fn task_sync_accounts(app: tauri::AppHandle) -> Res<Vec<Id>> {
    off_ui(app, crate::task_sync::accounts).await
}

/// Stops keeping an account's tasks in step; they stay here as they are.
#[tauri::command]
pub async fn stop_task_sync(app: tauri::AppHandle, id: Id) -> Res<()> {
    off_ui(app.clone(), move |app| crate::task_sync::stop(app, &id)).await?;
    let _ = app.emit("data-changed", ());
    Ok(())
}

// ------------------------------------------------------------ storage and backup (29)

/// The Backup page: folder, password set, last backup, files.
#[tauri::command]
pub async fn backup_status(app: tauri::AppHandle) -> Res<crate::backup::Status> {
    off_ui(app, |app| Ok(crate::backup::status(app))).await
}

/// Makes a backup now; returns its path.
#[tauri::command]
pub async fn backup_now(app: tauri::AppHandle) -> Res<String> {
    off_ui(app, |app| crate::backup::run(app).map(|p| p.display().to_string())).await
}

/// Sets (or, when empty, clears) the backup password.
#[tauri::command]
pub async fn backup_password(app: tauri::AppHandle, password: String) -> Res<()> {
    let password = zeroize::Zeroizing::new(password);
    off_ui(app, move |app| crate::backup::set_password(app, &password)).await
}

/// Restores a backup file.
#[tauri::command]
pub async fn backup_restore(app: tauri::AppHandle, path: String, password: String) -> Res<timestack_store::backup::Restored> {
    let password = zeroize::Zeroizing::new(password);
    off_ui(app, move |app| crate::backup::restore(app, std::path::Path::new(&path), &password)).await
}

/// Emails kept on this PC, and the bytes of their bodies.
#[tauri::command]
pub async fn mail_storage(app: tauri::AppHandle) -> Res<(u64, u64)> {
    with_state(app, |state| store(state)?.mail_size().map_err(msg)).await
}

/// Removes the bodies of mail older than the offline period now.
#[tauri::command]
pub async fn mail_free_space(app: tauri::AppHandle) -> Res<usize> {
    off_ui(app, crate::mail::free_space).await
}

/// What downloading the older email of an offline period would take, for each mailbox.
#[tauri::command]
pub async fn mail_older_count(app: tauri::AppHandle, period: String) -> Res<Vec<crate::older::Cost>> {
    crate::older::costs(&app, &period).await
}

/// Starts downloading the older email of these mailboxes, for the offline period saved now.
#[tauri::command]
pub async fn mail_older_start(app: tauri::AppHandle, accounts: Vec<Id>, period: String) -> Res<()> {
    off_ui(app, move |app| crate::older::start(app, &accounts, &period)).await
}

/// Stops downloading a mailbox's older email; what is here stays.
#[tauri::command]
pub async fn mail_older_stop(app: tauri::AppHandle, account: Id) -> Res<()> {
    off_ui(app, move |app| crate::older::stop(app, &account)).await
}

/// How far the downloads of older email are.
#[tauri::command]
pub async fn mail_older_status(app: tauri::AppHandle) -> Res<Vec<crate::older::Status>> {
    off_ui(app, crate::older::status).await
}

/// Imports .eml and mbox files (name, base64 content) into a mailbox's Archive.
#[tauri::command]
pub async fn import_mail(app: tauri::AppHandle, account: Id, files: Vec<(String, String)>) -> Res<(usize, usize)> {
    off_ui(app, move |app| {
        let mut raws = Vec::new();
        for (name, b64) in files {
            let data = timestack_mail::b64::decode(&b64).ok_or_else(|| format!("{name} could not be read."))?;
            raws.extend(crate::mail::messages_in(&name, data));
        }
        crate::mail::import_raw(app, &account, raws)
    })
    .await
}

/// Imports a Thunderbird Local Folders file into a mailbox's Archive.
#[tauri::command]
pub async fn import_mail_path(app: tauri::AppHandle, account: Id, path: String) -> Res<(usize, usize)> {
    off_ui(app, move |app| {
        let known = crate::mail::thunderbird().into_iter().flat_map(|p| p.folders).any(|(_, p, _)| p == path);
        if !known {
            return Err("That file is not a Thunderbird folder.".to_owned());
        }
        let data = std::fs::read(&path).map_err(|e| e.to_string())?;
        crate::mail::import_raw(app, &account, crate::mail::messages_in(&path, data))
    })
    .await
}

/// Thunderbird profiles on this PC, with their accounts and local folders.
#[tauri::command]
pub async fn thunderbird_scan(app: tauri::AppHandle) -> Res<Vec<crate::mail::TbProfile>> {
    off_ui(app, |_| Ok(crate::mail::thunderbird())).await
}

// ------------------------------------------------------------ updates (30)

/// Whether this build updates, its version, and a release waiting.
#[tauri::command]
pub async fn update_status(app: tauri::AppHandle) -> Res<crate::update::Status> {
    with_state(app, |state| Ok(crate::update::status(&*store(state)?))).await
}

/// Looks for a newer release now.
#[tauri::command]
pub async fn update_check(app: tauri::AppHandle) -> Res<Option<crate::update::Offer>> {
    use tauri::Manager;
    let state = app.state::<AppState>();
    crate::update::check(&state.store, None).await
}

/// Installs the newer release, then starts it and quits this one.
#[tauri::command]
pub async fn update_install(app: tauri::AppHandle) -> Res<String> {
    let v = crate::update::install(None).await?;
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(800)).await;
        crate::update::relaunch(&handle);
    });
    Ok(v.to_string())
}

// ------------------------------------------------------------ AI (31)

/// Saves (or, when empty, removes) an AI provider's key.
#[tauri::command]
pub async fn ai_key(app: tauri::AppHandle, provider: String, key: String) -> Res<()> {
    let key = zeroize::Zeroizing::new(key);
    with_state(app, move |state| {
        let name = crate::ai::key_name(&provider);
        if key.trim().is_empty() { state.secrets.delete(&name) } else { state.secrets.set(&name, key.trim()) }
            .map_err(|e| e.to_string())
    })
    .await
}

/// Whether a provider has a key set.
#[tauri::command]
pub async fn ai_has_key(app: tauri::AppHandle, provider: String) -> Res<bool> {
    with_state(app, move |state| Ok(state.secrets.get(&crate::ai::key_name(&provider)).ok().flatten().is_some())).await
}

/// Check connection; returns the model's name.
#[tauri::command]
pub async fn ai_check(app: tauri::AppHandle) -> Res<String> {
    crate::ai::check(&app).await
}

/// What a request would send.
#[tauri::command]
pub async fn ai_preview(
    app: tauri::AppHandle,
    kind: String,
    id: Option<Id>,
    draft: Option<crate::ai::Draft>,
    note: Option<String>,
) -> Res<String> {
    off_ui(app, move |app| crate::ai::preview(app, &kind, id.as_ref(), draft.as_ref(), note.as_deref().unwrap_or_default())).await
}

/// A summary, a reply draft, or dates found, for an email.
#[tauri::command]
pub async fn ai_email(app: tauri::AppHandle, kind: String, id: Id, note: Option<String>) -> Res<serde_json::Value> {
    crate::ai::on_email(&app, &kind, &id, note.as_deref().unwrap_or_default()).await
}

/// Reply ideas, a reply offering free times, quick add in plain words,
/// unread email sorted by need, a question about one's email, a day plan,
/// event preparation or the weekly review (`crate::ai_assist::gather`).
#[tauri::command]
pub async fn ai_do(app: tauri::AppHandle, kind: String, id: Option<Id>, note: Option<String>) -> Res<serde_json::Value> {
    crate::ai_assist::run(&app, &kind, id.as_ref(), note.as_deref().unwrap_or_default()).await
}

/// An answer about one's plans, or the brief when the question is empty.
#[tauri::command]
pub async fn ai_plans(app: tauri::AppHandle, question: String) -> Res<String> {
    crate::ai::plans(&app, &question).await
}

/// Write with AI (`write`) or a suggestion while writing (`suggest`), for a draft.
#[tauri::command]
pub async fn ai_draft(app: tauri::AppHandle, kind: String, draft: crate::ai::Draft) -> Res<String> {
    crate::ai::on_draft(&app, &kind, &draft).await
}

/// The program's path, for the MCP client configuration.
#[tauri::command]
pub fn program_path() -> Res<String> {
    std::env::current_exe().map(|p| p.display().to_string()).map_err(|e| e.to_string())
}

// ------------------------------------------------------------ settings file (29)

/// Writes the settings file to Downloads, shows it, and returns its path.
#[tauri::command]
pub async fn export_settings(app: tauri::AppHandle) -> Res<String> {
    let path = off_ui(app.clone(), crate::settings_io::export).await?;
    let shown = path.clone();
    let _ = on_ui(&app, move || tauri_plugin_opener::reveal_item_in_dir(&shown)).await;
    Ok(path.display().to_string())
}

/// Puts a settings file's settings and spaces in place; this PC's own stay.
#[tauri::command]
pub async fn import_settings(app: tauri::AppHandle, text: String) -> Res<crate::settings_io::Imported> {
    let (imported, key) = off_ui(app.clone(), move |app| crate::settings_io::import(app, &text)).await?;
    if let Some(key) = key {
        let handle = app.clone();
        on_ui(&app, move || {
            if let Some(problem) = app::register_shortcut(&handle, &key) {
                tracing::warn!("quick add shortcut: {problem}");
            }
            Ok::<(), String>(())
        })
        .await?;
    }
    Ok(imported)
}

#[cfg(test)]
mod tests {
    use super::runs_code;

    #[test]
    fn programs_in_attachments_are_not_opened() {
        for name in
            ["invoice.pdf.exe", "setup.MSI", "run.js", "notes.hta", "link.lnk", "x.ps1", "disk.iso", "a.exe. ", "page.url"]
        {
            assert!(runs_code(name), "{name}");
        }
        for name in ["report.pdf", "q4.xlsx", "photo.jpg", "notes.txt", "archive.zip", "noextension"] {
            assert!(!runs_code(name), "{name}");
        }
    }
}

// ------------------------------------------------------------ contacts (docs/features/38-contacts.md)

/// Everyone in Contacts.
#[tauri::command]
pub async fn people_list(app: tauri::AppHandle) -> Res<Vec<timestack_core::Person>> {
    with_state(app, |state| store(state)?.people().map_err(msg)).await
}

/// Adds or changes a person.
#[tauri::command]
pub async fn person_save(app: tauri::AppHandle, person: timestack_core::Person) -> Res<timestack_core::Person> {
    off_ui(app, move |app| crate::people::save(app, person)).await
}

/// Deletes a person.
#[tauri::command]
pub async fn person_delete(app: tauri::AppHandle, id: Id) -> Res<()> {
    with_state(app, move |state| store(state)?.delete_person(&id).map_err(msg)).await
}

/// Reads a vCard file's text; returns how many were added and updated.
#[tauri::command]
pub async fn people_import(app: tauri::AppHandle, text: String) -> Res<(usize, usize)> {
    off_ui(app, move |app| crate::people::import(app, &text)).await
}

/// Writes Contacts to a vCard file in Downloads; returns its path.
#[tauri::command]
pub async fn people_export(app: tauri::AppHandle) -> Res<String> {
    off_ui(app, |app| crate::people::export(app).map(|p| p.display().to_string())).await
}

/// People for an address being typed.
#[tauri::command]
pub async fn people_suggest(app: tauri::AppHandle, query: String) -> Res<Vec<crate::people::Suggestion>> {
    off_ui(app, move |app| crate::people::suggest(app, &query, 8)).await
}

/// Emails waiting for a reply (docs/features/39-follow-ups.md).
#[tauri::command]
pub async fn follow_ups(app: tauri::AppHandle) -> Res<Vec<timestack_core::followup::FollowUp>> {
    off_ui(app, crate::people::list).await
}

/// Puts a follow-up away.
#[tauri::command]
pub async fn follow_up_done(app: tauri::AppHandle, id: String) -> Res<()> {
    off_ui(app, move |app| crate::people::done(app, &id)).await
}

// ------------------------------------------------------------ encryption (docs/features/43-encrypted-email.md)

/// Your OpenPGP keys (never the private part).
#[tauri::command]
pub async fn pgp_keys(app: tauri::AppHandle) -> Res<Vec<crate::secure::KeyView>> {
    off_ui(app, crate::secure::keys).await
}

/// Makes a key for one of your addresses.
#[tauri::command]
pub async fn pgp_create(app: tauri::AppHandle, address: String, name: String) -> Res<crate::secure::KeyView> {
    off_ui(app, move |app| crate::secure::create(app, &address, &name)).await
}

/// Adds a private key made elsewhere.
#[tauri::command]
pub async fn pgp_import(app: tauri::AppHandle, armored: String, passphrase: String) -> Res<crate::secure::KeyView> {
    let armored = zeroize::Zeroizing::new(armored);
    let passphrase = zeroize::Zeroizing::new(passphrase);
    off_ui(app, move |app| crate::secure::import(app, &armored, &passphrase)).await
}

/// Writes your private key, locked with a passphrase, to Downloads; returns its path.
#[tauri::command]
pub async fn pgp_export(app: tauri::AppHandle, id: String, passphrase: String) -> Res<String> {
    let passphrase = zeroize::Zeroizing::new(passphrase);
    off_ui(app, move |app| crate::secure::export(app, &id, &passphrase).map(|p| p.display().to_string())).await
}

/// Deletes one of your keys.
#[tauri::command]
pub async fn pgp_delete(app: tauri::AppHandle, id: String) -> Res<()> {
    off_ui(app, move |app| crate::secure::delete(app, &id)).await
}

/// What a public key says about itself.
#[tauri::command]
pub async fn pgp_key_info(app: tauri::AppHandle, armored: String) -> Res<timestack_mail::pgp::KeyInfo> {
    off_ui(app, move |_| crate::secure::key_info(&armored)).await
}

/// Whether each address has a key, and whether the sender has one.
#[tauri::command]
pub async fn pgp_recipients(
    app: tauri::AppHandle,
    sender: String,
    addresses: Vec<String>,
) -> Res<(bool, Vec<(String, crate::secure::KeySource)>)> {
    off_ui(app, move |app| Ok((crate::secure::has_own_key(app, &sender), crate::secure::recipients(app, &addresses)))).await
}

/// The key an address sent along in its email (Autocrypt), armored.
#[tauri::command]
pub async fn pgp_autocrypt_key(app: tauri::AppHandle, address: String) -> Res<Option<String>> {
    off_ui(app, move |app| Ok(crate::secure::autocrypt_key(app, &address))).await
}
