//! Google Calendar API v3: calendars, events changed since the last sync,
//! and writes with ETags.
//!
//! Feature doc: docs/features/04-google.md

use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;
use serde::Deserialize;
use timestack_core::{Answer, CalendarId, Guest, Id, Item, Remote};

use crate::map::item_id;
use crate::{Busy, CalendarError, Result, USER_AGENT};

/// The API's base address; tests point it at a mock server.
pub const BASE: &str = "https://www.googleapis.com/calendar/v3/";

/// A calendar in the account's list.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GCalendar {
    /// Its ID, such as the email address for the primary calendar.
    pub id: String,
    /// Its name.
    #[serde(default)]
    pub summary: String,
    /// Its color.
    #[serde(default)]
    pub background_color: Option<String>,
    /// owner, writer, reader or freeBusyReader.
    #[serde(default)]
    pub access_role: String,
    /// The account's own calendar.
    #[serde(default)]
    pub primary: bool,
}

/// A day or a moment in an event.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GTime {
    /// All-day: `2026-11-24`.
    #[serde(default)]
    pub date: Option<String>,
    /// Timed: RFC 3339.
    #[serde(default)]
    pub date_time: Option<String>,
}

/// An event.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GEvent {
    /// Its ID.
    pub id: String,
    /// confirmed, tentative or cancelled.
    #[serde(default)]
    pub status: String,
    /// Title.
    #[serde(default)]
    pub summary: String,
    /// Place.
    #[serde(default)]
    pub location: String,
    /// Notes.
    #[serde(default)]
    pub description: String,
    /// Start.
    #[serde(default)]
    pub start: GTime,
    /// End.
    #[serde(default)]
    pub end: GTime,
    /// Version.
    #[serde(default)]
    pub etag: String,
    /// iCalendar UID.
    #[serde(default, rename = "iCalUID")]
    pub ical_uid: String,
    /// Set on one time of a repeating event.
    #[serde(default)]
    pub recurring_event_id: Option<String>,
    /// The Google Meet link, when the event has one.
    #[serde(default)]
    pub hangout_link: String,
    /// Other video calls added to the event (Zoom and others, through add-ons).
    #[serde(default)]
    pub conference_data: Option<GConference>,
    /// The people invited, with their answers.
    #[serde(default)]
    pub attendees: Vec<GAttendee>,
    /// Who organizes it.
    #[serde(default)]
    pub organizer: Option<GAttendee>,
}

/// Someone invited to an event, or its organizer.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GAttendee {
    /// Their address.
    #[serde(default)]
    pub email: String,
    /// Their name.
    #[serde(default)]
    pub display_name: String,
    /// needsAction, declined, tentative or accepted.
    #[serde(default)]
    pub response_status: String,
    /// It is the signed-in person.
    #[serde(default, rename = "self")]
    pub me: bool,
    /// It is the organizer.
    #[serde(default)]
    pub organizer: bool,
    /// A room or other resource rather than a person.
    #[serde(default)]
    pub resource: bool,
}

/// An event's call: its ways in.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GConference {
    /// Ways to join.
    #[serde(default)]
    pub entry_points: Vec<GEntryPoint>,
}

/// One way to join a call.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GEntryPoint {
    /// `video`, `phone`, `sip` or `more`.
    #[serde(default)]
    pub entry_point_type: String,
    /// The link.
    #[serde(default)]
    pub uri: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page<T> {
    #[serde(default = "Vec::new")]
    items: Vec<T>,
    #[serde(default)]
    next_page_token: Option<String>,
}

/// A Google Calendar connection with an access token.
pub struct Client {
    http: reqwest::Client,
    base: url::Url,
    token: String,
    notify: bool,
}

fn moment(t: &GTime, tz: &TimeZone) -> Option<(Date, Option<u16>)> {
    if let Some(d) = &t.date {
        return d.parse::<Date>().ok().map(|d| (d, None));
    }
    let ts: jiff::Timestamp = t.date_time.as_deref()?.parse().ok()?;
    let local: DateTime = tz.to_datetime(ts);
    let m = u16::try_from(i32::from(local.hour()) * 60 + i32::from(local.minute())).ok()?;
    Some((local.date(), Some(m)))
}

