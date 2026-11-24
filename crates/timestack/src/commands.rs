//! Commands the window calls. Each one is small and works on the database;
//! the page draws.
//!
//! Feature doc: docs/features/03-window-shell.md

use std::sync::MutexGuard;

use jiff::civil::Date;
use serde::Serialize;
use timestack_core::quickadd::{self, QuickAdd};
use timestack_core::settings::AgentSettings;
use timestack_core::{Calendar, Countdown, Habit, Id, Item, Space, SpaceId};
use timestack_store::Store;

use crate::app::{self, AppState};
use crate::quick;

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

#[tauri::command]
pub fn save_item(state: tauri::State<'_, AppState>, item: Item) -> Res<Item> {
    store(&state)?.put_item(&item).map_err(msg)
}

#[tauri::command]
pub fn delete_item(state: tauri::State<'_, AppState>, id: Id) -> Res<()> {
    store(&state)?.delete_item(&id).map_err(msg)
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
    store(&state)?.put_settings(&settings).map_err(msg)?;
    app::sync_autostart(&app, AgentSettings::from_json(&settings).autostart);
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
