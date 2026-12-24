//! Google and Microsoft: sign-in, tokens and calendar sync.
//!
//! The client IDs are set when TimeStack is built (`TIMESTACK_GOOGLE_CLIENT_ID`,
//! `TIMESTACK_GOOGLE_CLIENT_SECRET`, `TIMESTACK_MS_CLIENT_ID`); a build
//! without them offers no sign-in. `TIMESTACK_MOCK_PROVIDER` (a local
//! address) points both providers at a test server for end-to-end runs.
//!
//! Feature doc: docs/features/04-google.md, docs/features/05-microsoft.md

use std::time::Duration;

use jiff::tz::TimeZone;
use tauri::{AppHandle, Manager};
use timestack_calendar::{google, graph, map, oauth};
use timestack_core::{Account, AccountKind, Calendar, CalendarId, Color, Id, Item, Scope, Source, SpaceId, now_ms, series_with};

use crate::app::AppState;
use crate::sync::{ensure_calendar, with_store};

fn mock() -> Option<String> {
    std::env::var("TIMESTACK_MOCK_PROVIDER")
        .ok()
        .filter(|m| m.starts_with("http://127.0.0.1:"))
        .map(|m| if m.ends_with('/') { m } else { format!("{m}/") })
}

/// A value set when TimeStack was built. A build server passes an unset
/// repository variable as an empty value, which counts as not set.
fn built_in(value: Option<&'static str>) -> Option<&'static str> {
    value.map(str::trim).filter(|v| !v.is_empty())
}

/// The provider's sign-in setup, when this build has one.
pub fn provider(kind: AccountKind) -> Option<oauth::Provider> {
    let mut p = match kind {
        AccountKind::Google => {
            let id = built_in(option_env!("TIMESTACK_GOOGLE_CLIENT_ID"))
                .map(str::to_owned)
                .or_else(|| mock().map(|_| "mock".into()))?;
            oauth::Provider::google(&id, built_in(option_env!("TIMESTACK_GOOGLE_CLIENT_SECRET")))
        }
        AccountKind::Microsoft => {
            let id =
                built_in(option_env!("TIMESTACK_MS_CLIENT_ID")).map(str::to_owned).or_else(|| mock().map(|_| "mock".into()))?;
            oauth::Provider::microsoft(&id)
        }
        _ => return None,
    };
    if let Some(m) = mock() {
        p.auth_url = format!("{m}auth");
        p.token_url = format!("{m}token");
    }
    Some(p)
}

/// The calendar API's base for an account kind.
pub fn calendar_base(kind: AccountKind) -> String {
    api_base(kind)
}

/// The task API's base for a source.
pub fn tasks_base(source: timestack_calendar::tasks::Source) -> String {
    use timestack_calendar::tasks::{GOOGLE_BASE, Source, TODOIST_BASE};
    match (source, mock()) {
        (Source::Google, Some(m)) => format!("{m}gtasks/"),
        (Source::Todoist, Some(m)) => format!("{m}todoist/"),
        (Source::Google, None) => GOOGLE_BASE.to_owned(),
        (Source::Todoist, None) => TODOIST_BASE.to_owned(),
        (Source::Microsoft, _) => api_base(AccountKind::Microsoft),
    }
}

/// The Google People API's base.
pub fn google_contacts_base() -> String {
    mock().map_or_else(|| timestack_calendar::contacts::GOOGLE_BASE.to_owned(), |m| format!("{m}people/"))
}

/// The mail API's base for an account kind.
pub fn mail_base(kind: AccountKind) -> String {
    match (kind, mock()) {
        (AccountKind::Google, Some(m)) => format!("{m}gmail/"),
        (_, Some(m)) => format!("{m}graph/"),
        (AccountKind::Google, None) => timestack_mail::gmail::BASE.to_owned(),
        _ => timestack_mail::graph::BASE.to_owned(),
    }
}

fn api_base(kind: AccountKind) -> String {
    match (kind, mock()) {
        (AccountKind::Google, Some(m)) => format!("{m}google/"),
        (_, Some(m)) => format!("{m}graph/"),
        (AccountKind::Google, None) => google::BASE.to_owned(),
        _ => graph::BASE.to_owned(),
    }
}

/// Which providers this build can sign in to.
pub fn available() -> serde_json::Value {
    serde_json::json!({ "google": provider(AccountKind::Google).is_some(), "microsoft": provider(AccountKind::Microsoft).is_some() })
}

/// A sign-in through the browser: the provider, its tokens, the lasting
/// refresh token and the email address signed in with.
struct Authorized {
    provider: oauth::Provider,
    tokens: oauth::Tokens,
    refresh: String,
    email: String,
}

/// Signs in through the browser; `contacts` asks for contacts too.
async fn authorize(app: &AppHandle, kind: AccountKind, hint: Option<&str>, contacts: bool) -> Result<Authorized, String> {
    let p = provider(kind).ok_or_else(|| "Sign-in for this provider is not set up in this build of TimeStack.".to_owned())?;
    let p = if contacts { p.with_contacts() } else { p };
    let mut lb = oauth::Loopback::bind().await.map_err(|e| e.to_string())?;
    lb.words = oauth::PageWords {
        lang: crate::lang::current().to_owned(),
        rtl: crate::lang::rtl(),
        done_title: crate::lang::t("You are signed in"),
        done_body: crate::lang::t("Your calendars and mail appear in TimeStack in a moment. You can close this tab."),
        fail_title: crate::lang::t("Sign-in did not finish"),
        fail_body: crate::lang::t("Go back to TimeStack and try again. You can close this tab."),
    };
    let redirect = lb.redirect.clone();
    let pkce = oauth::Pkce::new().map_err(|e| e.to_string())?;
    let state = oauth::random_token().map_err(|e| e.to_string())?;
    let link = oauth::auth_link(&p, &redirect, &pkce, &state, hint).map_err(|e| e.to_string())?;
    let http = crate::net::api(app);
    let wait = tokio::spawn({
        let state = state.clone();
        async move { lb.code(&state, Duration::from_secs(300)).await }
    });
    if mock().is_some() {
        // The test server answers the sign-in page with the redirect at once.
        let _ = http.get(link.as_str()).send().await;
    } else {
        tauri_plugin_opener::open_url(link.as_str(), None::<&str>).map_err(|e| e.to_string())?;
    }
    let code = wait.await.map_err(|e| e.to_string())?.map_err(|e| e.to_string())?;
    let tokens = oauth::exchange(&http, &p, &code, &redirect, &pkce).await.map_err(|e| e.to_string())?;
    let refresh =
        tokens.refresh_token.clone().ok_or_else(|| format!("{} did not give TimeStack lasting access; try again.", p.name))?;
    let email = match tokens.email() {
        Some(e) => e,
        None if kind == AccountKind::Microsoft => {
            graph::Client::with_http(crate::net::api(app), &tokens.access_token, &api_base(kind))
                .map_err(|e| e.to_string())?
                .me()
                .await
                .map_err(|e| e.to_string())?
        }
        None => String::new(),
    };
    Ok(Authorized { provider: p, tokens, refresh, email })
}

/// Keeps a sign-in of an account: its refresh token in the secret store, its
/// access token for the next hour, and what it allows.
fn keep(app: &AppHandle, account: &Id, signed: &Authorized) -> Result<(), String> {
    {
        let state = app.state::<AppState>();
        state.secrets.set(&Account::secret_key_of(account), &signed.refresh).map_err(|e| e.to_string())?;
        if let Ok(mut t) = state.tokens.lock() {
            let until = now_ms() + signed.tokens.expires_in.unwrap_or(3000) * 1000;
            t.insert(account.to_string(), (signed.tokens.access_token.clone(), until));
        }
    }
    note_grant(app, account, &signed.provider, &signed.tokens);
    Ok(())
}

/// Records what a token allows for tasks and contacts, when the provider said.
fn note_grant(app: &AppHandle, account: &Id, p: &oauth::Provider, tokens: &oauth::Tokens) {
    if let Some(write) = tokens.can_change_tasks(p)
        && let Err(e) = crate::task_sync::granted(app, account, write)
    {
        tracing::warn!("task access: {e}");
    }
    if let Some(yes) = tokens.can_change_contacts(p)
        && let Err(e) = crate::contact_sync::granted(app, account, yes)
    {
        tracing::warn!("contact access: {e}");
    }
}

/// Signs in through the browser and adds the account.
pub async fn sign_in(app: &AppHandle, kind: AccountKind, space: Option<SpaceId>) -> Result<Account, String> {
    let signed = authorize(app, kind, None, false).await?;
    let account = Account {
        id: Id::generate().map_err(|e| e.to_string())?,
        kind,
        name: signed.provider.name.to_owned(),
        url: String::new(),
        user: signed.email.clone(),
        space,
        synced: 0,
        error: None,
        mail: true,
        smtp: String::new(),
        login: String::new(),
        aliases: Vec::new(),
        manual: false,
    };
    keep(app, &account.id, &signed)?;
    with_store(app, |s| s.put_account(&account))?;
    Ok(account)
}

/// Signs an account in again through the browser, as the same person: its
/// access is renewed with every permission this version asks for, and the
/// account, its calendars and its email stay as they are. `contacts` asks for
/// contacts too, as for an account whose contacts sync.
///
/// # Errors
/// When the sign-in fails or is made as someone else.
pub async fn sign_in_again(app: &AppHandle, id: &Id, contacts: bool) -> Result<Account, String> {
    let account =
        with_store(app, |s| s.accounts())?.into_iter().find(|a| &a.id == id).ok_or_else(|| "The account is gone.".to_owned())?;
    let hint = Some(account.user.as_str()).filter(|u| !u.is_empty());
    let contacts = contacts || with_store(app, |s| crate::contact_sync::is_on(s, id))?;
    let signed = authorize(app, account.kind, hint, contacts).await?;
    if !account.user.is_empty() && !signed.email.is_empty() && !signed.email.eq_ignore_ascii_case(&account.user) {
        return Err(format!(
            "You signed in as {}. Sign in as {} to renew this account, or add {} as another account.",
            signed.email, account.user, signed.email
        ));
    }
    // The account may have been removed while the browser was open.
    if !with_store(app, |s| s.accounts())?.iter().any(|a| &a.id == id) {
        return Err("The account is gone.".to_owned());
    }
    keep(app, id, &signed)?;
    let account = Account { error: None, ..account };
    with_store(app, |s| s.set_account_status(&account))?;
    Ok(account)
}

/// A valid access token: the cached one, or a new one from the refresh token.
pub async fn access_token(app: &AppHandle, account: &Account) -> Result<String, String> {
    let key = account.id.to_string();
    {
        let state = app.state::<AppState>();
        if let Some((t, until)) = state.tokens.lock().ok().and_then(|m| m.get(&key).cloned())
            && until - 60_000 > now_ms()
        {
            return Ok(t);
        }
    }
    let p = provider(account.kind).ok_or_else(|| "Sign-in is not set up in this build.".to_owned())?;
    let refresh = {
        let state = app.state::<AppState>();
        state
            .secrets
            .get(&account.secret_key())
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "Sign in again: the account's access is missing.".to_owned())?
    };
    // The shared client has a timeout: a token service that never answers
    // must not hold the account's sync forever.
    let http = crate::net::api(app);
    let tokens = oauth::refresh(&http, &p, &refresh).await.map_err(|e| match e {
        timestack_calendar::CalendarError::Auth => "Sign in again: access was withdrawn or expired.".to_owned(),
        other => other.to_string(),
    })?;
    let state = app.state::<AppState>();
    if let Some(r) = &tokens.refresh_token {
        // With the database held, as it is while an account is removed: the
        // sign-in of a removed account is not saved again.
        let store = state.store.lock().map_err(|_| "The database is not available.".to_owned())?;
        if store.accounts().map_err(|e| e.to_string())?.iter().any(|a| a.id == account.id) {
            state.secrets.set(&account.secret_key(), r).map_err(|e| e.to_string())?;
        }
    }
    if let Ok(mut t) = state.tokens.lock() {
        t.insert(key, (tokens.access_token.clone(), now_ms() + tokens.expires_in.unwrap_or(3000) * 1000));
    }
    note_grant(app, &account.id, &p, &tokens);
    Ok(tokens.access_token)
}

