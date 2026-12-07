//! Live sync and busy holds: copies of a space's events in a Google,
//! Microsoft or CalDAV calendar, brought up to date after each sync.
//! The copies are kept in settings `mirrors`:
//! `[{ "id", "kind": "live" | "busy", "space", "account", "calendar", "name" }]`.
//!
//! Feature doc: docs/features/24-live-sync.md, docs/features/25-busy-holds-and-export.md

use std::collections::{HashMap, HashSet};

use jiff::tz::TimeZone;
use serde::Deserialize;
use tauri::AppHandle;
use timestack_calendar::{caldav, google, graph, ics};
use timestack_core::mirror::{self, Copied};
use timestack_core::{Account, AccountKind, CalendarId, Item};

use crate::sync::with_store;

/// One mirror from settings.
#[derive(Clone, Debug, Deserialize)]
pub struct Mirror {
    /// Its ID.
    pub id: String,
    /// `live` or `busy`.
    pub kind: String,
    /// The space copied.
    pub space: String,
    /// The account written to.
    pub account: String,
    /// The provider's calendar: Google or Graph ID, or CalDAV address.
    pub calendar: String,
}

/// Mirrors in settings.
pub fn mirrors(app: &AppHandle) -> Vec<Mirror> {
    with_store(app, |s| s.settings())
        .ok()
        .and_then(|v| v.get("mirrors").cloned())
        .and_then(|m| serde_json::from_value(m).ok())
        .unwrap_or_default()
}

/// Provider calendars that hold live copies: not read back into TimeStack.
pub fn live_targets(app: &AppHandle) -> HashSet<String> {
    mirrors(app).into_iter().filter(|m| m.kind == "live").map(|m| m.calendar).collect()
}

/// Makes the "TimeStack · Space" calendar at Google or Microsoft.
pub async fn create_calendar(app: &AppHandle, account: &Account, name: &str) -> Result<String, String> {
    let token = crate::providers::access_token(app, account).await?;
    let base = crate::providers::calendar_base(account.kind);
    match account.kind {
        AccountKind::Google => google::Client::with_http(crate::net::api(app), &token, &base)
            .map_err(|e| e.to_string())?
            .create_calendar(name)
            .await
            .map_err(|e| e.to_string()),
        AccountKind::Microsoft => graph::Client::with_http(crate::net::api(app), &token, &base)
            .map_err(|e| e.to_string())?
            .create_calendar(name)
            .await
            .map_err(|e| e.to_string()),
        _ => Err("Pick one of the account's calendars instead.".to_owned()),
    }
}

/// One run at a time: two at once would both write the same new copies.
static RUNNING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Brings every mirror up to date. Returns the problems.
pub async fn run(app: &AppHandle) -> Vec<String> {
    let _one = RUNNING.lock().await;
    let mut problems = Vec::new();
    for m in mirrors(app) {
        if let Err(e) = run_one(app, &m).await {
            tracing::warn!(mirror = %m.id, "copy: {e}");
            problems.push(e);
        }
    }
    problems
}

fn source(app: &AppHandle, m: &Mirror) -> Result<Vec<(String, Item)>, String> {
    let busy = m.kind == "busy";
    let today = jiff::ZonedDateTime::now().date();
    let (from, to) = (today.saturating_sub(jiff::Span::new().days(7)), today.saturating_add(jiff::Span::new().days(90)));
    let calendars = with_store(app, |s| s.calendars())?;
    let space_of =
        |it: &Item| it.space.clone().or_else(|| calendars.iter().find(|c| c.id == it.calendar).and_then(|c| c.space.clone()));
    let items = with_store(app, |s| s.items_between(from, to))?;
    Ok(items
        .into_iter()
        .filter(|it| mirror::wanted(it, busy) && space_of(it).is_some_and(|s| s.as_str() == m.space))
        // Live sync copies TimeStack's own events; holds copy every calendar of the space.
        .filter(|it| busy || it.calendar.as_str() == CalendarId::LOCAL)
        .map(|it| (format!("{}@{}", it.series.as_ref().unwrap_or(&it.id), it.date), it))
        .collect())
}

