//! Keeps accounts' calendars in the database: every 2 minutes for CalDAV,
//! every hour for calendar links. Changes made in TimeStack to a CalDAV
//! event go back to the server at once.
//!
//! Feature doc: docs/features/06-caldav-and-ics.md

use std::collections::{BTreeSet, HashMap};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use jiff::civil::Date;
use jiff::tz::TimeZone;
use tauri::{AppHandle, Emitter, Manager};
use timestack_calendar::{caldav, feed, ics, map};
use timestack_core::{Account, AccountKind, Calendar, CalendarId, Color, Item, Remote, Scope, Source, now_ms};
use timestack_store::Store;

use crate::app::AppState;

/// Days kept before today and after it for calendars that sync. The days
/// back are the 12 weeks before this one that Trends can show
/// (docs/features/27-insights.md); a change of them reads every calendar in
/// full once.
pub const DAYS_BACK: i64 = 12 * 7 + 7;
const DAYS_AHEAD: i64 = 400;

/// Runs a closure on the database.
pub fn with_store<T>(app: &AppHandle, f: impl FnOnce(&mut Store) -> timestack_store::Result<T>) -> Result<T, String> {
    let state = app.state::<AppState>();
    let mut store = state.store.lock().map_err(|_| "The database is not available.".to_owned())?;
    f(&mut store).map_err(|e| e.to_string())
}

/// The days kept for calendars that sync.
pub fn window() -> (Date, Date) {
    let today = jiff::ZonedDateTime::now().date();
    (today.saturating_sub(jiff::Span::new().days(DAYS_BACK)), today.saturating_add(jiff::Span::new().days(DAYS_AHEAD)))
}

/// Starts the background loop.
pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(3)).await;
        loop {
            let due: Vec<Account> = with_store(&app, |s| s.accounts())
                .unwrap_or_default()
                .into_iter()
                .filter(|a| a.sync_due(now_ms()) && !is_syncing(a.id.as_str()))
                .collect();
            if !due.is_empty() {
                // A round of its own: an account that takes minutes does not
                // keep the others from their next sync.
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = sync_each(&app, due).await;
                    let _ = crate::mirror::run(&app).await;
                    let _ = crate::mail::free_space(&app);
                });
            }
            crate::older::go_on(&app);
            crate::backup::run_if_due(&app);
            tokio::time::sleep(Duration::from_secs(60)).await;
        }
    });
}

/// Syncs every account now.
pub async fn sync_all(app: &AppHandle) -> Vec<String> {
    crate::contact_sync::read_soon();
    let mut problems = sync_each(app, with_store(app, |s| s.accounts()).unwrap_or_default()).await;
    problems.extend(crate::mirror::run(app).await);
    problems
}

/// Syncs these accounts together, so a slow server does not hold up the
/// others. Returns the problems in the accounts' order.
async fn sync_each(app: &AppHandle, accounts: Vec<Account>) -> Vec<String> {
    let syncs = accounts.into_iter().map(|account| async move {
        let name = account.name.clone();
        sync_account(app, account).await.err().map(|e| format!("{name}: {e}"))
    });
    futures_util::future::join_all(syncs).await.into_iter().flatten().collect()
}

/// Room for four syncs at the same time; more wait their turn.
static SLOTS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(4);

/// Accounts being synced now.
static SYNCING: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

/// Marks an account as syncing until dropped.
struct InFlight(String);

impl InFlight {
    /// `None` when the account is already syncing.
    fn take(id: &str) -> Option<Self> {
        let mut set = SYNCING.lock().unwrap_or_else(PoisonError::into_inner);
        set.insert(id.to_owned()).then(|| Self(id.to_owned()))
    }
}

/// Whether an account is being synced now.
pub fn is_syncing(id: &str) -> bool {
    SYNCING.lock().unwrap_or_else(PoisonError::into_inner).contains(id)
}

impl Drop for InFlight {
    fn drop(&mut self) {
        SYNCING.lock().unwrap_or_else(PoisonError::into_inner).remove(&self.0);
    }
}