fn short(id: &str) -> String {
    map::item_id(&CalendarId::new("c"), id).trim_start_matches("c~").chars().take(10).collect()
}

fn calendar(account: &Account, remote_id: &str, name: String, color: Option<Color>, read_only: bool) -> Calendar {
    Calendar {
        id: CalendarId::new(format!("{}:{}", account.id, short(remote_id))),
        name,
        source: if account.kind == AccountKind::Google { Source::Google } else { Source::Microsoft },
        account: account.user.clone(),
        color,
        space: account.space.clone(),
        visible: true,
        read_only,
        remote: remote_id.to_owned(),
        // Google and Microsoft send invitations for events on calendars that can be changed.
        invites: !read_only,
    }
}

fn rfc3339(d: jiff::civil::Date, tz: &TimeZone) -> String {
    tz.to_timestamp(d.at(0, 0, 0, 0)).map(|t| t.to_string()).unwrap_or_default()
}

/// One sync of a Google account: the calendar list, then each calendar's
/// events changed since the last sync (all of them once a day), then mail.
pub async fn sync_google(app: &AppHandle, account: &Account) -> Result<usize, String> {
    let n = sync_google_calendars(app, account).await?;
    let m = if account.mail { crate::mail::sync_gmail(app, account).await? } else { 0 };
    Ok(n + m)
}

