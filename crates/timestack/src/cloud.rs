//! TimeStack account and devices: signs in to your own sync server, keeps
//! TimeStack's own data the same on every device (the change log, pushed
//! and pulled every 2 minutes), publishes subscribe links for spaces, and
//! runs the booking page (free windows up, requests back as events).
//!
//! Feature doc: docs/features/32-accounts-and-devices.md

use std::time::Duration;

use serde::Serialize;
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager};
use timestack_core::day::{Span, free_gaps};
use timestack_core::{CalendarId, Id, Item, SpaceId};
use timestack_store::cloud::Shared;

use crate::app::AppState;
use crate::sync::with_store;

const TOKEN: &str = "TimeStack/cloud-token";
/// Settings that belong to one PC and never sync.
const DEVICE_KEYS: [&str; 17] = [
    "autostart",
    "startMode",
    "onClose",
    "keepReady",
    "backupDir",
    "backupAuto",
    "backupEvery",
    "backupKeep",
    "mirrors",
    "updates",
    "beta",
    "jumplist",
    "mcpOn",
    "sigs",
    "welcomed",
    "appLock",
    "lockAfter",
];

/// What Settings › Devices shows.
#[derive(Clone, Debug, Serialize)]
pub struct Status {
    /// The server, when signed in.
    pub url: Option<String>,
    /// The account's email.
    pub email: Option<String>,
    /// The last sync (Unix ms).
    pub last: Option<i64>,
}

fn meta(app: &AppHandle, key: &str) -> Option<String> {
    with_store(app, |s| s.meta(key)).ok().flatten()
}

fn set_meta(app: &AppHandle, key: &str, value: Option<&str>) {
    let _ = with_store(app, |s| s.set_meta(key, value));
}

fn token(app: &AppHandle) -> Option<String> {
    app.state::<AppState>().secrets.get(TOKEN).ok().flatten()
}

fn device(app: &AppHandle) -> String {
    app.state::<AppState>().store.lock().map(|s| s.device().to_owned()).unwrap_or_default()
}

/// Whether the password and token may be sent to the sync server at `url`:
/// HTTPS, or HTTP only to this PC or a home-network address written as an
/// address, and no user name or password in the address.
fn server_ok(url: &str) -> Result<(), String> {
    let u = url::Url::parse(url).map_err(|_| "Type the server address, starting with https://.".to_owned())?;
    if !u.username().is_empty() || u.password().is_some() {
        return Err("Leave the email and password out of the server address; they have their own fields.".to_owned());
    }
    let host = u.host_str().unwrap_or_default();
    match u.scheme() {
        "https" => Ok(()),
        "http" if timestack_core::net::is_private(host) => Ok(()),
        "http" => Err("Use https:// for a sync server outside your home network, so your password and data are sent encrypted. http:// works only with a home-network address, such as the server's IP address.".to_owned()),
        _ => Err("Type the server address, starting with https://.".to_owned()),
    }
}

fn http() -> Result<reqwest::Client, String> {
    reqwest::Client::builder().timeout(Duration::from_secs(30)).build().map_err(|e| e.to_string())
}

async fn answer(resp: reqwest::Response) -> Result<Value, String> {
    let status = resp.status();
    let text = resp.text().await.map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if status.is_success() {
        return Ok(v);
    }
    Err(v
        .get("error")
        .and_then(Value::as_str)
        .map_or_else(|| format!("The sync server answered {}.", status.as_u16()), str::to_owned))
}

/// The sign-in state.
pub fn status(app: &AppHandle) -> Status {
    let signed = token(app).is_some();
    Status {
        url: meta(app, "cloud:url").filter(|_| signed),
        email: meta(app, "cloud:email").filter(|_| signed),
        last: meta(app, "cloud:last").and_then(|v| v.parse().ok()),
    }
}

/// Signs in, or creates the account first. Sends this PC's data on the next sync.
pub async fn sign_in(app: &AppHandle, url: &str, email: &str, password: &str, create: bool) -> Result<(), String> {
    let url = url.trim().trim_end_matches('/');
    server_ok(url)?;
    let name = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "This PC".to_owned());
    let body = json!({ "email": email.trim(), "password": password, "device": device(app), "name": name });
    let path = if create { "signup" } else { "signin" };
    let v = answer(
        http()?
            .post(format!("{url}/v1/{path}"))
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("The sync server cannot be reached: {e}"))?,
    )
    .await?;
    let token = v.get("token").and_then(Value::as_str).ok_or_else(|| "The sync server did not answer as expected.".to_owned())?;
    app.state::<AppState>().secrets.set(TOKEN, token).map_err(|e| e.to_string())?;
    set_meta(app, "cloud:url", Some(url));
    set_meta(app, "cloud:email", Some(email.trim()));
    set_meta(app, "cloud:pushed", Some("0"));
    set_meta(app, "cloud:pulled", Some("0"));
    Ok(())
}