/// Syncs one account, records the result on it and tells the window.
/// An account already syncing (a new account's first sync takes minutes,
/// and the loop finds it due meanwhile) is skipped, not read twice.
pub async fn sync_account(app: &AppHandle, account: Account) -> Result<usize, String> {
    let Some(busy) = InFlight::take(account.id.as_str()) else { return Ok(0) };
    // A first sync can take minutes: the window shows it as syncing meanwhile,
    // not as waiting for one. Later syncs are short and say nothing at the start.
    if account.synced == 0 {
        let _ = app.emit("accounts-changed", ());
    }
    let slot = SLOTS.acquire().await.map_err(|e| e.to_string())?;
    let result = match account.kind {
        AccountKind::Ics => sync_ics(app, &account).await,
        AccountKind::CalDav => sync_caldav(app, &account).await,
        AccountKind::Google => crate::providers::sync_google(app, &account).await,
        AccountKind::Microsoft => crate::providers::sync_microsoft(app, &account).await,
        AccountKind::Imap => crate::mail::sync_imap(app, &account).await,
    };
    drop(slot);
    // Tasks after the calendars and mail: a refusal (an account signed in
    // before tasks were synced) does not stop those.
    if result.is_ok()
        && let Err(e) = crate::task_sync::pull(app, &account).await
    {
        tracing::warn!(account = %account.name, "tasks not synced: {e}");
    }
    if result.is_ok()
        && let Err(e) = crate::contact_sync::sync(app, &account).await
    {
        tracing::warn!(account = %account.name, "contacts not synced: {e}");
    }
    // Drafts written while the server could not be reached go up now.
    if result.is_ok() && account.mail {
        crate::mail::upload_pending_drafts(app, &account).await;
    }
    let first = account.synced == 0;
    let error = result.as_ref().err().cloned();
    let status_changed = account.error != error;
    if let Err(e) = &result {
        tracing::warn!(account = %account.name, "sync failed: {e}");
    }
    // Only the status is written, on the account as it is now: what was
    // changed on it during the sync (its space, its addresses) stays.
    let saved = with_store(app, |s| match s.accounts()?.into_iter().find(|a| a.id == account.id) {
        Some(now) => s.set_account_status(&Account { synced: now_ms(), error, ..now }),
        None => Ok(()),
    });
    // No longer syncing before the window rereads the account, or it would
    // keep showing "Syncing…" after the sync has ended.
    drop(busy);
    saved?;
    // A sync that found nothing new only moves the account's "Synced" time,
    // so the window rereads its accounts instead of all its data.
    let changed = matches!(result, Ok(n) if n > 0);
    let _ = app.emit(if changed || first || status_changed { "data-changed" } else { "accounts-changed" }, ());
    result
}

/// Adds a calendar of an account, or updates it keeping the space and
/// visibility the person chose.
pub fn ensure_calendar(app: &AppHandle, cal: Calendar) -> Result<Calendar, String> {
    with_store(app, |s| {
        let existing = s.calendars()?.into_iter().find(|c| c.id == cal.id);
        let merged = match &existing {
            // Keep what the user chose: space, visibility.
            Some(old) => Calendar { space: old.space.clone(), visible: old.visible, color: old.color.or(cal.color), ..cal },
            None => cal,
        };
        // Unchanged, it is not written again: every write adds a change-log row.
        if existing.as_ref() != Some(&merged) {
            s.put_calendar(&merged)?;
        }
        Ok(merged)
    })
}

async fn sync_ics(app: &AppHandle, account: &Account) -> Result<usize, String> {
    let url = feed::normalize(&account.url).map_err(|e| e.to_string())?;
    let http = crate::net::api(app);
    let Some((text, _)) = feed::fetch(&http, &url, None).await.map_err(|e| e.to_string())? else { return Ok(0) };
    let cal = ensure_calendar(app, calendar_for(account, "main", account.name.clone(), None, true))?;
    let (from, to) = window();
    let items = map::to_items(&ics::parse(&text), &cal.id, &TimeZone::system(), from, to, &HashMap::new());
    with_store(app, |s| s.replace_calendar_items(&cal.id, &items))
}

/// The calendar record for one of an account's calendars.
pub fn calendar_for(account: &Account, key: &str, name: String, color: Option<Color>, read_only: bool) -> Calendar {
    Calendar {
        id: CalendarId::new(format!("{}:{key}", account.id)),
        name,
        source: if account.kind == AccountKind::Ics { Source::Ics } else { Source::CalDav },
        account: if account.user.is_empty() { account.name.clone() } else { account.user.clone() },
        color,
        space: account.space.clone(),
        visible: true,
        read_only,
        remote: String::new(),
        invites: false,
    }
}