async fn sync_google_calendars(app: &AppHandle, account: &Account) -> Result<usize, String> {
    let token = access_token(app, account).await?;
    let client =
        google::Client::with_http(crate::net::api(app), &token, &api_base(AccountKind::Google)).map_err(|e| e.to_string())?;
    let tz = TimeZone::system();
    let (from, to) = crate::sync::window();
    let (tmin, tmax) = (rfc3339(from, &tz), rfc3339(to, &tz));
    let mut total = 0;
    let mirrors = crate::mirror::live_targets(app);
    for gc in client.calendars().await.map_err(|e| e.to_string())? {
        if gc.access_role == "freeBusyReader" || mirrors.contains(&gc.id) {
            continue;
        }
        let color = gc.background_color.as_deref().and_then(|c| c.to_uppercase().parse::<Color>().ok());
        let read_only = !matches!(gc.access_role.as_str(), "owner" | "writer");
        let cal = ensure_calendar(app, calendar(account, &gc.id, gc.summary.clone(), color, read_only))?;
        let key = format!("sync:{}", cal.id);
        // Events synced before guests were read, or for fewer days back, are read
        // again in full once, so no event is changed later with its guests missing
        // (docs/features/45-guests.md) and no earlier week looks empty.
        let full_key = format!("guests-read:{}", cal.id);
        let full = crate::sync::DAYS_BACK.to_string();
        let read_in_full = with_store(app, |s| s.meta(&full_key))?.as_ref() == Some(&full);
        let last: Option<(i64, String)> = with_store(app, |s| s.meta(&key))?
            .filter(|_| read_in_full)
            .and_then(|v| v.split_once('|').map(|(a, b)| (a.parse().unwrap_or(0), b.to_owned())));
        let started = jiff::Timestamp::now().to_string();
        match last.clone().filter(|(at, _)| now_ms() - at < 86_400_000) {
            Some((_, since)) => {
                let changed = client.events(&gc.id, &tmin, &tmax, Some(&since)).await.map_err(|e| e.to_string())?;
                total += changed.len();
                with_store(app, |s| {
                    for ev in &changed {
                        match google::to_item(ev, &cal.id, &tz).map(|it| without_me(it, account)) {
                            Some(it) => s.put_item_quiet(&it)?,
                            None => s.delete_item_quiet(&Id::from_string(map::item_id(&cal.id, &ev.id)))?,
                        }
                    }
                    Ok(())
                })?;
            }
            None => {
                let all = client.events(&gc.id, &tmin, &tmax, None).await.map_err(|e| e.to_string())?;
                let items: Vec<Item> =
                    all.iter().filter_map(|e| google::to_item(e, &cal.id, &tz)).map(|it| without_me(it, account)).collect();
                total += with_store(app, |s| s.replace_calendar_items(&cal.id, &items))?;
                with_store(app, |s| {
                    s.set_meta(&key, Some(&format!("{}|{started}", now_ms())))?;
                    s.set_meta(&full_key, Some(&full))
                })?;
                continue;
            }
        }
        let first = last.map_or(now_ms(), |(at, _)| at);
        with_store(app, |s| s.set_meta(&key, Some(&format!("{first}|{started}"))))?;
    }
    Ok(total)
}