/// An event as an item of `cal`; `None` for cancelled events or ones without a start.
#[must_use]
pub fn to_item(ev: &GEvent, cal: &CalendarId, tz: &TimeZone) -> Option<Item> {
    if ev.status == "cancelled" {
        return None;
    }
    let (date, start) = moment(&ev.start, tz)?;
    let end = moment(&ev.end, tz);
    let title = if ev.summary.is_empty() { "(No title)" } else { ev.summary.as_str() };
    let mut it = Item::new(Id::from_string(item_id(cal, &ev.id)), title, cal.clone(), date);
    it.location.clone_from(&ev.location);
    let (notes, joined) = timestack_core::meeting::split_notes(&ev.description);
    it.notes = notes.chars().take(4000).collect();
    let video = ev
        .conference_data
        .as_ref()
        .and_then(|c| c.entry_points.iter().find(|e| e.entry_point_type == "video"))
        .map(|e| e.uri.as_str())
        .unwrap_or_default();
    it.meeting =
        [ev.hangout_link.as_str(), video].into_iter().find_map(timestack_core::meeting::checked).or(joined).unwrap_or_default();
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
    it.remote = Some(Remote {
        uid: ev.id.clone(),
        href: String::new(),
        etag: ev.etag.clone(),
        recurring: ev.recurring_event_id.is_some(),
        series: ev.recurring_event_id.clone().unwrap_or_default(),
    });
    it.guests = ev
        .attendees
        .iter()
        .filter(|a| !a.me && !a.organizer && !a.resource && a.email.contains('@'))
        .map(|a| Guest { answer: Answer::parse(&a.response_status), ..Guest::new(&a.email, &a.display_name) })
        .collect();
    // Someone else's event you were invited to: its guests are theirs to change.
    if ev.attendees.iter().any(|a| a.me && !a.organizer) {
        it.organizer = ev.organizer.as_ref().map(|o| o.email.to_lowercase()).unwrap_or_default();
    }
    Some(it)
}