/// An account's password from the secret store.
pub fn password(app: &AppHandle, account: &Account) -> Result<String, String> {
    let state = app.state::<AppState>();
    state
        .secrets
        .get(&account.secret_key())
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "The password is missing; remove the account and add it again.".to_owned())
}

/// A short key for a calendar's address.
fn key_of(url: &str) -> String {
    map::item_id(&CalendarId::new("c"), url).trim_start_matches("c~").chars().take(10).collect()
}

/// A CalDAV client for the account, with its password from the secret store.
pub fn caldav_client(app: &AppHandle, account: &Account) -> Result<caldav::Client, String> {
    let base = url::Url::parse(&account.url).map_err(|e| e.to_string())?;
    let pw = zeroize::Zeroizing::new(password(app, account)?);
    caldav::Client::new(&base, &account.user, &pw).map_err(|e| e.to_string())
}

async fn sync_caldav(app: &AppHandle, account: &Account) -> Result<usize, String> {
    let client = caldav_client(app, account)?;
    let base = url::Url::parse(&account.url).map_err(|e| e.to_string())?;
    let remote = client.discover(&base).await.map_err(|e| e.to_string())?;
    let tz = TimeZone::system();
    let (from, to) = window();
    let ts = |d: Date| tz.to_timestamp(d.at(0, 0, 0, 0)).map_err(|e| e.to_string());
    let (from_ts, to_ts) = (ts(from)?, ts(to)?);
    let mut total = 0;
    let mirrors = crate::mirror::live_targets(app);
    for rc in remote {
        if mirrors.contains(rc.url.as_str()) {
            continue;
        }
        let color = rc.color.as_deref().and_then(|c| c.parse::<Color>().ok());
        let mut cal = calendar_for(account, &key_of(rc.url.as_str()), rc.name.clone(), color, false);
        cal.remote = rc.url.to_string();
        cal.invites = sends_invitations(&client, &rc.url).await;
        let cal = ensure_calendar(app, cal)?;
        let resources = client.events(&rc.url, from_ts, to_ts).await.map_err(|e| e.to_string())?;
        let mut events = Vec::new();
        let mut origins = HashMap::new();
        for r in resources {
            for ev in ics::parse(&r.ics) {
                origins.insert(ev.uid.clone(), map::Origin { href: r.url.to_string(), etag: r.etag.clone() });
                events.push(ev);
            }
        }
        let items: Vec<Item> = map::to_items(&events, &cal.id, &tz, from, to, &origins)
            .into_iter()
            .map(|it| crate::providers::without_me(it, account))
            .collect();
        total += with_store(app, |s| s.replace_calendar_items(&cal.id, &items))?;
    }
    Ok(total)
}

/// Whether a CalDAV calendar's server sends invitations itself (RFC 6638),
/// so it can have guests (docs/features/45-guests.md). iCloud lists it, but
/// its invitations are not reliable: it is left off until a test with a real
/// account shows otherwise.
async fn sends_invitations(client: &timestack_calendar::caldav::Client, url: &url::Url) -> bool {
    let icloud = url.host_str().is_some_and(|h| h == "icloud.com" || h.ends_with(".icloud.com"));
    !icloud && client.schedules(url).await.unwrap_or(false)
}

/// Finds the account a calendar belongs to.
fn account_of(app: &AppHandle, cal: &Calendar) -> Result<Account, String> {
    let id = cal.id.as_str().split(':').next().unwrap_or_default().to_owned();
    with_store(app, |s| s.accounts())?
        .into_iter()
        .find(|a| a.id.as_str() == id)
        .ok_or_else(|| "The account of this calendar is gone.".to_owned())
}