/// One sync of a Microsoft account through delta links: calendars, then mail.
pub async fn sync_microsoft(app: &AppHandle, account: &Account) -> Result<usize, String> {
    let n = sync_microsoft_calendars(app, account).await?;
    let m = if account.mail { crate::mail::sync_graph(app, account).await? } else { 0 };
    Ok(n + m)
}

async fn sync_microsoft_calendars(app: &AppHandle, account: &Account) -> Result<usize, String> {
    let token = access_token(app, account).await?;
    let client =
        graph::Client::with_http(crate::net::api(app), &token, &api_base(AccountKind::Microsoft)).map_err(|e| e.to_string())?;
    let tz = TimeZone::system();
    let (from, to) = crate::sync::window();
    let (start, end) = (rfc3339(from, &tz), rfc3339(to, &tz));
    let mut total = 0;
    let mirrors = crate::mirror::live_targets(app);
    for mc in client.calendars().await.map_err(|e| e.to_string())? {
        if mirrors.contains(&mc.id) {
            continue;
        }
        let color = mc.hex_color.as_deref().and_then(|c| c.to_uppercase().parse::<Color>().ok());
        let cal = ensure_calendar(app, calendar(account, &mc.id, mc.name.clone(), color, !mc.can_edit))?;
        let key = format!("delta:{}", cal.id);
        // Read in full once since guests are read, and for its days back (see the
        // Google sync above): a delta link keeps the days it was made for.
        let full_key = format!("guests-read:{}", cal.id);
        let full = crate::sync::DAYS_BACK.to_string();
        let read_in_full = with_store(app, |s| s.meta(&full_key))?.as_ref() == Some(&full);
        let link = with_store(app, |s| s.meta(&key))?.filter(|_| read_in_full);
        let delta = match client.delta(&mc.id, &start, &end, link.as_deref()).await {
            Err(timestack_calendar::CalendarError::Status(410)) => None,
            other => Some(other.map_err(|e| e.to_string())?),
        };
        let (delta, fresh) = match delta {
            Some(d) => (d, link.is_none()),
            None => (client.delta(&mc.id, &start, &end, None).await.map_err(|e| e.to_string())?, true),
        };
        total += delta.changed.len() + delta.removed.len();
        with_store(app, |s| {
            if fresh {
                let items: Vec<Item> = delta
                    .changed
                    .iter()
                    .filter_map(|e| graph::to_item(e, &cal.id, &tz))
                    .map(|it| without_me(it, account))
                    .collect();
                s.replace_calendar_items(&cal.id, &items)?;
                s.set_meta(&full_key, Some(&full))?;
            } else {
                for ev in &delta.changed {
                    match graph::to_item(ev, &cal.id, &tz).map(|it| without_me(it, account)) {
                        Some(it) => s.put_item_quiet(&it)?,
                        None => s.delete_item_quiet(&Id::from_string(map::item_id(&cal.id, &ev.id)))?,
                    }
                }
                for id in &delta.removed {
                    s.delete_item_quiet(&Id::from_string(map::item_id(&cal.id, id)))?;
                }
            }
            s.set_meta(&key, Some(&delta.link))
        })?;
    }
    Ok(total)
}

