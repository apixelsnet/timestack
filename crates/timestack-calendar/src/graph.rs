//! Microsoft Graph calendars: the list, changes through delta links, and
//! writes.
//!
//! Feature doc: docs/features/05-microsoft.md

use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;
use serde::Deserialize;
use timestack_core::{CalendarId, Id, Item, Remote};

use crate::map::item_id;
use crate::{CalendarError, Result, USER_AGENT};

/// The API's base address; tests point it at a mock server.
pub const BASE: &str = "https://graph.microsoft.com/v1.0/";

/// A calendar.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MsCalendar {
    /// Its ID.
    pub id: String,
    /// Its name.
    #[serde(default)]
    pub name: String,
    /// Its color, `#RRGGBB`, when set.
    #[serde(default)]
    pub hex_color: Option<String>,
    /// Whether events can be changed.
    #[serde(default)]
    pub can_edit: bool,
}

/// A moment with its zone (asked for in UTC).
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MsTime {
    /// `2026-11-24T12:00:00.0000000`.
    #[serde(default)]
    pub date_time: String,
    /// The zone of `date_time`.
    #[serde(default)]
    pub time_zone: String,
}

/// A place.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MsLocation {
    /// Its name.
    #[serde(default)]
    pub display_name: String,
}

/// An event, or a removal (`@removed`) in a delta page.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MsEvent {
    /// Its ID.
    pub id: String,
    /// Title.
    #[serde(default)]
    pub subject: String,
    /// Notes, the first part of the body.
    #[serde(default)]
    pub body_preview: String,
    /// Place.
    #[serde(default)]
    pub location: MsLocation,
    /// Start.
    #[serde(default)]
    pub start: MsTime,
    /// End.
    #[serde(default)]
    pub end: MsTime,
    /// All day.
    #[serde(default)]
    pub is_all_day: bool,
    /// Cancelled.
    #[serde(default)]
    pub is_cancelled: bool,
    /// singleInstance, occurrence, exception or seriesMaster.
    #[serde(default, rename = "type")]
    pub kind: String,
    /// For an occurrence or exception: the series it belongs to.
    #[serde(default)]
    pub series_master_id: Option<String>,
    /// Version.
    #[serde(default)]
    pub change_key: String,
    /// Present when the event was removed.
    #[serde(default, rename = "@removed")]
    pub removed: Option<serde_json::Value>,
    /// The Teams call, when the event has one.
    #[serde(default)]
    pub online_meeting: Option<MsOnlineMeeting>,
}

/// An event's online meeting.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MsOnlineMeeting {
    /// The link to join.
    #[serde(default)]
    pub join_url: String,
}

#[derive(Deserialize)]
struct Page<T> {
    #[serde(default = "Vec::new")]
    value: Vec<T>,
    #[serde(default, rename = "@odata.nextLink")]
    next: Option<String>,
    #[serde(default, rename = "@odata.deltaLink")]
    delta: Option<String>,
}

/// Changes since the last delta link.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Delta {
    /// Events new or changed.
    pub changed: Vec<MsEvent>,
    /// IDs of events removed.
    pub removed: Vec<String>,
    /// The link for the next sync.
    pub link: String,
}

fn moment(t: &MsTime, all_day: bool, tz: &TimeZone) -> Option<(Date, Option<u16>)> {
    let raw = t.date_time.split('.').next()?;
    let dt: DateTime = raw.parse().ok()?;
    if all_day {
        return Some((dt.date(), None));
    }
    let zone = if t.time_zone.is_empty() || t.time_zone == "UTC" {
        TimeZone::UTC
    } else {
        crate::ics::zone(&t.time_zone).unwrap_or(TimeZone::UTC)
    };
    let local = tz.to_datetime(zone.to_timestamp(dt).ok()?);
    let m = u16::try_from(i32::from(local.hour()) * 60 + i32::from(local.minute())).ok()?;
    Some((local.date(), Some(m)))
}