/// Signs this PC out (or another device, by its ID).
pub async fn sign_out(app: &AppHandle, other: Option<&str>) -> Result<(), String> {
    let (url, tok) = signed(app)?;
    let dev = other.map_or_else(|| device(app), str::to_owned);
    let _ = http()?.delete(format!("{url}/v1/devices/{dev}")).bearer_auth(&tok).send().await;
    if other.is_none() {
        let _ = app.state::<AppState>().secrets.delete(TOKEN);
        set_meta(app, "cloud:last", None);
    }
    Ok(())
}

fn signed(app: &AppHandle) -> Result<(String, String), String> {
    match (meta(app, "cloud:url"), token(app)) {
        (Some(u), Some(t)) => server_ok(&u).map(|()| (u, t)),
        _ => Err("Sign in to your TimeStack account first.".to_owned()),
    }
}

/// The account's devices.
pub async fn devices(app: &AppHandle) -> Result<Value, String> {
    let (url, tok) = signed(app)?;
    answer(http()?.get(format!("{url}/v1/devices")).bearer_auth(&tok).send().await.map_err(|e| e.to_string())?).await
}

/// Keeps this PC's own settings when settings arrive from another device.
fn keep_device_settings(app: &AppHandle, c: &mut Shared) {
    let (Some(d), Ok(local)) = (c.data.as_deref(), with_store(app, |s| s.settings())) else { return };
    let Ok(mut remote) = serde_json::from_str::<Value>(d) else { return };
    if let Some(obj) = remote.as_object_mut() {
        for k in DEVICE_KEYS {
            match local.get(k) {
                Some(v) => {
                    obj.insert(k.to_owned(), v.clone());
                }
                None => {
                    obj.remove(k);
                }
            }
        }
    }
    c.data = Some(remote.to_string());
}

/// One sync: push this PC's changes, pull the others', refresh subscribe
/// links and the booking page, and take booking requests. Returns how many
/// changes arrived.
pub async fn sync(app: &AppHandle) -> Result<usize, String> {
    let (url, tok) = signed(app)?;
    let client = http()?;
    let me = device(app);
    push(app, &client, &url, &tok).await?;
    // Pull.
    let mut applied = 0;
    loop {
        let pulled: i64 = meta(app, "cloud:pulled").and_then(|v| v.parse().ok()).unwrap_or(0);
        let v = answer(
            client.get(format!("{url}/v1/changes?since={pulled}")).bearer_auth(&tok).send().await.map_err(|e| e.to_string())?,
        )
        .await?;
        let list = v.get("changes").and_then(Value::as_array).cloned().unwrap_or_default();
        for c in &list {
            if c.get("device").and_then(Value::as_str) == Some(me.as_str()) {
                continue;
            }
            let Ok(mut change) = serde_json::from_value::<Shared>(c.clone()) else { continue };
            if change.entity == "settings" {
                keep_device_settings(app, &mut change);
            }
            let from = c.get("device").and_then(Value::as_str).unwrap_or("other");
            if with_store(app, |s| s.apply_remote(&change, from))? {
                applied += 1;
            }
        }
        let last = v.get("last").and_then(Value::as_i64).unwrap_or(pulled);
        set_meta(app, "cloud:pulled", Some(&last.to_string()));
        if list.len() < 1000 {
            break;
        }
    }
    let booked = sharing(app, &client, &url, &tok).await.unwrap_or_else(|e| {
        tracing::warn!("sharing: {e}");
        0
    });
    if booked > 0 {
        // Bookings became events: other devices get them now, not at the next sync.
        push(app, &client, &url, &tok).await?;
    }
    set_meta(app, "cloud:last", Some(&jiff::Timestamp::now().as_millisecond().to_string()));
    if applied + booked > 0 {
        let _ = app.emit("data-changed", ());
    }
    Ok(applied)
}

/// Sends this PC's changes since the last push.
async fn push(app: &AppHandle, client: &reqwest::Client, url: &str, tok: &str) -> Result<(), String> {
    loop {
        let pushed: i64 = meta(app, "cloud:pushed").and_then(|v| v.parse().ok()).unwrap_or(0);
        let (changes, last) = with_store(app, |s| s.shared_since(pushed, 500))?;
        if last == pushed {
            return Ok(());
        }
        if !changes.is_empty() {
            let resp = client
                .post(format!("{url}/v1/changes"))
                .bearer_auth(tok)
                .json(&json!({ "changes": changes }))
                .send()
                .await
                .map_err(|e| e.to_string())?;
            answer(resp).await?;
        }
        set_meta(app, "cloud:pushed", Some(&last.to_string()));
    }
}

fn settings(app: &AppHandle) -> Value {
    with_store(app, |s| s.settings()).unwrap_or_default()
}