/// Leaves the account's own addresses out of an event's guests (Microsoft
/// and CalDAV servers list you among them when you were invited), and
/// clears the organizer when it is you.
#[must_use]
pub fn without_me(mut item: Item, account: &Account) -> Item {
    let me = |a: &str| {
        !a.is_empty()
            && (a.eq_ignore_ascii_case(&account.user)
                || a.eq_ignore_ascii_case(&account.login)
                || account.aliases.iter().any(|x| x.eq_ignore_ascii_case(a)))
    };
    item.guests.retain(|g| !me(&g.address));
    if me(&item.organizer) {
        item.organizer.clear();
    }
    item
}

/// Whether the guests were changed here: only then are they sent, so an
/// event is never sent with fewer guests than its server has.
pub fn guests_changed(before: Option<&Item>, after: &Item) -> bool {
    let list = |it: &Item| {
        let mut v: Vec<String> = it.guests.iter().map(|g| g.address.to_lowercase()).collect();
        v.sort();
        v
    };
    before.map_or(!after.guests.is_empty(), |b| list(b) != list(after))
}

/// Sends an item to Google or Microsoft. A new event comes back with the
/// provider's ID; the item is stored under that, and returned. One time of a
/// repeating event is changed alone ([`Scope::One`]), or with every time
/// ([`push_series`]). `before` is the item as it was before this change.
///
/// Guests go only to a calendar that invites, only for your own events, and
/// only when they were changed; Google is then asked to email them, and so
/// is it for any change to an event with guests. Outlook emails them itself.
pub async fn push(
    app: &AppHandle,
    cal: &Calendar,
    account: &Account,
    item: &Item,
    scope: Scope,
    before: Option<&Item>,
) -> Result<Option<Item>, String> {
    if scope == Scope::All && item.remote.as_ref().is_some_and(|r| r.recurring) {
        return push_series(app, cal, account, item).await.map(|()| None);
    }
    let token = access_token(app, account).await?;
    let tz = TimeZone::system();
    let existing = item.remote.as_ref().map(|r| r.uid.clone()).filter(|u| !u.is_empty());
    let invite = cal.invites && item.organizer.is_empty();
    let send_guests = invite && guests_changed(before, item);
    let saved = if account.kind == AccountKind::Google {
        let client = google::Client::with_http(crate::net::api(app), &token, &api_base(account.kind))
            .map_err(|e| e.to_string())?
            .send_updates(invite && (send_guests || !item.guests.is_empty()));
        let etag = item.remote.as_ref().map(|r| r.etag.clone()).unwrap_or_default();
        let mut body = google::body(item, &tz);
        if send_guests {
            body["attendees"] = google::guests_body(item);
        }
        let ev = client.put(&cal.remote, existing.as_deref(), &etag, &body).await.map_err(|e| e.to_string())?;
        google::to_item(&ev, &cal.id, &tz)
    } else {
        let client =
            graph::Client::with_http(crate::net::api(app), &token, &api_base(account.kind)).map_err(|e| e.to_string())?;
        let mut body = graph_body(item, existing.is_none() || before.is_none_or(|b| notes_changed(b, item)), &tz);
        if send_guests {
            body["attendees"] = graph::guests_body(item);
        }
        let ev = client.put(&cal.remote, existing.as_deref(), &body).await.map_err(|e| e.to_string())?;
        graph::to_item(&ev, &cal.id, &tz)
    };
    let Some(mut fresh) = saved.map(|it| without_me(it, account)) else { return Ok(None) };
    fresh.space.clone_from(&item.space);
    fresh.repeat.clone_from(&item.repeat);
    // What only this PC keeps: the provider's answer has none of it.
    fresh.travel = item.travel;
    fresh.remind = item.remind;
    fresh.habit.clone_from(&item.habit);
    fresh.done = item.done;
    fresh.done_on.clone_from(&item.done_on);
    with_store(app, |s| {
        if fresh.id != item.id {
            s.delete_item_quiet(&item.id)?;
        }
        s.put_item_quiet(&fresh)
    })?;
    Ok(Some(fresh))
}