async fn run_one(app: &AppHandle, m: &Mirror) -> Result<(), String> {
    let busy = m.kind == "busy";
    let account = with_store(app, |s| s.accounts())?
        .into_iter()
        .find(|a| a.id.as_str() == m.account)
        .ok_or_else(|| "The account of a copy is gone.".to_owned())?;
    let items = source(app, m)?;
    let key = format!("mirror:{}", m.id);
    let written: HashMap<String, Copied> =
        with_store(app, |s| s.meta(&key))?.and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default();
    let prints: Vec<(String, String)> = items.iter().map(|(k, it)| (k.clone(), mirror::fingerprint(it, busy))).collect();
    let plan = mirror::plan(&prints, &written);
    if plan.create.is_empty() && plan.update.is_empty() && plan.delete.is_empty() {
        return Ok(());
    }
    let by_key: HashMap<&String, &Item> = items.iter().map(|(k, it)| (k, it)).collect();
    let mut out = written.clone();
    let writer = Writer::new(app, &account, &m.calendar).await?;
    for k in &plan.create {
        let Some(it) = by_key.get(k) else { continue };
        let remote = writer.put(None, &mirror::copy_of(it, busy)).await?;
        out.insert(k.clone(), Copied { remote, print: mirror::fingerprint(it, busy) });
    }
    for (k, remote) in &plan.update {
        let Some(it) = by_key.get(k) else { continue };
        let remote = writer.put(Some(remote), &mirror::copy_of(it, busy)).await?;
        out.insert(k.clone(), Copied { remote, print: mirror::fingerprint(it, busy) });
    }
    for (k, remote) in &plan.delete {
        writer.delete(remote).await?;
        out.remove(k);
    }
    with_store(app, |s| s.set_meta(&key, Some(&serde_json::to_string(&out).unwrap_or_default())))?;
    Ok(())
}

/// Writes copies to one provider calendar.
enum Writer {
    Google(google::Client, String),
    Graph(graph::Client, String),
    CalDav(caldav::Client, url::Url),
}

impl Writer {
    async fn new(app: &AppHandle, account: &Account, calendar: &str) -> Result<Self, String> {
        match account.kind {
            AccountKind::Google | AccountKind::Microsoft => {
                let token = crate::providers::access_token(app, account).await?;
                let base = crate::providers::calendar_base(account.kind);
                Ok(if account.kind == AccountKind::Google {
                    Self::Google(
                        google::Client::with_http(crate::net::api(app), &token, &base).map_err(|e| e.to_string())?,
                        calendar.to_owned(),
                    )
                } else {
                    Self::Graph(
                        graph::Client::with_http(crate::net::api(app), &token, &base).map_err(|e| e.to_string())?,
                        calendar.to_owned(),
                    )
                })
            }
            AccountKind::CalDav => {
                Ok(Self::CalDav(crate::sync::caldav_client(app, account)?, url::Url::parse(calendar).map_err(|e| e.to_string())?))
            }
            _ => Err("Copies go to Google, Microsoft or CalDAV calendars.".to_owned()),
        }
    }

