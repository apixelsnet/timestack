//! Calendars from elsewhere: iCalendar (.ics) files and links, and CalDAV
//! servers such as iCloud, Fastmail and Nextcloud. Google and Microsoft
//! arrive in their own modules (docs/features/04-google.md, 05-microsoft.md).
//!
//! Feature doc: docs/features/06-caldav-and-ics.md

mod b64;
pub mod caldav;
pub mod contacts;
pub mod feed;
pub mod google;
pub mod graph;
pub mod ics;
pub mod map;
pub mod oauth;
pub mod tasks;
mod xml;

/// What can go wrong talking to a calendar server.
#[derive(Debug, thiserror::Error)]
pub enum CalendarError {
    /// The network request failed.
    #[error("could not reach the server: {0}")]
    Http(reqwest::Error),
    /// The server refused the user name or password.
    #[error("the server did not accept the user name or password")]
    Auth,
    /// The server answered with an error.
    #[error("the server answered {0}")]
    Status(u16),
    /// A calendar link was refused: the calendar is private. Says what to use instead.
    #[error("{0}")]
    NotShared(String),
    /// The address may not be used with a password: unencrypted, it
    /// carries a user name or password itself, or it points away from the
    /// account's server.
    #[error("{0}")]
    Unsafe(String),
    /// The address is not a valid URL.
    #[error("not a web address: {0}")]
    Url(#[from] url::ParseError),
    /// The server's answer could not be read.
    #[error("unexpected answer from the server: {0}")]
    Parse(String),
    /// No calendars were found at the address.
    #[error("no calendars found at that address")]
    NoCalendars,
    /// The answer was not the JSON expected.
    #[error("unexpected answer from the server: {0}")]
    Json(#[from] serde_json::Error),
    /// Sign-in did not finish.
    #[error("sign-in did not finish: {0}")]
    SignIn(String),
    /// The server says the event changed there since it was read.
    #[error("the event changed on the server; it will be read again")]
    Conflict,
    /// The server's answer is larger than TimeStack reads (the limit in MB).
    #[error("the server's answer is larger than {0} MB")]
    TooLarge(usize),
}

impl From<reqwest::Error> for CalendarError {
    /// Without the address: a calendar link is often private (a secret
    /// address), and errors are shown and logged.
    fn from(e: reqwest::Error) -> Self {
        Self::Http(e.without_url())
    }
}

/// Result of a calendar call.
pub type Result<T> = std::result::Result<T, CalendarError>;

/// When one guest is busy, as their calendar server shares it
/// (docs/features/45-guests.md). Only start and end times, never titles.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Busy {
    /// Their address, in lower case.
    pub address: String,
    /// Busy times, start and end in Unix milliseconds; `None` when their
    /// free/busy is not shared with you.
    pub busy: Option<Vec<(i64, i64)>>,
}

/// An RFC 3339 time, such as `2026-12-07T09:00:00Z`, in Unix milliseconds.
fn rfc3339_ms(s: &str) -> Option<i64> {
    s.parse::<jiff::Timestamp>().ok().map(jiff::Timestamp::as_millisecond)
}

/// The user agent sent with every request.
pub const USER_AGENT: &str = concat!("TimeStack/", env!("CARGO_PKG_VERSION"));

/// The most read from a calendar link or a CalDAV server, whose address
/// the person typed: a large public calendar is a few MB.
pub(crate) const MAX_CALENDAR_BYTES: usize = 32 << 20;
/// The most read from one answer of a Google or Microsoft API.
pub(crate) const MAX_JSON_BYTES: usize = 16 << 20;
/// The most read from a sign-in token answer.
pub(crate) const MAX_TOKEN_BYTES: usize = 1 << 20;

/// Reads an answer as UTF-8 text (the iCalendar and JSON default), at most
/// `max` bytes: a server that sends more, or says it will, is refused
/// before the rest is read, so it cannot fill the memory.
pub(crate) async fn read_text(mut resp: reqwest::Response, max: usize) -> Result<String> {
    let too_large = || CalendarError::TooLarge(max >> 20);
    if resp.content_length().is_some_and(|n| n > u64::try_from(max).unwrap_or(u64::MAX)) {
        return Err(too_large());
    }
    let mut buf = Vec::new();
    while let Some(chunk) = resp.chunk().await? {
        if buf.len().saturating_add(chunk.len()) > max {
            return Err(too_large());
        }
        buf.extend_from_slice(&chunk);
    }
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

/// A paging or delta link from the server, accepted only on the API's own
/// origin (scheme, host and port), so the access token that goes with it
/// is never sent to another address.
pub(crate) fn same_origin(base: &url::Url, link: &str) -> Result<url::Url> {
    let url = url::Url::parse(link)?;
    if url.origin() == base.origin() {
        Ok(url)
    } else {
        Err(CalendarError::Unsafe("the server pointed to another address; nothing was sent there".into()))
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    use super::*;

    /// Answers every request with `head` and then `body`.
    fn serve(head: &'static str, body: Vec<u8>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}/", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut s = stream.unwrap();
                let mut buf = vec![0u8; 4096];
                let _ = s.read(&mut buf).unwrap();
                let _ = s.write_all(head.as_bytes());
                let _ = s.write_all(&body);
            }
        });
        base
    }

    async fn read(base: &str, max: usize) -> Result<String> {
        let resp = reqwest::Client::new().get(base).send().await?;
        read_text(resp, max).await
    }

    #[tokio::test]
    async fn answers_are_read_up_to_a_limit() {
        let small = serve(
            "HTTP/1.1 200 OK
Content-Length: 5
Connection: close

",
            b"hello".to_vec(),
        );
        assert_eq!(read(&small, 5).await.unwrap(), "hello", "within the limit");
        let said = serve(
            "HTTP/1.1 200 OK
Content-Length: 100
Connection: close

",
            vec![b'a'; 100],
        );
        assert!(matches!(read(&said, 10).await, Err(CalendarError::TooLarge(_))), "a declared length over the limit");
        let unsaid = serve(
            "HTTP/1.1 200 OK
Connection: close

",
            vec![b'a'; 100],
        );
        assert!(matches!(read(&unsaid, 10).await, Err(CalendarError::TooLarge(_))), "no length, stopped while reading");
    }

    #[test]
    fn links_stay_on_the_api_origin() {
        let base = url::Url::parse("https://graph.microsoft.com/v1.0/").unwrap();
        assert!(same_origin(&base, "https://graph.microsoft.com/v1.0/me/events?$skip=10").is_ok(), "same origin");
        for other in
            ["https://graph.microsoft.com.example/x", "http://graph.microsoft.com/x", "https://graph.microsoft.com:8443/x"]
        {
            assert!(matches!(same_origin(&base, other), Err(CalendarError::Unsafe(_))), "{other} refused");
        }
    }
}