/// The body of a change to an Outlook event. Outlook gives only the start of
/// an event's notes, so they are sent only when they were changed here: the
/// rest would be lost.
fn graph_body(item: &Item, notes_changed: bool, tz: &TimeZone) -> serde_json::Value {
    let mut body = graph::body(item, tz);
    if let Some(o) = body.as_object_mut().filter(|_| !notes_changed) {
        o.remove("body");
    }
    body
}

/// Whether the notes, or the call link that goes in them, were changed.
fn notes_changed(before: &Item, after: &Item) -> bool {
    before.notes != after.notes || before.meeting != after.meeting
}

/// Changes every time of the repeating event `item` is a time of, as `item`
/// was changed: the event they come from is read, changed with
/// [`series_with`] and written back, and the account is synced for the
/// times.
async fn push_series(app: &AppHandle, cal: &Calendar, account: &Account, item: &Item) -> Result<(), String> {
    let series = item.remote.as_ref().map(|r| r.series.clone()).filter(|s| !s.is_empty());
    let Some(series) = series else { return Err("Sync this calendar first, then try again.".to_owned()) };
    let before = with_store(app, |s| s.item(&item.id))?.ok_or_else(|| "The event is gone.".to_owned())?;
    let token = access_token(app, account).await?;
    let tz = TimeZone::system();
    let problem = |e: timestack_calendar::CalendarError| e.to_string();
    let invite = cal.invites && item.organizer.is_empty();
    let send_guests = invite && guests_changed(Some(&before), item);
    if account.kind == AccountKind::Google {
        let client = google::Client::with_http(crate::net::api(app), &token, &api_base(account.kind))
            .map_err(problem)?
            .send_updates(invite && (send_guests || !item.guests.is_empty()));
        let ev = client.event(&cal.remote, &series).await.map_err(problem)?;
        let master = google::to_item(&ev, &cal.id, &tz).ok_or_else(|| "The repeating event is gone.".to_owned())?;
        let mut all = series_with(&master, &before, item);
        all.guests.clone_from(&item.guests);
        let mut body = google::body(&all, &tz);
        if send_guests {
            body["attendees"] = google::guests_body(&all);
        }
        client.put(&cal.remote, Some(&series), &ev.etag, &body).await.map_err(problem)?;
    } else {
        let client = graph::Client::with_http(crate::net::api(app), &token, &api_base(account.kind)).map_err(problem)?;
        let ev = client.event(&series).await.map_err(problem)?;
        // The series itself is not an item: read it as a single event.
        let first = graph::MsEvent { kind: "singleInstance".to_owned(), ..ev };
        let master = graph::to_item(&first, &cal.id, &tz).ok_or_else(|| "The repeating event is gone.".to_owned())?;
        let mut all = series_with(&master, &before, item);
        all.guests.clone_from(&item.guests);
        let mut body = graph_body(&all, notes_changed(&before, item), &tz);
        if send_guests {
            body["attendees"] = graph::guests_body(&all);
        }
        client.put(&cal.remote, Some(&series), &body).await.map_err(problem)?;
    }
    resync(app, account);
    Ok(())
}

