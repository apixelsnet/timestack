//! CalDAV (RFC 4791): finding calendars, reading events in a time range,
//! writing and deleting events with ETags.
//!
//! The password goes only over HTTPS (plain HTTP only to this PC, for tests),
//! only to the account's own server or a sibling of it (iCloud answers from
//! `pNN-caldav.icloud.com`), never to an address that carries a user name or
//! password, and is wiped from memory when the client is dropped. Redirects
//! follow the same rules. See `timestack_core::net`.

use jiff::Timestamp;
use reqwest::Method;
use reqwest::header::{CONTENT_TYPE, ETAG, IF_MATCH, IF_NONE_MATCH, USER_AGENT as UA};

use timestack_core::net;
use zeroize::Zeroizing;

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
    host: String,
    user: String,
    password: Zeroizing<String>,
}

/// Whether the password may be sent to `url` for an account at `host`.
fn allowed(host: &str, url: &url::Url) -> std::result::Result<(), &'static str> {
    if !url.username().is_empty() || url.password().is_some() {
        return Err("Leave the user name and password out of the server address; they have their own fields.");
    }
    let to = url.host_str().unwrap_or_default();
    match url.scheme() {
        "https" => {}
        "http" if net::is_loopback(to) => {}
        _ => return Err("The server address must start with https://, so the password is sent encrypted."),
    }
    if !net::same_provider(host, to) {
        return Err("The server pointed to another server; the password was not sent there.");
    }
    Ok(())
}

/// The body of a PROPFIND for `props`. Prefixes: `d` WebDAV, `c` `CalDAV`,
/// `r` `CardDAV`, `a` Apple, `s` Calendar Server.
pub(crate) fn propfind_body(props: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?><d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav" xmlns:r="urn:ietf:params:xml:ns:carddav" xmlns:a="http://apple.com/ns/ical/" xmlns:s="http://calendarserver.org/ns/"><d:prop>{props}</d:prop></d:propfind>"#
    )
}

impl Client {
    /// A client for the account at `base`.
    ///
    /// # Errors
    /// When `base` is not HTTPS (or HTTP on this PC), carries a user name or
    /// password, or the HTTP client cannot start.
    pub fn new(base: &url::Url, user: &str, password: &str) -> Result<Self> {
        let host = base.host_str().unwrap_or_default().to_ascii_lowercase();
        allowed(&host, base).map_err(|e| CalendarError::Unsafe(e.into()))?;
        let to = host.clone();
        let redirects = reqwest::redirect::Policy::custom(move |attempt| {
            if attempt.previous().len() >= 5 {
                attempt.error("too many redirects")
            } else if allowed(&to, attempt.url()).is_ok() {
                attempt.follow()
            } else {
                attempt.stop()
            }
        });
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .https_only(base.scheme() == "https")
            .redirect(redirects)
            .build()?;
        Ok(Self { http, host, user: user.to_owned(), password: Zeroizing::new(password.to_owned()) })
    }

    fn check(&self, url: &url::Url) -> Result<()> {
        allowed(&self.host, url).map_err(|e| CalendarError::Unsafe(e.into()))
    }

    pub(crate) async fn dav(&self, method: &str, url: &url::Url, depth: &str, body: String) -> Result<Node> {
        self.check(url)?;
        let m = Method::from_bytes(method.as_bytes()).map_err(|e| CalendarError::Parse(e.to_string()))?;
        let resp = self
            .http
            .request(m, url.clone())
            .basic_auth(&self.user, Some(self.password.as_str()))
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
        let text = crate::read_text(resp, crate::MAX_CALENDAR_BYTES).await?;
        xml::parse(&text).ok_or_else(|| CalendarError::Parse("not a WebDAV answer".into()))
    }

    pub(crate) async fn href_prop(&self, url: &url::Url, prop: &str, tag: &str) -> Result<Option<url::Url>> {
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
        self.put_as("text/calendar; charset=utf-8", url, ics, etag).await
    }

    /// Reads a file: its text and its version.
    pub(crate) async fn get(&self, url: &url::Url) -> Result<(String, String)> {
        self.check(url)?;
        let resp =
            self.http.get(url.clone()).basic_auth(&self.user, Some(self.password.as_str())).header(UA, USER_AGENT).send().await?;
        match resp.status().as_u16() {
            401 | 403 => return Err(CalendarError::Auth),
            s if !(200..300).contains(&s) => return Err(CalendarError::Status(s)),
            _ => {}
        }
        let etag = resp.headers().get(ETAG).and_then(|v| v.to_str().ok()).unwrap_or_default().to_owned();
        Ok((crate::read_text(resp, crate::MAX_CALENDAR_BYTES).await?, etag))
    }

    /// Writes a file of a kind, as [`Self::put`].
    pub(crate) async fn put_as(&self, kind: &str, url: &url::Url, text: String, etag: Option<&str>) -> Result<String> {
        self.check(url)?;
        let mut req = self
            .http
            .put(url.clone())
            .basic_auth(&self.user, Some(self.password.as_str()))
            .header(UA, USER_AGENT)
            .header(CONTENT_TYPE, kind)
            .body(text);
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

    /// Whether the server sends invitations for events in `calendar` itself
    /// (RFC 6638): its OPTIONS answer lists `calendar-auto-schedule`.
    ///
    /// # Errors
    /// When the server refuses the sign-in or cannot be reached.
    pub async fn schedules(&self, calendar: &url::Url) -> Result<bool> {
        self.check(calendar)?;
        let resp = self
            .http
            .request(Method::OPTIONS, calendar.clone())
            .basic_auth(&self.user, Some(self.password.as_str()))
            .header(UA, USER_AGENT)
            .send()
            .await?;
        match resp.status().as_u16() {
            401 | 403 => Err(CalendarError::Auth),
            s if (200..300).contains(&s) => Ok(resp
                .headers()
                .get_all("DAV")
                .iter()
                .filter_map(|v| v.to_str().ok())
                .flat_map(|v| v.split(','))
                .any(|c| c.trim().eq_ignore_ascii_case("calendar-auto-schedule"))),
            _ => Ok(false),
        }
    }

    /// Deletes an event file.
    ///
    /// # Errors
    /// When the server refuses; a file already gone is not an error.
    pub async fn delete(&self, url: &url::Url, etag: &str) -> Result<()> {
        self.check(url)?;
        let mut req = self.http.delete(url.clone()).basic_auth(&self.user, Some(self.password.as_str())).header(UA, USER_AGENT);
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
