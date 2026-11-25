//! CalDAV (RFC 4791): finding calendars, reading events in a time range,
//! writing and deleting events with ETags.

use jiff::Timestamp;
use reqwest::Method;
use reqwest::header::{CONTENT_TYPE, ETAG, IF_MATCH, IF_NONE_MATCH, USER_AGENT as UA};

use crate::xml::{self, Node};
use crate::{CalendarError, Result, USER_AGENT};

/// Known servers, offered in the Add account dialog.
pub const PRESETS: [(&str, &str); 3] = [
    ("iCloud", "https://caldav.icloud.com/"),
    ("Fastmail", "https://caldav.fastmail.com/"),
    ("Nextcloud", "https://your-server/remote.php/dav/"),
];

/// A calendar found on the server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteCalendar {
    /// Its address.
    pub url: url::Url,
    /// Its name.
    pub name: String,
    /// Its color, `#RRGGBB`, when the server has one.
    pub color: Option<String>,
}

/// One event file on the server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resource {
    /// Its address.
    pub url: url::Url,
    /// Its version.
    pub etag: String,
    /// The calendar file.
    pub ics: String,
}

/// A CalDAV connection with a user name and password.
pub struct Client {
    http: reqwest::Client,
    user: String,
    password: String,
}

fn propfind_body(props: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?><d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav" xmlns:a="http://apple.com/ns/ical/"><d:prop>{props}</d:prop></d:propfind>"#
    )
}

impl Client {
    /// A client for one account.
    ///
    /// # Errors
    /// When the HTTP client cannot start.
    pub fn new(user: &str, password: &str) -> Result<Self> {
        let http = reqwest::Client::builder().timeout(std::time::Duration::from_secs(30)).build()?;
        Ok(Self { http, user: user.to_owned(), password: password.to_owned() })
    }

    async fn dav(&self, method: &str, url: &url::Url, depth: &str, body: String) -> Result<Node> {
        let m = Method::from_bytes(method.as_bytes()).map_err(|e| CalendarError::Parse(e.to_string()))?;
        let resp = self
            .http
            .request(m, url.clone())
            .basic_auth(&self.user, Some(&self.password))
            .header(UA, USER_AGENT)
            .header("Depth", depth)
            .header(CONTENT_TYPE, "application/xml; charset=utf-8")
            .body(body)
            .send()
            .await?;
        match resp.status().as_u16() {
            401 | 403 => return Err(CalendarError::Auth),
            207 | 200 => {}
            s => return Err(CalendarError::Status(s)),
        }
        let text = resp.text().await?;
        xml::parse(&text).ok_or_else(|| CalendarError::Parse("not a WebDAV answer".into()))
    }

    async fn href_prop(&self, url: &url::Url, prop: &str, tag: &str) -> Result<Option<url::Url>> {
        let root = self.dav("PROPFIND", url, "0", propfind_body(prop)).await?;
        let href = root.find(tag).and_then(|n| n.text_of("href")).filter(|h| !h.is_empty());
        Ok(match href {
            Some(h) => Some(url.join(&h)?),
            None => None,
        })
    }

    /// Finds the calendars with events at `base`: the user's principal,
    /// its calendar home, and the calendars in it.
    ///
    /// # Errors
    /// When the server refuses the sign-in, cannot be reached, or has no calendars.
    pub async fn discover(&self, base: &url::Url) -> Result<Vec<RemoteCalendar>> {
        let mut principal = self.href_prop(base, "<d:current-user-principal/>", "current-user-principal").await?;
        if principal.is_none() {
            let well_known = base.join("/.well-known/caldav")?;
            principal = self.href_prop(&well_known, "<d:current-user-principal/>", "current-user-principal").await.ok().flatten();
        }
        let principal = principal.unwrap_or_else(|| base.clone());
        let home = self.href_prop(&principal, "<c:calendar-home-set/>", "calendar-home-set").await?.unwrap_or(principal);
        let root = self
            .dav(
                "PROPFIND",
                &home,
                "1",
                propfind_body("<d:displayname/><d:resourcetype/><a:calendar-color/><c:supported-calendar-component-set/>"),
            )
            .await?;
        let mut responses = Vec::new();
        root.find_all("response", &mut responses);
        let mut out = Vec::new();
        for r in responses {
            let is_calendar = r.find("resourcetype").is_some_and(|t| t.find("calendar").is_some());
            let events = r.find("supported-calendar-component-set").is_none_or(set_has_vevent);
            let (Some(href), true, true) = (r.text_of("href"), is_calendar, events) else { continue };
            let url = home.join(&href)?;
            let name = r.text_of("displayname").filter(|n| !n.is_empty()).unwrap_or_else(|| "Calendar".to_owned());
            let color = r.text_of("calendar-color").filter(|c| c.starts_with('#') && c.len() >= 7).map(|c| c[..7].to_uppercase());
            out.push(RemoteCalendar { url, name, color });
        }
        if out.is_empty() {
            return Err(CalendarError::NoCalendars);
        }
        Ok(out)
    }