/// Deletes every time of the repeating event `item` is a time of: the event
/// they come from, then the times kept here.
pub async fn delete_series(app: &AppHandle, cal: &Calendar, account: &Account, item: &Item) -> Result<(), String> {
    let series = item.remote.as_ref().map(|r| r.series.clone()).filter(|s| !s.is_empty());
    let Some(series) = series else { return Err("Sync this calendar first, then try again.".to_owned()) };
    let token = access_token(app, account).await?;
    let problem = |e: timestack_calendar::CalendarError| e.to_string();
    if account.kind == AccountKind::Google {
        let client = google::Client::with_http(crate::net::api(app), &token, &api_base(account.kind))
            .map_err(problem)?
            .send_updates(cancels(cal, item));
        client.delete(&cal.remote, &series).await.map_err(problem)?;
    } else {
        let client = graph::Client::with_http(crate::net::api(app), &token, &api_base(account.kind)).map_err(problem)?;
        client.delete(&series).await.map_err(problem)?;
    }
    let (from, to) = crate::sync::window();
    with_store(app, |s| {
        for it in s.items_between(from, to)? {
            if it.calendar == cal.id && it.remote.as_ref().is_some_and(|r| r.series == series) {
                s.delete_item_quiet(&it.id)?;
            }
        }
        Ok(())
    })?;
    Ok(())
}

/// Syncs an account in the background, so the times of a changed series
/// show their change.
fn resync(app: &AppHandle, account: &Account) {
    let (app, account) = (app.clone(), account.clone());
    tauri::async_runtime::spawn(async move {
        let _ = crate::sync::sync_account(&app, account).await;
    });
}

/// Whether deleting `item` sends its guests the cancellation: your own
/// event with guests, on a calendar that invites. Outlook always sends it.
fn cancels(cal: &Calendar, item: &Item) -> bool {
    cal.invites && item.organizer.is_empty() && !item.guests.is_empty()
}