    /// Creates or changes a copy; returns its provider ID.
    async fn put(&self, remote: Option<&String>, it: &Item) -> Result<String, String> {
        let tz = TimeZone::system();
        match self {
            Self::Google(c, cal) => {
                Ok(c.put(cal, remote.map(String::as_str), "", &google::body(it, &tz)).await.map_err(|e| e.to_string())?.id)
            }
            Self::Graph(c, cal) => {
                Ok(c.put(cal, remote.map(String::as_str), &graph::body(it, &tz)).await.map_err(|e| e.to_string())?.id)
            }
            Self::CalDav(c, cal) => {
                let href = match remote {
                    Some(r) => url::Url::parse(r).map_err(|e| e.to_string())?,
                    None => cal
                        .join(&format!("timestack-{}-{}.ics", it.series.as_ref().unwrap_or(&it.id), it.date))
                        .map_err(|e| e.to_string())?,
                };
                let uid = href.path().rsplit('/').next().unwrap_or("copy").trim_end_matches(".ics").to_owned();
                let out = ics::Out {
                    uid: &uid,
                    summary: &it.title,
                    location: &it.location,
                    description: &it.notes,
                    date: it.date,
                    end_date: it.end_date,
                    times: it.start.zip(it.end),
                    rrule: None,
                    exdates: &[],
                    url: "",
                    organizer: "",
                    guests: &[],
                };
                let text = ics::write(&[out], &tz, jiff::ZonedDateTime::now().datetime());
                // Overwrite our own copy whatever its version (If-None-Match only for new ones).
                let etag = if remote.is_some() { Some("*") } else { None };
                c.put(&href, text, etag).await.map_err(|e| e.to_string())?;
                Ok(href.to_string())
            }
        }
    }

    async fn delete(&self, remote: &str) -> Result<(), String> {
        match self {
            Self::Google(c, cal) => c.delete(cal, remote).await.map_err(|e| e.to_string()),
            Self::Graph(c, _) => c.delete(remote).await.map_err(|e| e.to_string()),
            Self::CalDav(c, _) => {
                c.delete(&url::Url::parse(remote).map_err(|e| e.to_string())?, "").await.map_err(|e| e.to_string())
            }
        }
    }
}

/// A space's events (or all), from a year ago to two years ahead, as .ics text.
pub fn ics_text(app: &AppHandle, space: Option<&str>) -> Result<String, String> {
    let today = jiff::ZonedDateTime::now().date();
    let (from, to) = (today.saturating_sub(jiff::Span::new().days(365)), today.saturating_add(jiff::Span::new().days(730)));
    let calendars = with_store(app, |s| s.calendars())?;
    let items: Vec<Item> = with_store(app, |s| s.items_between(from, to))?
        .into_iter()
        .filter(|it| it.notes != mirror::HOLD_NOTE)
        // Birthdays come from the address book and stay on this PC.
        .filter(|it| it.calendar.as_str() != timestack_store::BIRTHDAYS)
        .filter(|it| {
            let sp = it.space.clone().or_else(|| calendars.iter().find(|c| c.id == it.calendar).and_then(|c| c.space.clone()));
            space.is_none_or(|want| sp.is_some_and(|s| s.as_str() == want))
        })
        .collect();
    let outs: Vec<ics::Out<'_>> = items
        .iter()
        .map(|it| ics::Out {
            uid: it.remote.as_ref().map_or(it.id.as_str(), |r| r.uid.as_str()),
            summary: &it.title,
            location: &it.location,
            description: &it.notes,
            date: it.date,
            end_date: it.end_date,
            times: it.start.zip(it.end),
            rrule: None,
            exdates: &[],
            url: &it.meeting,
            // Copies and exports never carry the guests.
            organizer: "",
            guests: &[],
        })
        .collect();
    Ok(ics::write(&outs, &TimeZone::system(), jiff::ZonedDateTime::now().datetime()))
}

/// Writes a space's events (or all) to an .ics file in Downloads; returns its path.
pub fn export(app: &AppHandle, space: Option<&str>) -> Result<std::path::PathBuf, String> {
    let text = ics_text(app, space)?;
    let today = jiff::ZonedDateTime::now().date();
    let spaces = with_store(app, |s| s.spaces())?;
    let name =
        space.and_then(|s| spaces.iter().find(|x| x.id.as_str() == s)).map_or_else(|| "All".to_owned(), |s| s.name.clone());
    let safe: String = name.chars().filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-').collect();
    let path = crate::paths::downloads().join(format!("TimeStack - {safe} - {today}.ics"));
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    Ok(path)
}