/// The `attendees` of an event's body: its guests and their answers.
#[must_use]
pub fn guests_body(item: &Item) -> serde_json::Value {
    let status = |a: Answer| match a {
        Answer::None => "needsAction",
        Answer::Accepted => "accepted",
        Answer::Declined => "declined",
        Answer::Maybe => "tentative",
    };
    serde_json::Value::Array(
        item.guests
            .iter()
            .map(|g| {
                let mut a = serde_json::json!({ "email": g.address, "responseStatus": status(g.answer) });
                if !g.name.is_empty() {
                    a["displayName"] = serde_json::json!(g.name);
                }
                a
            })
            .collect(),
    )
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
        Ok(Self { http, base: url::Url::parse(base)?, token: token.to_owned(), notify: false })
    }

    /// Has Google email the guests about each write and delete
    /// (`sendUpdates=all`): invitations, changes and cancellations. Off by
    /// default, as it is at Google.
    #[must_use]
    pub const fn send_updates(mut self, on: bool) -> Self {
        self.notify = on;
        self
    }

    /// When each of `people` is busy from `from` to `to` (RFC 3339). People
    /// whose calendars are not shared with you come back with `None`.
    ///
    /// # Errors
    /// When the token is refused or the server cannot be reached.
    pub async fn free_busy(&self, people: &[String], from: &str, to: &str) -> Result<Vec<Busy>> {
        let items: Vec<serde_json::Value> = people.iter().map(|p| serde_json::json!({ "id": p })).collect();
        let body = serde_json::json!({ "timeMin": from, "timeMax": to, "items": items });
        let resp = self
            .http
            .post(self.base.join("freeBusy")?)
            .bearer_auth(&self.token)
            .header(reqwest::header::USER_AGENT, USER_AGENT)
            .json(&body)
            .send()
            .await?;
        let v: serde_json::Value = match resp.status().as_u16() {
            401 | 403 => return Err(CalendarError::Auth),
            s if !(200..300).contains(&s) => return Err(CalendarError::Status(s)),
            _ => serde_json::from_str(&crate::read_text(resp, crate::MAX_JSON_BYTES).await?)?,
        };
        let calendars = v.get("calendars").and_then(serde_json::Value::as_object);
        Ok(people
            .iter()
            .map(|p| {
                let c = calendars.and_then(|m| m.iter().find(|(k, _)| k.eq_ignore_ascii_case(p))).map(|(_, c)| c);
                let busy = c.filter(|c| c.get("errors").is_none()).map(|c| {
                    c.get("busy")
                        .and_then(serde_json::Value::as_array)
                        .map(|a| {
                            a.iter()
                                .filter_map(|b| {
                                    Some((
                                        crate::rfc3339_ms(b.get("start")?.as_str()?)?,
                                        crate::rfc3339_ms(b.get("end")?.as_str()?)?,
                                    ))
                                })
                                .collect()
                        })
                        .unwrap_or_default()
                });
                Busy { address: p.to_lowercase(), busy }
            })
            .collect())
    }

    async fn get<T: serde::de::DeserializeOwned>(&self, url: url::Url) -> Result<T> {
        let resp = self.http.get(url).bearer_auth(&self.token).header(reqwest::header::USER_AGENT, USER_AGENT).send().await?;
        match resp.status().as_u16() {
            401 | 403 => Err(CalendarError::Auth),
            s if !(200..300).contains(&s) => Err(CalendarError::Status(s)),
            _ => Ok(serde_json::from_str(&crate::read_text(resp, crate::MAX_JSON_BYTES).await?)?),
        }
    }

    /// The account's calendars.
    ///
    /// # Errors
    /// When the token is refused or the server cannot be reached.
    pub async fn calendars(&self) -> Result<Vec<GCalendar>> {
        let mut out = Vec::new();
        let mut page: Option<String> = None;
        loop {
            let mut u = self.base.join("users/me/calendarList")?;
            if let Some(p) = &page {
                u.query_pairs_mut().append_pair("pageToken", p);
            }
            let p: Page<GCalendar> = self.get(u).await?;
            out.extend(p.items);
            page = p.next_page_token;
            if page.is_none() {
                return Ok(out);
            }
        }
    }

    /// Events of a calendar between two moments (RFC 3339), with repeating
    /// events as single times. With `updated_min`, only events changed since
    /// then, cancelled ones included.
    ///
    /// # Errors
    /// When the token is refused or the server cannot be reached.
    pub async fn events(&self, calendar: &str, time_min: &str, time_max: &str, updated_min: Option<&str>) -> Result<Vec<GEvent>> {
        let mut out = Vec::new();
        let mut page: Option<String> = None;
        loop {
            let mut u = self.base.join(&format!("calendars/{}/events", url_part(calendar)))?;
            {
                let mut q = u.query_pairs_mut();
                q.append_pair("singleEvents", "true")
                    .append_pair("maxResults", "2500")
                    .append_pair("timeMin", time_min)
                    .append_pair("timeMax", time_max);
                if let Some(m) = updated_min {
                    q.append_pair("updatedMin", m).append_pair("showDeleted", "true");
                }
                if let Some(p) = &page {
                    q.append_pair("pageToken", p);
                }
            }
            let p: Page<GEvent> = self.get(u).await?;
            out.extend(p.items);
            page = p.next_page_token;
            if page.is_none() {
                return Ok(out);
            }
        }
    }

    /// Reads one event, such as the one a repeating event's times come from.
    ///
    /// # Errors
    /// When the token is refused or the event is not there.
    pub async fn event(&self, calendar: &str, event_id: &str) -> Result<GEvent> {
        self.get(self.base.join(&format!("calendars/{}/events/{}", url_part(calendar), url_part(event_id)))?).await
    }

    /// Writes an event: a new one when `event_id` is `None`. Returns it as saved.
    ///
    /// # Errors
    /// [`CalendarError::Conflict`] when the event changed there since `etag`.
    pub async fn put(&self, calendar: &str, event_id: Option<&str>, etag: &str, body: &serde_json::Value) -> Result<GEvent> {
        let base = format!("calendars/{}/events", url_part(calendar));
        // Version 1 lets a body ask Google to make a Meet link; an event's own call is kept when the body has none.
        let at = |path: &str| -> Result<url::Url> {
            let mut u = self.base.join(path)?;
            u.query_pairs_mut().append_pair("conferenceDataVersion", "1");
            if self.notify {
                u.query_pairs_mut().append_pair("sendUpdates", "all");
            }
            Ok(u)
        };
        let req = match event_id {
            Some(id) if etag.is_empty() => self.http.patch(at(&format!("{base}/{}", url_part(id)))?),
            Some(id) => self.http.patch(at(&format!("{base}/{}", url_part(id)))?).header(reqwest::header::IF_MATCH, etag),
            None => self.http.post(at(&base)?),
        };
        let resp = req.bearer_auth(&self.token).header(reqwest::header::USER_AGENT, USER_AGENT).json(body).send().await?;
        match resp.status().as_u16() {
            401 | 403 => Err(CalendarError::Auth),
            412 => Err(CalendarError::Conflict),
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
            .post(self.base.join("calendars")?)
            .bearer_auth(&self.token)
            .header(reqwest::header::USER_AGENT, USER_AGENT)
            .json(&serde_json::json!({ "summary": name }))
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
    pub async fn delete(&self, calendar: &str, event_id: &str) -> Result<()> {
        let mut u = self.base.join(&format!("calendars/{}/events/{}", url_part(calendar), url_part(event_id)))?;
        if self.notify {
            u.query_pairs_mut().append_pair("sendUpdates", "all");
        }
        let resp = self.http.delete(u).bearer_auth(&self.token).header(reqwest::header::USER_AGENT, USER_AGENT).send().await?;
        match resp.status().as_u16() {
            401 | 403 => Err(CalendarError::Auth),
            s if (200..300).contains(&s) || s == 404 || s == 410 => Ok(()),
            s => Err(CalendarError::Status(s)),
        }
    }
}

fn url_part(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect::<String>().replace('+', "%20")
}

/// The JSON body for an item, with times in UTC from `tz`.
#[must_use]
pub fn body(item: &Item, tz: &TimeZone) -> serde_json::Value {
    let utc = |d: Date, m: u16| {
        let dt = d.at(i8::try_from(m / 60).unwrap_or(0), i8::try_from(m % 60).unwrap_or(0), 0, 0);
        tz.to_timestamp(dt).map(|t| t.to_string()).unwrap_or_default()
    };
    let (start, end) = match (item.start, item.end) {
        (Some(s), Some(e)) => {
            let end = if e >= 1440 { utc(item.date.saturating_add(jiff::Span::new().days(1)), 0) } else { utc(item.date, e) };
            (serde_json::json!({ "dateTime": utc(item.date, s) }), serde_json::json!({ "dateTime": end }))
        }
        _ => {
            let last = item.end_date.unwrap_or(item.date).saturating_add(jiff::Span::new().days(1));
            (serde_json::json!({ "date": item.date.to_string() }), serde_json::json!({ "date": last.to_string() }))
        }
    };
    // A Meet link Google made is the event's own; any other link goes in the notes for the people invited.
    let own_meet = timestack_core::meeting::host_of(&item.meeting).as_deref() == Some("meet.google.com");
    let notes = if own_meet { item.notes.clone() } else { timestack_core::meeting::notes_with_link(&item.notes, &item.meeting) };
    let mut b =
        serde_json::json!({ "summary": item.title, "location": item.location, "description": notes, "start": start, "end": end });
    if let Some(r) = &item.repeat {
        b["recurrence"] = serde_json::json!([format!("RRULE:{r}")]);
    }
    if item.meeting_new == Some(timestack_core::MeetingKind::Meet) && item.meeting.is_empty() {
        b["conferenceData"] = serde_json::json!({
            "createRequest": { "requestId": item.id.as_str(), "conferenceSolutionKey": { "type": "hangoutsMeet" } }
        });
    }
    b
}

#[cfg(test)]
mod tests;
