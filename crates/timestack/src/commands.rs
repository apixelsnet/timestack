//! Commands the window calls. Each one is small and works on the database;
//! the page draws.
//!
//! Feature doc: docs/features/03-window-shell.md

use std::sync::MutexGuard;

use jiff::civil::Date;
use serde::Serialize;
use tauri::Manager;
use timestack_calendar::{caldav, feed, ics, map};
use timestack_core::quickadd::{self, QuickAdd};
use timestack_core::settings::AgentSettings;
use timestack_core::{Account, AccountKind, Calendar, CalendarId, Countdown, Habit, Id, Item, Space, SpaceId};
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
    accounts: Vec<Account>,
    providers: serde_json::Value,
    db_bytes: i64,
}

#[tauri::command]
pub fn bootstrap(state: tauri::State<'_, AppState>) -> Res<Bootstrap> {
    let s = store(&state)?;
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
        accounts: s.accounts().map_err(msg)?,
        providers: crate::providers::available(),
        db_bytes: s.size_bytes().unwrap_or(0),
    })
}

/// The page has drawn: show the window without a white flash.
#[tauri::command]
pub fn ready(window: tauri::WebviewWindow) {
    let _ = window.show();
    let _ = window.set_focus();
}

#[tauri::command]
pub fn items_between(state: tauri::State<'_, AppState>, from: Date, to: Date) -> Res<Vec<Item>> {
    store(&state)?.items_between(from, to).map_err(msg)
}

#[tauri::command]
pub fn open_tasks(state: tauri::State<'_, AppState>) -> Res<Vec<Item>> {
    store(&state)?.open_tasks().map_err(msg)
}

/// Saves an item; a CalDAV event also goes to its server.
#[tauri::command]
pub async fn save_item(app: tauri::AppHandle, item: Item) -> Res<Item> {
    let saved = sync::with_store(&app, |s| s.put_item(&item))?;
    let pushed =
        sync::push(&app, &saved).await.map_err(|e| format!("Saved on this PC, but the server did not take the change: {e}"))?;
    Ok(pushed.unwrap_or(saved))
}

/// Deletes an item, or one time of a repeating item; a CalDAV event also on its server.
#[tauri::command]
pub async fn delete_item(app: tauri::AppHandle, id: Id) -> Res<()> {
    let item = sync::with_store(&app, |s| s.item(&id))?;
    sync::with_store(&app, |s| s.delete_item(&id))?;
    if let Some(it) = item {
        sync::push_delete(&app, &it).await.map_err(|e| format!("Deleted on this PC, but the server did not take it: {e}"))?;
    }
    Ok(())
}

#[tauri::command]
pub fn search_items(state: tauri::State<'_, AppState>, query: String) -> Res<Vec<Item>> {
    store(&state)?.search(&query, 50).map_err(msg)
}

#[tauri::command]
pub fn parse_quick(state: tauri::State<'_, AppState>, text: String) -> QuickAdd {
    quickadd::parse(&text, jiff::ZonedDateTime::now().date(), state.agent_settings().ev_len)
}

#[tauri::command]
pub fn quick_add(state: tauri::State<'_, AppState>, text: String, space: Option<SpaceId>) -> Res<Item> {
    let q = quickadd::parse(&text, jiff::ZonedDateTime::now().date(), state.agent_settings().ev_len);
    let mut s = store(&state)?;
    let spaces = s.spaces().map_err(msg)?;
    let item = quick::item_from(&q, Id::generate().map_err(msg)?, &spaces, space.as_ref());
    s.put_item(&item).map_err(msg)
}

#[tauri::command]
pub fn new_id() -> Res<Id> {
    Id::generate().map_err(msg)
}

#[tauri::command]
pub fn save_space(state: tauri::State<'_, AppState>, space: Space) -> Res<()> {
    if space.name.trim().is_empty() {
        return Err("A space needs a name.".to_owned());
    }
    if space.schedule.0.iter().flatten().any(|r| !r.is_valid()) {
        return Err("Each day's hours must start before they end.".to_owned());
    }
    store(&state)?.put_space(&space).map_err(msg)
}

#[tauri::command]
pub fn delete_space(state: tauri::State<'_, AppState>, id: SpaceId) -> Res<()> {
    store(&state)?.delete_space(&id).map_err(msg)
}

#[tauri::command]
pub fn reorder_spaces(state: tauri::State<'_, AppState>, ids: Vec<SpaceId>) -> Res<()> {
    store(&state)?.reorder_spaces(&ids).map_err(msg)
}