/// Publishes (or stops) a space's subscribe link; returns its address.
pub async fn feed(app: &AppHandle, space: &str, on: bool) -> Result<Option<String>, String> {
    let (url, tok) = signed(app)?;
    let client = http()?;
    if !on {
        let _ = client.delete(format!("{url}/v1/feeds/{space}")).bearer_auth(&tok).send().await;
        return Ok(None);
    }
    let ics = crate::mirror::ics_text(app, Some(space))?;
    let v = answer(
        client.put(format!("{url}/v1/feeds/{space}")).bearer_auth(&tok).body(ics).send().await.map_err(|e| e.to_string())?,
    )
    .await?;
    Ok(v.get("path").and_then(Value::as_str).map(|p| format!("{url}/{p}")))
}

/// Free windows of a space for the next two weeks, in local time.
fn windows(app: &AppHandle, space: &str) -> Result<Vec<Value>, String> {
    let spaces = with_store(app, |s| s.spaces())?;
    let sp = spaces.iter().find(|s| s.id.as_str() == space).ok_or_else(|| "The booking page's space is gone.".to_owned())?;
    let now = jiff::ZonedDateTime::now();
    let today = now.date();
    let minute_now = u16::try_from(now.hour() * 60 + now.minute()).unwrap_or(0);
    let mut out = Vec::new();
    for d in 0..14 {
        let date = today.saturating_add(jiff::Span::new().days(d));
        let Some(hours) = sp.schedule.on(usize::from(date.weekday().to_sunday_zero_offset().unsigned_abs())) else { continue };
        let busy: Vec<Span> = with_store(app, |s| s.items_between(date, date))?
            .iter()
            .filter(|i| i.kind != timestack_core::ItemKind::Task)
            .filter_map(|i| i.start.zip(i.end).map(|(from, to)| Span { from, to }))
            .collect();
        let from = if d == 0 { hours.from.max(minute_now.div_ceil(30) * 30) } else { hours.from };
        for g in free_gaps(&busy, from, hours.to, 30) {
            out.push(json!({ "date": date.to_string(), "from": g.from, "to": g.to }));
        }
    }
    Ok(out)
}

/// Subscribe links and the booking page; returns how many bookings arrived.
async fn sharing(app: &AppHandle, client: &reqwest::Client, url: &str, tok: &str) -> Result<usize, String> {
    let st = settings(app);
    if let Some(feeds) = st.get("feeds").and_then(Value::as_object) {
        for space in feeds.keys() {
            let ics = crate::mirror::ics_text(app, Some(space))?;
            let _ = client.put(format!("{url}/v1/feeds/{space}")).bearer_auth(tok).body(ics).send().await;
        }
    }
    let Some(b) = st.get("booking").filter(|b| b.get("on").and_then(Value::as_bool) == Some(true)) else { return Ok(0) };
    let space = b.get("space").and_then(Value::as_str).unwrap_or("work").to_owned();
    let body = json!({
        "slug": b.get("slug").and_then(Value::as_str).unwrap_or_default(),
        "title": b.get("title").and_then(Value::as_str).unwrap_or("Book a time"),
        "tz": jiff::tz::TimeZone::system().iana_name().unwrap_or("local time"),
        "minutes": b.get("minutes").cloned().unwrap_or_else(|| json!([30])),
        "windows": windows(app, &space)?,
    });
    answer(client.put(format!("{url}/v1/booking")).bearer_auth(tok).json(&body).send().await.map_err(|e| e.to_string())?).await?;
    let list = answer(client.get(format!("{url}/v1/bookings")).bearer_auth(tok).send().await.map_err(|e| e.to_string())?).await?;
    let mut n = 0;
    for r in list.as_array().cloned().unwrap_or_default() {
        let get = |k: &str| r.get(k).and_then(Value::as_str).unwrap_or_default().to_owned();
        let num = |k: &str| r.get(k).and_then(Value::as_i64).and_then(|v| u16::try_from(v).ok()).unwrap_or(0);
        let Ok(date) = get("date").parse::<jiff::civil::Date>() else { continue };
        let (start, minutes) = (num("start"), num("minutes"));
        let mut it = Item::new(
            Id::generate().map_err(|e| e.to_string())?,
            format!("Meeting with {}", get("name")),
            CalendarId::local(),
            date,
        );
        it.start = Some(start);
        it.end = Some(start.saturating_add(minutes).min(1440));
        it.space = Some(SpaceId::new(&space));
        it.notes = format!(
            "Booked on your booking page by {} <{}>.{}",
            get("name"),
            get("email"),
            if get("note").is_empty() { String::new() } else { format!("\n\n{}", get("note")) }
        );
        with_store(app, |s| s.put_item(&it))?;
        let id = r.get("id").and_then(Value::as_i64).unwrap_or_default();
        let _ = client.delete(format!("{url}/v1/bookings/{id}")).bearer_auth(tok).send().await;
        crate::reminders::show(
            app,
            crate::reminders::timestack_win_xml(
                &it.title,
                &format!("{date}, booked by {}", get("name")),
                "timestack://today",
                &[],
                false,
            ),
        );
        n += 1;
    }
    Ok(n)
}