/// An event as an item of `cal`; `None` for cancelled events and series masters.
#[must_use]
pub fn to_item(ev: &MsEvent, cal: &CalendarId, tz: &TimeZone) -> Option<Item> {
    if ev.is_cancelled || ev.kind == "seriesMaster" || ev.removed.is_some() {
        return None;
    }
    let (date, start) = moment(&ev.start, ev.is_all_day, tz)?;
    let end = moment(&ev.end, ev.is_all_day, tz);
    let title = if ev.subject.is_empty() { "(No title)" } else { ev.subject.as_str() };
    let mut it = Item::new(Id::from_string(item_id(cal, &ev.id)), title, cal.clone(), date);
    it.location.clone_from(&ev.location.display_name);
    let (notes, joined) = timestack_core::meeting::split_notes(&ev.body_preview);
    it.notes = notes.chars().take(4000).collect();
    it.meeting =
        ev.online_meeting.as_ref().and_then(|m| timestack_core::meeting::checked(&m.join_url)).or(joined).unwrap_or_default();
    match (start, end) {
        (Some(s), Some((ed, em))) => {
            it.start = Some(s);
            it.end = Some(if ed > date { 1440 } else { em.unwrap_or(s).max(s) });
        }
        (None, Some((ed, None))) => {
            let last = ed.saturating_sub(jiff::Span::new().days(1));
            if last > date {
                it.end_date = Some(last);
            }
        }
        _ => it.start = start,
    }
    let recurring = ev.kind == "occurrence" || ev.kind == "exception";
    let series = if recurring { ev.series_master_id.clone().unwrap_or_default() } else { String::new() };
    it.remote = Some(Remote { uid: ev.id.clone(), href: String::new(), etag: ev.change_key.clone(), recurring, series });
    Some(it)
}

/// A Graph connection with an access token.
pub struct Client {
    http: reqwest::Client,
    base: url::Url,
    token: String,
}

impl Client {
    /// A client for one access token.
    ///
    /// # Errors
    /// When the HTTP client cannot start or `base` is not a URL.
    pub fn new(token: &str, base: &str) -> Result<Self> {
        let http = reqwest::Client::builder().timeout(std::time::Duration::from_secs(30)).build()?;
        Self::with_http(http, token, base)
    }

    /// A client for one access token over a shared HTTP client, which
    /// keeps its connections between syncs. The token goes on each request,
    /// never on `http`, so one `http` can serve every account.
    ///
    /// # Errors
    /// When `base` is not a URL.
    pub fn with_http(http: reqwest::Client, token: &str, base: &str) -> Result<Self> {
        Ok(Self { http, base: url::Url::parse(base)?, token: token.to_owned() })
    }

    async fn get<T: serde::de::DeserializeOwned>(&self, url: url::Url) -> Result<T> {
        let resp = self
            .http
            .get(url)
            .bearer_auth(&self.token)
            .header(reqwest::header::USER_AGENT, USER_AGENT)
            .header("Prefer", "outlook.timezone=\"UTC\", odata.maxpagesize=200")
            .send()
            .await?;
        match resp.status().as_u16() {
            401 | 403 => Err(CalendarError::Auth),
            410 => Err(CalendarError::Status(410)),
            s if !(200..300).contains(&s) => Err(CalendarError::Status(s)),
            _ => Ok(serde_json::from_str(&crate::read_text(resp, crate::MAX_JSON_BYTES).await?)?),
        }
    }

    /// The signed-in person's email address.
    ///
    /// # Errors
    /// When the token is refused.
    pub async fn me(&self) -> Result<String> {
        let v: serde_json::Value = self.get(self.base.join("me")?).await?;
        Ok(v.get("mail")
            .and_then(|m| m.as_str())
            .or_else(|| v.get("userPrincipalName").and_then(|m| m.as_str()))
            .unwrap_or_default()
            .to_owned())
    }

    /// Reads one event, such as the series a time belongs to.
    ///
    /// # Errors
    /// When the token is refused or the event is not there.
    pub async fn event(&self, event_id: &str) -> Result<MsEvent> {
        self.get(self.base.join(&format!("me/events/{event_id}"))?).await
    }

    /// The calendars.
    ///
    /// # Errors
    /// When the token is refused or the server cannot be reached.
    pub async fn calendars(&self) -> Result<Vec<MsCalendar>> {
        let p: Page<MsCalendar> = self.get(self.base.join("me/calendars")?).await?;
        Ok(p.value)
    }

    /// Changes to a calendar's events between two moments: from scratch when
    /// `link` is `None`, else since that delta link. A 410 answer means the
    /// link expired; start again without it.
    ///
    /// # Errors
    /// When the token is refused or the server cannot be reached.
    pub async fn delta(&self, calendar: &str, start: &str, end: &str, link: Option<&str>) -> Result<Delta> {
        let mut url = match link {
            Some(l) => crate::same_origin(&self.base, l)?,
            None => {
                let mut u = self.base.join(&format!("me/calendars/{calendar}/calendarView/delta"))?;
                u.query_pairs_mut().append_pair("startDateTime", start).append_pair("endDateTime", end);
                u
            }
        };
        let mut out = Delta::default();
        loop {
            let p: Page<MsEvent> = self.get(url).await?;
            for ev in p.value {
                if ev.removed.is_some() {
                    out.removed.push(ev.id);
                } else {
                    out.changed.push(ev);
                }
            }
            match (p.next, p.delta) {
                (Some(n), _) => url = crate::same_origin(&self.base, &n)?,
                (None, Some(d)) => {
                    out.link = d;
                    return Ok(out);
                }
                (None, None) => return Err(CalendarError::Parse("no delta link".into())),
            }
        }
    }