/// Deletes an event at Google or Microsoft.
pub async fn push_delete(app: &AppHandle, cal: &Calendar, account: &Account, item: &Item) -> Result<(), String> {
    let Some(uid) = item.remote.as_ref().map(|r| r.uid.clone()).filter(|u| !u.is_empty()) else { return Ok(()) };
    let token = access_token(app, account).await?;
    if account.kind == AccountKind::Google {
        google::Client::with_http(crate::net::api(app), &token, &api_base(account.kind))
            .map_err(|e| e.to_string())?
            .send_updates(cancels(cal, item))
            .delete(&cal.remote, &uid)
            .await
            .map_err(|e| e.to_string())
    } else {
        graph::Client::with_http(crate::net::api(app), &token, &api_base(account.kind))
            .map_err(|e| e.to_string())?
            .delete(&uid)
            .await
            .map_err(|e| e.to_string())
    }
}

/// When each guest is busy from `from` to `to`, as the calendar's server
/// shares it (docs/features/45-guests.md), with a note when it shares none.
/// Only start and end times come back, never titles.
///
/// # Errors
/// When the sign-in is refused or the server cannot be reached.
pub async fn free_busy(
    app: &AppHandle,
    cal: &Calendar,
    account: &Account,
    people: &[String],
    from: jiff::Timestamp,
    to: jiff::Timestamp,
) -> Result<(Vec<timestack_calendar::Busy>, Option<String>), String> {
    let token = access_token(app, account).await?;
    if account.kind == AccountKind::Google {
        let client =
            google::Client::with_http(crate::net::api(app), &token, &api_base(account.kind)).map_err(|e| e.to_string())?;
        let busy = client.free_busy(people, &from.to_string(), &to.to_string()).await.map_err(|e| e.to_string())?;
        return Ok((busy, None));
    }
    let client = graph::Client::with_http(crate::net::api(app), &token, &api_base(account.kind)).map_err(|e| e.to_string())?;
    let utc = |t: jiff::Timestamp| TimeZone::UTC.to_datetime(t).strftime("%Y-%m-%dT%H:%M:%S").to_string();
    match client.schedule(people, &utc(from), &utc(to)).await {
        Ok(busy) => Ok((busy, None)),
        Err(timestack_calendar::CalendarError::Auth) => Err("Sign in to this account again.".to_owned()),
        // Microsoft shares free/busy only for work and school accounts.
        Err(e) => {
            tracing::info!(calendar = %cal.id, "free/busy not shared: {e}");
            let none = people.iter().map(|p| timestack_calendar::Busy { address: p.to_lowercase(), busy: None }).collect();
            Ok((none, Some(crate::lang::t("Outlook.com accounts do not show when guests are free."))))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_built_in_value_is_not_set() {
        assert_eq!(built_in(None), None);
        assert_eq!(built_in(Some("")), None);
        assert_eq!(built_in(Some("  ")), None);
        assert_eq!(built_in(Some("id.apps.googleusercontent.com")), Some("id.apps.googleusercontent.com"));
    }

    #[test]
    fn guests_are_sent_only_when_changed_and_never_include_you() {
        let mut a = Item::new(Id::from_string("e"), "Planning", CalendarId::new("A:c"), jiff::civil::date(2026, 12, 9));
        assert!(!guests_changed(None, &a), "a new event without guests");
        a.guests = vec![timestack_core::Guest::new("sam@example.com", "Sam"), timestack_core::Guest::new("ana@work.example", "")];
        assert!(guests_changed(None, &a), "a new event with guests");
        let mut b = a.clone();
        b.guests.reverse();
        b.guests[0].answer = timestack_core::Answer::Accepted;
        assert!(!guests_changed(Some(&a), &b), "the same people in another order, with an answer");
        b.guests.pop();
        assert!(guests_changed(Some(&a), &b), "one taken out");

        let account = Account {
            id: Id::from_string("A"),
            kind: AccountKind::Microsoft,
            name: "Work".to_owned(),
            url: String::new(),
            user: "Ana@Work.example".to_owned(),
            space: None,
            synced: 0,
            error: None,
            mail: true,
            smtp: String::new(),
            login: String::new(),
            aliases: vec!["ana@alias.example".to_owned()],
            manual: false,
        };
        let mut invited = a.clone();
        invited.organizer = "ana@alias.example".to_owned();
        let mine = without_me(invited, &account);
        assert_eq!(mine.guests.len(), 1, "you are not your own guest");
        assert!(mine.organizer.is_empty(), "organized by one of your addresses: yours");
    }
}
