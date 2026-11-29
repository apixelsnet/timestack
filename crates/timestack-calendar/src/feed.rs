//! Subscribed calendar links (.ics), read-only, refreshed every hour.

use reqwest::header::{ETAG, IF_NONE_MATCH};

use crate::{CalendarError, Result, USER_AGENT};

/// A link as typed: `webcal://` becomes `https://`.
///
/// # Errors
/// When it is not an http, https or webcal address.
pub fn normalize(link: &str) -> Result<url::Url> {
    let link = link.trim();
    let link = link.strip_prefix("webcal://").map_or_else(|| link.to_owned(), |rest| format!("https://{rest}"));
    let url = url::Url::parse(&link)?;
    if !url.username().is_empty() || url.password().is_some() {
        return Err(CalendarError::Unsafe("A calendar link cannot have a user name or password in it.".into()));
    }
    match url.scheme() {
        "http" | "https" => Ok(calendar_file(url)),
        _ => Err(CalendarError::Parse("calendar links start with https:// or webcal://".into())),
    }
}

/// The calendar file behind a page for viewing a calendar, which people
/// often copy instead: Google's embed (`/calendar/embed?src=…`) or shared
/// (`?cid=…`) link becomes the calendar's public iCal address, and a
/// published Outlook calendar's `calendar.html` becomes its `calendar.ics`.
/// Other links are kept as they are.
fn calendar_file(url: url::Url) -> url::Url {
    let host = url.host_str().unwrap_or_default();
    if host == "calendar.google.com" && !url.path().starts_with("/calendar/ical/") {
        let id = url.query_pairs().find_map(|(k, v)| match k.as_ref() {
            "src" => Some(v.into_owned()),
            "cid" => crate::b64::decode(&v).and_then(|b| String::from_utf8(b).ok()),
            _ => None,
        });
        if let Some(id) = id.filter(|id| !id.trim().is_empty())
            && let Ok(mut ical) = url::Url::parse("https://calendar.google.com/calendar/ical/")
        {
            if let Ok(mut path) = ical.path_segments_mut() {
                path.pop_if_empty().push(id.trim()).push("public").push("basic.ics");
            }
            return ical;
        }
    }
    if (host.starts_with("outlook.") || host.ends_with(".outlook.com")) && url.path().ends_with("/calendar.html") {
        let mut ics = url.clone();
        let path = url.path().trim_end_matches("calendar.html").to_owned() + "calendar.ics";
        ics.set_path(&path);
        return ics;
    }
    url
}

/// Why a server would not hand over a calendar file, and what to use instead.
fn not_shared(url: &url::Url) -> CalendarError {
    let text = if url.host_str() == Some("calendar.google.com") {
        "Google does not share this calendar at that link: it is not public. In Google Calendar, open the \
         calendar's settings, then Integrate calendar, and copy Secret address in iCal format. Or add the \
         Google account itself with Add account."
    } else {
        "The server would not share this calendar: it may be private. Use the calendar's secret or published \
         address, which usually ends in .ics."
    };
    CalendarError::NotShared(text.to_owned())
}

/// The calendar file at `url`, or `None` when it has not changed since
/// `etag`. Returns the file and its new ETag.
///
/// # Errors
/// When the server cannot be reached or answers with an error.
pub async fn fetch(http: &reqwest::Client, url: &url::Url, etag: Option<&str>) -> Result<Option<(String, Option<String>)>> {
    let mut req = http.get(url.clone()).header(reqwest::header::USER_AGENT, USER_AGENT);
    if let Some(e) = etag.filter(|e| !e.is_empty()) {
        req = req.header(IF_NONE_MATCH, e);
    }
    let resp = req.send().await?;
    match resp.status().as_u16() {
        304 => Ok(None),
        // A link carries no sign-in: a refusal means the calendar is private. Google
        // answers 404 for a calendar that is not public at its public address.
        401 | 403 => Err(not_shared(url)),
        404 if url.host_str() == Some("calendar.google.com") => Err(not_shared(url)),
        s if !(200..300).contains(&s) => Err(CalendarError::Status(s)),
        _ => {
            let tag = resp.headers().get(ETAG).and_then(|v| v.to_str().ok()).map(str::to_owned);
            let body = crate::read_text(resp, crate::MAX_CALENDAR_BYTES).await?;
            if !body.contains("BEGIN:VCALENDAR") {
                return Err(CalendarError::Parse("that address is not a calendar file".into()));
            }
            Ok(Some((body, tag)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn webcal_links() {
        assert_eq!(normalize("webcal://example.com/a.ics").unwrap().as_str(), "https://example.com/a.ics", "webcal to https");
        assert!(normalize("ftp://example.com/a.ics").is_err(), "other schemes refused");
    }

    #[test]
    fn pages_for_viewing_become_calendar_files() {
        let n = |link: &str| normalize(link).unwrap().to_string();
        let google = "https://calendar.google.com/calendar";
        let ical = format!("{google}/ical/ana.silva@example.net/public/basic.ics");
        assert_eq!(n(&format!("{google}/embed?src=ana.silva%40example.net&ctz=Asia%2FManila")), ical, "Google's embed link");
        // `?cid=` is the calendar's ID in base64.
        let cid = crate::b64::encode(b"ana.silva@example.net");
        assert_eq!(n(&format!("{google}/u/0?cid={cid}")), ical, "shared link");
        let holidays = format!("{google}/ical/en.usa%23holiday%40group.v.calendar.google.com/public/basic.ics");
        assert_eq!(n(&holidays), holidays, "an iCal address is kept");
        let outlook = "https://outlook.office365.com/owa/calendar/abc@example.net/s3cret";
        assert_eq!(n(&format!("{outlook}/calendar.html")), format!("{outlook}/calendar.ics"), "a published Outlook calendar");
        assert_eq!(n("https://example.com/cal.html"), "https://example.com/cal.html", "others kept");
    }

    #[test]
    fn a_refused_link_says_the_calendar_is_private() {
        let google = normalize("https://calendar.google.com/calendar/embed?src=ana%40example.net").unwrap();
        let e = not_shared(&google).to_string();
        assert!(e.contains("Secret address in iCal format") && !e.contains("password"), "{e}");
        assert!(!e.contains("ana"), "the link is not repeated: {e}");
        assert!(not_shared(&url::Url::parse("https://example.com/a.ics").unwrap()).to_string().contains("private"));
    }
}