    /// Writes an event; a new one in `calendar` when `event_id` is `None`.
    ///
    /// # Errors
    /// When the server refuses.
    pub async fn put(&self, calendar: &str, event_id: Option<&str>, body: &serde_json::Value) -> Result<MsEvent> {
        let req = match event_id {
            Some(id) => self.http.patch(self.base.join(&format!("me/events/{id}"))?),
            None => self.http.post(self.base.join(&format!("me/calendars/{calendar}/events"))?),
        };
        let resp = req.bearer_auth(&self.token).header(reqwest::header::USER_AGENT, USER_AGENT).json(body).send().await?;
        match resp.status().as_u16() {
            401 | 403 => Err(CalendarError::Auth),
            409 | 412 => Err(CalendarError::Conflict),
            s if !(200..300).contains(&s) => Err(CalendarError::Status(s)),
            _ => Ok(serde_json::from_str(&crate::read_text(resp, crate::MAX_JSON_BYTES).await?)?),
        }
    }

    /// Makes a new calendar; returns its ID.
    ///
    /// # Errors
    /// When the token is refused.
    pub async fn create_calendar(&self, name: &str) -> Result<String> {
        let resp = self
            .http
            .post(self.base.join("me/calendars")?)
            .bearer_auth(&self.token)
            .header(reqwest::header::USER_AGENT, USER_AGENT)
            .json(&serde_json::json!({ "name": name }))
            .send()
            .await?;
        match resp.status().as_u16() {
            401 | 403 => Err(CalendarError::Auth),
            s if !(200..300).contains(&s) => Err(CalendarError::Status(s)),
            _ => {
                let v: serde_json::Value = serde_json::from_str(&crate::read_text(resp, crate::MAX_JSON_BYTES).await?)?;
                Ok(v.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_owned())
            }
        }
    }

    /// Deletes an event.
    ///
    /// # Errors
    /// When the server refuses; an event already gone is not an error.
    pub async fn delete(&self, event_id: &str) -> Result<()> {
        let resp = self
            .http
            .delete(self.base.join(&format!("me/events/{event_id}"))?)
            .bearer_auth(&self.token)
            .header(reqwest::header::USER_AGENT, USER_AGENT)
            .send()
            .await?;
        match resp.status().as_u16() {
            401 | 403 => Err(CalendarError::Auth),
            s if (200..300).contains(&s) || s == 404 => Ok(()),
            s => Err(CalendarError::Status(s)),
        }
    }
}

