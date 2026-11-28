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
use timestack_core::{
    Account, AccountKind, Calendar, CalendarId, Countdown, DoneTask, FocusSession, Habit, Id, Item, Space, SpaceId,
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
    accounts: Vec<Account>,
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
        focus: s.focus_sessions().map_err(msg)?,
        accounts: s.accounts().map_err(msg)?,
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
pub async fn save_item(app: tauri::AppHandle, mut item: Item) -> Res<Item> {
    if item.calendar.as_str() == timestack_store::BIRTHDAYS {
        return Err("Birthdays come from Contacts; change the person's birthday there.".to_owned());
    }
    // Join opens the link in the browser: only an https link is kept.
    item.meeting = timestack_core::meeting::checked(&item.meeting).unwrap_or_default();
    item.travel = item.travel.filter(|t| *t > 0).map(|t| t.min(600));
    let saved = sync::with_store(&app, |s| s.put_item(&item))?;
    let pushed =
        sync::push(&app, &saved).await.map_err(|e| format!("Saved on this PC, but the server did not take the change: {e}"))?;
    Ok(pushed.unwrap_or(saved))
}

/// Deletes an item, or one time of a repeating item; a CalDAV event also on its server.
#[tauri::command]
pub async fn delete_item(app: tauri::AppHandle, id: Id) -> Res<()> {
    if id.as_str().starts_with("birthday:") {
        return Err("Birthdays come from Contacts; change the person's birthday there.".to_owned());
    }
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
    if before.jumplist != after.jumplist {
        app::sync_jumplist(after.jumplist);
    }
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

/// Keeps one run of the focus timer (docs/features/37-progress.md).
#[tauri::command]
pub fn save_focus(state: tauri::State<'_, AppState>, session: FocusSession) -> Res<()> {
    store(&state)?.put_focus(&session).map_err(msg)
}

/// Every checked-off task, for records, milestones and the mosaic.
#[tauri::command]
pub fn done_tasks(state: tauri::State<'_, AppState>) -> Res<Vec<DoneTask>> {
    store(&state)?.done_tasks().map_err(msg)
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
const LINKS: [&str; 3] = [
    "https://github.com/apixelsnet/timestack",
    "https://buymeacoffee.com/pixelsthecoder",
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
pub fn accounts(state: tauri::State<'_, AppState>) -> Res<Vec<Account>> {
    store(&state)?.accounts().map_err(msg)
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

/// Shows a sample reminder the way Windows will.
#[tauri::command]
pub fn test_reminder(app: tauri::AppHandle) {
    crate::reminders::test(&app);
}

// ------------------------------------------------------------ mail (docs/features/14-19)

/// Sets the other addresses a mailbox sends from, from a typed or pasted
/// list (one per line, or separated by commas).
#[tauri::command]
pub fn set_aliases(app: tauri::AppHandle, id: Id, text: String) -> Res<Account> {
    crate::mail::set_aliases(&app, &id, &text)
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

/// A page of a mail list.
#[tauri::command]
#[allow(clippy::too_many_arguments, reason = "each argument is one filter of the list the window asks for")]
pub fn mail_list(
    state: tauri::State<'_, AppState>,
    folder: String,
    accounts: Vec<String>,
    unread: bool,
    starred: bool,
    files: bool,
    query: String,
    offset: u32,
) -> Res<Vec<timestack_core::mail::Message>> {
    let q = timestack_store::MailQuery { folder, accounts, unread, starred, files, query, limit: 200, offset };
    store(&state)?.messages(&q).map_err(msg)
}

/// Unread counts by folder and stack.
#[tauri::command]
pub fn mail_counts(state: tauri::State<'_, AppState>, accounts: Vec<String>) -> Res<std::collections::HashMap<String, i64>> {
    store(&state)?.mail_counts(&accounts).map_err(msg)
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
pub fn mail_body(app: tauri::AppHandle, id: Id) -> Res<MailBody> {
    let (mut html, mut text, m, thread, raw) = sync::with_store(&app, |s| {
        let (html, text) = s.message_body(&id)?.unwrap_or_default();
        let m = s.message(&id)?;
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
        let (h, t, opened) = crate::secure::open(&app, &m, raw.as_deref());
        if m.protection == timestack_core::mail::Protection::Encrypted {
            html = h;
            text = t;
        }
        secure = Some(opened);
    }
    Ok(MailBody { html, text, thread, secure })
}

/// Marks every unread email of a list read (Mark all as read): the same lists and
/// filters as `mail_list`, beyond the page shown. Returns how many.
#[tauri::command]
pub async fn mail_read_all(app: tauri::AppHandle, folder: String, accounts: Vec<String>, query: String) -> Res<usize> {
    let q = timestack_store::MailQuery { folder, accounts, unread: true, query, limit: 10_000, ..Default::default() };
    let ids: Vec<Id> = {
        let state = app.state::<AppState>();
        store(&state)?.messages(&q).map_err(msg)?.into_iter().map(|m| m.id).collect()
    };
    crate::mail::action(&app, &ids, "read").await?;
    Ok(ids.len())
}

#[tauri::command]
pub async fn mail_action(app: tauri::AppHandle, ids: Vec<Id>, action: String) -> Res<()> {
    crate::mail::action(&app, &ids, &action).await
}

#[tauri::command]
pub fn mail_send(app: tauri::AppHandle, draft: crate::mail::DraftIn) -> Res<String> {
    crate::mail::queue(&app, &draft)
}

/// Keeps an email being written in Drafts (a new draft without `id`); returns its ID.
#[tauri::command]
pub fn mail_draft_save(app: tauri::AppHandle, id: Option<Id>, draft: crate::mail::DraftIn) -> Res<Id> {
    crate::mail::save_draft(&app, id.as_ref(), &draft)
}

/// The composer's copy of a draft kept on this PC; none for any other email.
#[tauri::command]
pub fn mail_draft_open(app: tauri::AppHandle, id: Id) -> Res<Option<String>> {
    crate::mail::open_draft(&app, &id)
}

/// Removes a draft kept on this PC.
#[tauri::command]
pub fn mail_draft_delete(app: tauri::AppHandle, id: Id) -> Res<()> {
    crate::mail::delete_draft(&app, &id)
}

/// Takes a message out of the outbox; returns its draft for the composer.
#[tauri::command]
pub fn mail_unsend(app: tauri::AppHandle, id: String) -> Res<Option<String>> {
    crate::mail::forget_send_error(&id);
    let draft = sync::with_store(&app, |s| s.unqueue_mail(&id))?.map(|o| o.draft);
    if draft.is_some() {
        // Not sent: nothing to wait for.
        crate::people::done(&app, &id)?;
    }
    Ok(draft)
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
pub fn mail_outbox(state: tauri::State<'_, AppState>) -> Res<Vec<OutboxItem>> {
    let list = store(&state)?.outbox().map_err(msg)?;
    Ok(list.into_iter().map(|o| OutboxItem { error: crate::mail::send_error(&o.id), outgoing: o }).collect())
}

/// Sends a waiting message now instead of at its time; false when it already went.
#[tauri::command]
pub fn mail_send_now(app: tauri::AppHandle, id: String) -> Res<bool> {
    crate::mail::send_now(&app, &id)
}

/// Saves an attachment to the data folder and opens it.
#[tauri::command]
pub fn mail_attachment(app: tauri::AppHandle, id: Id, index: usize) -> Res<()> {
    let state = app.state::<AppState>();
    let (m, raw) = sync::with_store(&app, |s| Ok((s.message(&id)?, s.message_raw(&id)?)))?;
    let m = m.ok_or_else(|| "That email is gone.".to_owned())?;
    let raw = raw.ok_or_else(|| "The file is not kept on this PC; it is older than the offline mail setting.".to_owned())?;
    let (name, bytes) = if m.protection == timestack_core::mail::Protection::Encrypted {
        crate::secure::attachment(&app, &m, &raw, index)?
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
    // A file that runs code is shown in its folder, never started by a click in an email.
    if runs_code(&safe) {
        tauri_plugin_opener::reveal_item_in_dir(&path).map_err(msg)?;
        return Err(format!(
            "{safe} can run programs on this PC, so TimeStack shows it in its folder instead of opening it. Open it only if you trust the sender."
        ));
    }
    tauri_plugin_opener::open_path(path.display().to_string(), None::<&str>).map_err(msg)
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
pub fn mail_to_task(state: tauri::State<'_, AppState>, id: Id) -> Res<Item> {
    let mut s = store(&state)?;
    let mut m = s.message(&id).map_err(msg)?.ok_or_else(|| "That email is gone.".to_owned())?;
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
pub fn mail_folders(app: tauri::AppHandle, account: Id) -> Res<Vec<(String, String)>> {
    let a = sync::with_store(&app, |s| s.accounts())?
        .into_iter()
        .find(|a| a.id == account)
        .ok_or_else(|| "No such account.".to_owned())?;
    Ok(crate::mail::folders(&app, &a))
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
pub fn mail_invite(app: tauri::AppHandle, id: Id, answer: String) -> Res<Option<Item>> {
    crate::mail::answer_invite(&app, &id, &answer)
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
pub fn export_ics(app: tauri::AppHandle, space: Option<String>) -> Res<String> {
    let path = crate::mirror::export(&app, space.as_deref())?;
    let _ = tauri_plugin_opener::reveal_item_in_dir(&path);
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
    for t in found {
        let id = Id::from_string(timestack_calendar::map::item_id(&CalendarId::local(), &t.uid));
        if sync::with_store(&app, |s| s.item(&id))?.is_some() {
            skipped += 1;
            continue;
        }
        let mut it = Item::new(id, t.title, CalendarId::local(), t.due.unwrap_or(today));
        it.kind = timestack_core::ItemKind::Task;
        it.icon = timestack_core::Icon::Task;
        it.space = space.clone();
        it.notes = t.notes;
        it.estimate = t.estimate;
        sync::with_store(&app, |s| s.put_item(&it))?;
        added += 1;
    }
    Ok(Imported { added, skipped })
}

// ------------------------------------------------------------ storage and backup (29)

/// The Backup page: folder, password set, last backup, files.
#[tauri::command]
pub fn backup_status(app: tauri::AppHandle) -> Res<crate::backup::Status> {
    Ok(crate::backup::status(&app))
}

/// Makes a backup now; returns its path.
#[tauri::command]
pub fn backup_now(app: tauri::AppHandle) -> Res<String> {
    crate::backup::run(&app).map(|p| p.display().to_string())
}

/// Sets (or, when empty, clears) the backup password.
#[tauri::command]
pub fn backup_password(app: tauri::AppHandle, password: String) -> Res<()> {
    crate::backup::set_password(&app, &password)
}

/// Restores a backup file.
#[tauri::command]
pub fn backup_restore(app: tauri::AppHandle, path: String, password: String) -> Res<timestack_store::backup::Restored> {
    crate::backup::restore(&app, std::path::Path::new(&path), &password)
}

/// Emails kept on this PC, and the bytes of their bodies.
#[tauri::command]
pub fn mail_storage(state: tauri::State<'_, AppState>) -> Res<(u64, u64)> {
    store(&state)?.mail_size().map_err(msg)
}

/// Removes the bodies of mail older than the offline period now.
#[tauri::command]
pub fn mail_free_space(app: tauri::AppHandle) -> Res<usize> {
    crate::mail::free_space(&app)
}

/// Imports .eml and mbox files (name, base64 content) into a mailbox's Archive.
#[tauri::command]
pub fn import_mail(app: tauri::AppHandle, account: Id, files: Vec<(String, String)>) -> Res<(usize, usize)> {
    let mut raws = Vec::new();
    for (name, b64) in files {
        let data = timestack_mail::b64::decode(&b64).ok_or_else(|| format!("{name} could not be read."))?;
        raws.extend(crate::mail::messages_in(&name, data));
    }
    crate::mail::import_raw(&app, &account, raws)
}

/// Imports a Thunderbird Local Folders file into a mailbox's Archive.
#[tauri::command]
pub fn import_mail_path(app: tauri::AppHandle, account: Id, path: String) -> Res<(usize, usize)> {
    let known = crate::mail::thunderbird().into_iter().flat_map(|p| p.folders).any(|(_, p, _)| p == path);
    if !known {
        return Err("That file is not a Thunderbird folder.".to_owned());
    }
    let data = std::fs::read(&path).map_err(|e| e.to_string())?;
    crate::mail::import_raw(&app, &account, crate::mail::messages_in(&path, data))
}

/// Thunderbird profiles on this PC, with their accounts and local folders.
#[tauri::command]
pub fn thunderbird_scan() -> Res<Vec<crate::mail::TbProfile>> {
    Ok(crate::mail::thunderbird())
}

// ------------------------------------------------------------ updates (30)

/// Whether this build updates, its version, and a release waiting.
#[tauri::command]
pub fn update_status(state: tauri::State<'_, AppState>) -> Res<crate::update::Status> {
    Ok(crate::update::status(&*store(&state)?))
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
pub fn ai_key(state: tauri::State<'_, AppState>, provider: String, key: String) -> Res<()> {
    let name = crate::ai::key_name(&provider);
    if key.trim().is_empty() { state.secrets.delete(&name) } else { state.secrets.set(&name, key.trim()) }
        .map_err(|e| e.to_string())
}

/// Whether a provider has a key set.
#[tauri::command]
pub fn ai_has_key(state: tauri::State<'_, AppState>, provider: String) -> Res<bool> {
    Ok(state.secrets.get(&crate::ai::key_name(&provider)).ok().flatten().is_some())
}

/// Check connection; returns the model's name.
#[tauri::command]
pub async fn ai_check(app: tauri::AppHandle) -> Res<String> {
    crate::ai::check(&app).await
}

/// What a request would send.
#[tauri::command]
pub fn ai_preview(
    app: tauri::AppHandle,
    kind: String,
    id: Option<Id>,
    draft: Option<crate::ai::Draft>,
    note: Option<String>,
) -> Res<String> {
    crate::ai::preview(&app, &kind, id.as_ref(), draft.as_ref(), note.as_deref().unwrap_or_default())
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
pub fn export_settings(app: tauri::AppHandle) -> Res<String> {
    let path = crate::settings_io::export(&app)?;
    let _ = tauri_plugin_opener::reveal_item_in_dir(&path);
    Ok(path.display().to_string())
}

/// Puts a settings file's settings and spaces in place; this PC's own stay.
#[tauri::command]
pub fn import_settings(app: tauri::AppHandle, text: String) -> Res<crate::settings_io::Imported> {
    crate::settings_io::import(&app, &text)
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
pub fn people_list(state: tauri::State<'_, AppState>) -> Res<Vec<timestack_core::Person>> {
    store(&state)?.people().map_err(msg)
}

/// Adds or changes a person.
#[tauri::command]
pub fn person_save(app: tauri::AppHandle, person: timestack_core::Person) -> Res<timestack_core::Person> {
    crate::people::save(&app, person)
}

/// Deletes a person.
#[tauri::command]
pub fn person_delete(state: tauri::State<'_, AppState>, id: Id) -> Res<()> {
    store(&state)?.delete_person(&id).map_err(msg)
}

/// Reads a vCard file's text; returns how many were added and updated.
#[tauri::command]
pub fn people_import(app: tauri::AppHandle, text: String) -> Res<(usize, usize)> {
    crate::people::import(&app, &text)
}

/// Writes Contacts to a vCard file in Downloads; returns its path.
#[tauri::command]
pub fn people_export(app: tauri::AppHandle) -> Res<String> {
    crate::people::export(&app).map(|p| p.display().to_string())
}

/// People for an address being typed.
#[tauri::command]
pub fn people_suggest(app: tauri::AppHandle, query: String) -> Res<Vec<crate::people::Suggestion>> {
    crate::people::suggest(&app, &query, 8)
}

/// Emails waiting for a reply (docs/features/39-follow-ups.md).
#[tauri::command]
pub fn follow_ups(app: tauri::AppHandle) -> Res<Vec<timestack_core::followup::FollowUp>> {
    crate::people::list(&app)
}

/// Puts a follow-up away.
#[tauri::command]
pub fn follow_up_done(app: tauri::AppHandle, id: String) -> Res<()> {
    crate::people::done(&app, &id)
}

// ------------------------------------------------------------ encryption (docs/features/43-encrypted-email.md)

/// Your OpenPGP keys (never the private part).
#[tauri::command]
pub fn pgp_keys(app: tauri::AppHandle) -> Res<Vec<crate::secure::KeyView>> {
    crate::secure::keys(&app)
}

/// Makes a key for one of your addresses.
#[tauri::command]
pub async fn pgp_create(app: tauri::AppHandle, address: String, name: String) -> Res<crate::secure::KeyView> {
    crate::secure::create(&app, &address, &name)
}

/// Adds a private key made elsewhere.
#[tauri::command]
pub fn pgp_import(app: tauri::AppHandle, armored: String, passphrase: String) -> Res<crate::secure::KeyView> {
    let armored = zeroize::Zeroizing::new(armored);
    let passphrase = zeroize::Zeroizing::new(passphrase);
    crate::secure::import(&app, &armored, &passphrase)
}

/// Writes your private key, locked with a passphrase, to Downloads; returns its path.
#[tauri::command]
pub fn pgp_export(app: tauri::AppHandle, id: String, passphrase: String) -> Res<String> {
    let passphrase = zeroize::Zeroizing::new(passphrase);
    crate::secure::export(&app, &id, &passphrase).map(|p| p.display().to_string())
}

/// Deletes one of your keys.
#[tauri::command]
pub fn pgp_delete(app: tauri::AppHandle, id: String) -> Res<()> {
    crate::secure::delete(&app, &id)
}

/// What a public key says about itself.
#[tauri::command]
pub fn pgp_key_info(armored: String) -> Res<timestack_mail::pgp::KeyInfo> {
    crate::secure::key_info(&armored)
}

/// Whether each address has a key, and whether the sender has one.
#[tauri::command]
pub fn pgp_recipients(
    app: tauri::AppHandle,
    sender: String,
    addresses: Vec<String>,
) -> Res<(bool, Vec<(String, crate::secure::KeySource)>)> {
    Ok((crate::secure::has_own_key(&app, &sender), crate::secure::recipients(&app, &addresses)))
}

/// The key an address sent along in its email (Autocrypt), armored.
#[tauri::command]
pub fn pgp_autocrypt_key(app: tauri::AppHandle, address: String) -> Res<Option<String>> {
    Ok(crate::secure::autocrypt_key(&app, &address))
}