/// Sends a change to an event of an account's calendar and records the new
/// version. Returns the item as stored when the server gave it a new ID.
/// Items of local calendars are left alone. `scope` says, for one time of a
/// Google or Microsoft event that repeats, whether every time changes.
/// `before` is the item as it was before this change: guests go only when
/// they were changed.
pub async fn push_scoped(app: &AppHandle, item: &Item, scope: Scope, before: Option<&Item>) -> Result<Option<Item>, String> {
    if item.task_link.is_some() {
        return crate::task_sync::push(app, item).await.map(|()| None);
    }
    let Some(cal) = with_store(app, |s| s.calendars())?.into_iter().find(|c| c.id == item.calendar) else { return Ok(None) };
    if matches!(cal.source, Source::Google | Source::Microsoft) {
        let account = account_of(app, &cal)?;
        return crate::providers::push(app, &cal, &account, item, scope, before).await;
    }
    if cal.source != Source::CalDav {
        return Ok(None);
    }
    if item.remote.as_ref().is_some_and(|r| r.recurring) {
        return Err(format!("This event repeats on {}; change it there.", cal.account));
    }
    let account = account_of(app, &cal)?;
    let client = caldav_client(app, &account)?;
    let invites = cal.invites && item.organizer.is_empty() && account.user.contains('@');
    let mut remote = item.remote.clone().unwrap_or_else(|| Remote {
        uid: format!("{}@timestack", item.id),
        href: String::new(),
        etag: String::new(),
        recurring: false,
        series: String::new(),
    });
    let href = if remote.href.is_empty() {
        url::Url::parse(&cal.remote).and_then(|u| u.join(&format!("{}.ics", item.id))).map_err(|e| e.to_string())?
    } else {
        url::Url::parse(&remote.href).map_err(|e| e.to_string())?
    };
    let out = ics::Out {
        uid: &remote.uid,
        summary: &item.title,
        location: &item.location,
        description: &item.notes,
        date: item.date,
        end_date: item.end_date,
        times: item.start.zip(item.end),
        rrule: item.repeat.as_deref(),
        exdates: &item.skip,
        url: &item.meeting,
        // A server that schedules emails the guests of your own events; events
        // you were invited to are written without them, as before.
        organizer: if invites { &account.user } else { "" },
        guests: if invites { &item.guests } else { &[] },
    };
    let text = ics::write(&[out], &TimeZone::system(), jiff::ZonedDateTime::now().datetime());
    let etag = client
        .put(&href, text, Some(&remote.etag).filter(|e| !e.is_empty()).map(String::as_str))
        .await
        .map_err(|e| e.to_string())?;
    remote.href = href.to_string();
    remote.etag = etag;
    let mut saved = item.clone();
    // Stored under the ID the next sync gives it, so it is not read twice.
    saved.id = timestack_core::Id::from_string(map::item_id(&cal.id, &remote.uid));
    saved.remote = Some(remote);
    with_store(app, |s| {
        if saved.id != item.id {
            s.delete_item_quiet(&item.id)?;
        }
        s.put_item_quiet(&saved)
    })?;
    Ok(Some(saved))
}

/// Deletes every time of a Google or Microsoft event that repeats, of which
/// `item` is one.
pub async fn push_delete_series(app: &AppHandle, item: &Item) -> Result<(), String> {
    let cal = with_store(app, |s| s.calendars())?.into_iter().find(|c| c.id == item.calendar);
    match cal {
        Some(cal) if matches!(cal.source, Source::Google | Source::Microsoft) => {
            let account = account_of(app, &cal)?;
            crate::providers::delete_series(app, &cal, &account, item).await
        }
        _ => Err("Only events of Google and Microsoft calendars are deleted every time here.".to_owned()),
    }
}

/// Deletes a CalDAV event on its server.
pub async fn push_delete(app: &AppHandle, item: &Item) -> Result<(), String> {
    if item.task_link.is_some() {
        return crate::task_sync::push_delete(app, item).await;
    }
    let Some(cal) = with_store(app, |s| s.calendars())?.into_iter().find(|c| c.id == item.calendar) else { return Ok(()) };
    if matches!(cal.source, Source::Google | Source::Microsoft) {
        let account = account_of(app, &cal)?;
        return crate::providers::push_delete(app, &cal, &account, item).await;
    }
    let Some(remote) = item.remote.as_ref().filter(|r| !r.href.is_empty()) else { return Ok(()) };
    if cal.source != Source::CalDav {
        return Ok(());
    }
    let account = account_of(app, &cal)?;
    let client = caldav_client(app, &account)?;
    let href = url::Url::parse(&remote.href).map_err(|e| e.to_string())?;
    client.delete(&href, &remote.etag).await.map_err(|e| e.to_string())
}