/// The JSON body for an item, in UTC from `tz`.
#[must_use]
pub fn body(item: &Item, tz: &TimeZone) -> serde_json::Value {
    let utc = |d: Date, m: u16| {
        let dt = d.at(i8::try_from(m / 60).unwrap_or(0), i8::try_from(m % 60).unwrap_or(0), 0, 0);
        tz.to_timestamp(dt).map(|t| TimeZone::UTC.to_datetime(t).strftime("%Y-%m-%dT%H:%M:%S").to_string()).unwrap_or_default()
    };
    let (start, end, all_day) = match (item.start, item.end) {
        (Some(s), Some(e)) => {
            let end = if e >= 1440 { utc(item.date.saturating_add(jiff::Span::new().days(1)), 0) } else { utc(item.date, e) };
            (utc(item.date, s), end, false)
        }
        _ => {
            let last = item.end_date.unwrap_or(item.date).saturating_add(jiff::Span::new().days(1));
            (format!("{}T00:00:00", item.date), format!("{last}T00:00:00"), true)
        }
    };
    let zone = if all_day { tz.iana_name().unwrap_or("UTC").to_owned() } else { "UTC".to_owned() };
    // A Teams link Outlook made is the event's own; any other link goes in the notes for the people invited.
    let teams = timestack_core::meeting::service(&item.meeting) == "Teams";
    let notes = if teams { item.notes.clone() } else { timestack_core::meeting::notes_with_link(&item.notes, &item.meeting) };
    let mut b = serde_json::json!({
        "subject": item.title,
        "body": { "contentType": "text", "content": notes },
        "location": { "displayName": item.location },
        "isAllDay": all_day,
        "start": { "dateTime": start, "timeZone": zone },
        "end": { "dateTime": end, "timeZone": zone },
    });
    if item.meeting_new == Some(timestack_core::MeetingKind::Teams) && item.meeting.is_empty() {
        b["isOnlineMeeting"] = serde_json::json!(true);
        b["onlineMeetingProvider"] = serde_json::json!("teamsForBusiness");
    }
    b
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    use jiff::civil::date;

    use super::*;

    fn serve(pages: Vec<(&'static str, String)>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}/", listener.local_addr().unwrap());
        let me = base.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut s = stream.unwrap();
                let mut buf = vec![0u8; 65536];
                let n = s.read(&mut buf).unwrap();
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let line = req.lines().next().unwrap_or("").to_owned();
                let body = pages
                    .iter()
                    .find(|(p, _)| line.contains(p))
                    .map_or_else(|| "{}".to_owned(), |(_, b)| b.replace("{BASE}", &me));
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                s.write_all(resp.as_bytes()).unwrap();
            }
        });
        base
    }

    #[tokio::test]
    async fn delta_pages_removals_and_items() {
        let page2 = "{BASE}page2";
        let base = serve(vec![
            ("GET /me ", r#"{"mail":"ana@contoso.com"}"#.to_owned()),
            ("GET /me/calendars ", r##"{"value":[{"id":"C1","name":"Calendar","hexColor":"#0F6CBD","canEdit":true}]}"##.to_owned()),
            ("calendarView/delta", format!(r#"{{"value":[{{"id":"m1","subject":"Planning","type":"singleInstance","start":{{"dateTime":"2026-11-24T15:00:00.0000000","timeZone":"UTC"}},"end":{{"dateTime":"2026-11-24T16:00:00.0000000","timeZone":"UTC"}},"changeKey":"k1"}}],"@odata.nextLink":"{page2}"}}"#)),
            ("page2", r#"{"value":[{"id":"m2","@removed":{"reason":"deleted"}},{"id":"m3","subject":"Offsite","isAllDay":true,"type":"occurrence","seriesMasterId":"s1","start":{"dateTime":"2026-12-03T00:00:00.0000000","timeZone":"UTC"},"end":{"dateTime":"2026-12-05T00:00:00.0000000","timeZone":"UTC"}}],"@odata.deltaLink":"https://graph/delta?token=abc"}"#.to_owned()),
        ]);
        let c = Client::new("t", &base).unwrap();
        assert_eq!(c.me().await.unwrap(), "ana@contoso.com", "email");
        assert_eq!(c.calendars().await.unwrap()[0].hex_color.as_deref(), Some("#0F6CBD"), "color");
        let d = c.delta("C1", "2026-11-01T00:00:00Z", "2027-01-01T00:00:00Z", None).await.unwrap();
        assert_eq!(d.changed.len(), 2, "two changed over two pages");
        assert_eq!(d.removed, ["m2"], "one removed");
        assert_eq!(d.link, "https://graph/delta?token=abc", "next link");
        let cal = CalendarId::new("A:c1");
        let a = to_item(&d.changed[0], &cal, &TimeZone::UTC).unwrap();
        assert_eq!((a.start, a.end), (Some(900), Some(960)), "timed");
        let b = to_item(&d.changed[1], &cal, &TimeZone::UTC).unwrap();
        assert_eq!((b.date, b.end_date, b.start), (date(2026, 12, 3), Some(date(2026, 12, 4)), None), "two days, all day");
        let remote = b.remote.unwrap();
        assert!(remote.recurring, "occurrence of a series");
        assert_eq!(remote.series, "s1", "the series it belongs to");
        let body = body(&a, &TimeZone::UTC);
        assert_eq!(body["start"]["dateTime"], "2026-11-24T15:00:00", "body time");
    }

    #[tokio::test]
    async fn links_to_another_address_are_refused() {
        let base =
            serve(vec![("calendarView/delta", r#"{"value":[],"@odata.nextLink":"https://elsewhere.example/steal"}"#.to_owned())]);
        let c = Client::new("t", &base).unwrap();
        let e = c.delta("C1", "a", "b", None).await.unwrap_err();
        assert!(matches!(e, CalendarError::Unsafe(_)), "a next link elsewhere is refused: {e}");
        let e = c.delta("C1", "a", "b", Some("https://elsewhere.example/delta")).await.unwrap_err();
        assert!(matches!(e, CalendarError::Unsafe(_)), "a stored link elsewhere is refused: {e}");
        let e = c.delta("C1", "a", "b", Some("http://127.0.0.1:1/delta")).await.unwrap_err();
        assert!(matches!(e, CalendarError::Unsafe(_)), "another port is another address: {e}");
    }
}