    /// Event files of a calendar that touch the time from `from` to `to`.
    ///
    /// # Errors
    /// When the server refuses or cannot be reached.
    pub async fn events(&self, calendar: &url::Url, from: Timestamp, to: Timestamp) -> Result<Vec<Resource>> {
        let fmt = |t: Timestamp| t.strftime("%Y%m%dT%H%M%SZ").to_string();
        let body = format!(
            r#"<?xml version="1.0" encoding="utf-8"?><c:calendar-query xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:prop><d:getetag/><c:calendar-data/></d:prop><c:filter><c:comp-filter name="VCALENDAR"><c:comp-filter name="VEVENT"><c:time-range start="{}" end="{}"/></c:comp-filter></c:comp-filter></c:filter></c:calendar-query>"#,
            fmt(from),
            fmt(to)
        );
        let root = self.dav("REPORT", calendar, "1", body).await?;
        let mut responses = Vec::new();
        root.find_all("response", &mut responses);
        let mut out = Vec::new();
        for r in responses {
            let (Some(href), Some(ics)) = (r.text_of("href"), r.find("calendar-data").map(|n| n.text.clone())) else { continue };
            if ics.trim().is_empty() {
                continue;
            }
            out.push(Resource { url: calendar.join(&href)?, etag: r.text_of("getetag").unwrap_or_default(), ics });
        }
        Ok(out)
    }

    /// Writes an event file. With `etag`, only when the server still has that
    /// version; without, only when the file is new. Returns the new ETag.
    ///
    /// # Errors
    /// When the server refuses (for example because the event changed there).
    pub async fn put(&self, url: &url::Url, ics: String, etag: Option<&str>) -> Result<String> {
        let mut req = self
            .http
            .put(url.clone())
            .basic_auth(&self.user, Some(&self.password))
            .header(UA, USER_AGENT)
            .header(CONTENT_TYPE, "text/calendar; charset=utf-8")
            .body(ics);
        req = match etag.filter(|e| !e.is_empty()) {
            Some(e) => req.header(IF_MATCH, e),
            None => req.header(IF_NONE_MATCH, "*"),
        };
        let resp = req.send().await?;
        match resp.status().as_u16() {
            401 | 403 => Err(CalendarError::Auth),
            s if (200..300).contains(&s) => {
                Ok(resp.headers().get(ETAG).and_then(|v| v.to_str().ok()).unwrap_or_default().to_owned())
            }
            s => Err(CalendarError::Status(s)),
        }
    }

    /// Deletes an event file.
    ///
    /// # Errors
    /// When the server refuses; a file already gone is not an error.
    pub async fn delete(&self, url: &url::Url, etag: &str) -> Result<()> {
        let mut req = self.http.delete(url.clone()).basic_auth(&self.user, Some(&self.password)).header(UA, USER_AGENT);
        if !etag.is_empty() {
            req = req.header(IF_MATCH, etag);
        }
        match req.send().await?.status().as_u16() {
            401 | 403 => Err(CalendarError::Auth),
            s if (200..300).contains(&s) || s == 404 => Ok(()),
            s => Err(CalendarError::Status(s)),
        }
    }
}

fn set_has_vevent(set: &Node) -> bool {
    let mut comps = Vec::new();
    set.find_all("comp", &mut comps);
    comps.is_empty() || comps.iter().any(|c| c.attr("name").is_some_and(|n| n.eq_ignore_ascii_case("VEVENT")))
}

#[cfg(test)]
mod tests;