#[tauri::command]
pub fn save_calendar(state: tauri::State<'_, AppState>, calendar: Calendar) -> Res<()> {
    store(&state)?.put_calendar(&calendar).map_err(msg)
}

#[tauri::command]
pub fn save_settings(app: tauri::AppHandle, state: tauri::State<'_, AppState>, settings: serde_json::Value) -> Res<()> {
    if !settings.is_object() {
        return Err("Settings must be an object.".to_owned());
    }
    let before = state.agent_settings();
    store(&state)?.put_settings(&settings).map_err(msg)?;
    let after = AgentSettings::from_json(&settings);
    app::sync_autostart(&app, after.autostart);
    if before.global_key != after.global_key
        && let Some(problem) = app::register_shortcut(&app, &after.global_key)
    {
        return Err(problem);
    }
    Ok(())
}

#[tauri::command]
pub fn reset_settings(app: tauri::AppHandle, state: tauri::State<'_, AppState>) -> Res<()> {
    store(&state)?.reset_settings().map_err(msg)?;
    app::sync_autostart(&app, AgentSettings::default().autostart);
    Ok(())
}

#[tauri::command]
pub fn save_habit(state: tauri::State<'_, AppState>, habit: Habit) -> Res<()> {
    store(&state)?.put_habit(&habit).map_err(msg)
}

#[tauri::command]
pub fn delete_habit(state: tauri::State<'_, AppState>, id: Id) -> Res<()> {
    store(&state)?.delete_habit(&id).map_err(msg)
}

#[tauri::command]
pub fn save_countdown(state: tauri::State<'_, AppState>, countdown: Countdown) -> Res<()> {
    store(&state)?.put_countdown(&countdown).map_err(msg)
}

#[tauri::command]
pub fn delete_countdown(state: tauri::State<'_, AppState>, id: Id) -> Res<()> {
    store(&state)?.delete_countdown(&id).map_err(msg)
}

/// Pages TimeStack links to; anything else is refused.
const LINKS: [&str; 2] = ["https://github.com/apixelsnet/timestack", "https://buymeacoffee.com/pixelsthecoder"];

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
pub fn accounts(state: tauri::State<'_, AppState>) -> Res<Vec<Account>> {
    store(&state)?.accounts().map_err(msg)
}

fn new_account(kind: AccountKind, name: String, url: String, user: String, space: Option<SpaceId>) -> Res<Account> {
    Ok(Account { id: Id::generate().map_err(msg)?, kind, name, url, user, space, synced: 0, error: None })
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
    let client = caldav::Client::new(user.trim(), &password).map_err(msg)?;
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
pub fn import_ics(state: tauri::State<'_, AppState>, text: String, space: Option<SpaceId>) -> Res<usize> {
    let events = ics::parse(&text);
    if events.is_empty() {
        return Err("No events found in that file.".to_owned());
    }
    let mut items = map::to_local_items(&events, &CalendarId::local(), &jiff::tz::TimeZone::system());
    let mut s = store(&state)?;
    for it in &mut items {
        it.space.clone_from(&space);
        s.put_item(it).map_err(msg)?;
    }
    Ok(items.len())
}

#[tauri::command]
pub fn remove_account(state: tauri::State<'_, AppState>, id: Id) -> Res<()> {
    let mut s = store(&state)?;
    if let Some(a) = s.accounts().map_err(msg)?.into_iter().find(|a| a.id == id) {
        state.secrets.delete(&a.secret_key()).map_err(msg)?;
    }
    s.delete_account(&id).map_err(msg)
}

/// Syncs every account now; returns the problems, if any.
#[tauri::command]
pub async fn sync_now(app: tauri::AppHandle) -> Res<Vec<String>> {
    Ok(sync::sync_all(&app).await)
}

/// Signs in to Google or Microsoft in the browser and syncs the new account.
#[tauri::command]
pub async fn sign_in(app: tauri::AppHandle, provider: String, space: Option<SpaceId>) -> Res<Account> {
    let kind = match provider.as_str() {
        "google" => AccountKind::Google,
        "microsoft" => AccountKind::Microsoft,
        _ => return Err("Unknown provider.".to_owned()),
    };
    let account = crate::providers::sign_in(&app, kind, space).await?;
    sync::sync_account(&app, account.clone()).await?;
    Ok(account)
}

/// Shows a sample reminder the way Windows will.
#[tauri::command]
pub fn test_reminder(app: tauri::AppHandle) {
    crate::reminders::test(&app);
}
