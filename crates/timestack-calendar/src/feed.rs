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
        "http" | "https" => Ok(url),
        _ => Err(CalendarError::Parse("calendar links start with https:// or webcal://".into())),
    }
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
        401 | 403 => Err(CalendarError::Auth),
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
}
