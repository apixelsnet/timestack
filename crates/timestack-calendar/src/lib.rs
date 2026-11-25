//! Calendars from elsewhere: iCalendar (.ics) files and links, and CalDAV
//! servers such as iCloud, Fastmail and Nextcloud. Google and Microsoft
//! arrive in their own modules (docs/features/04-google.md, 05-microsoft.md).
//!
//! Feature doc: docs/features/06-caldav-and-ics.md

mod b64;
pub mod caldav;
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

/// The user agent sent with every request.
pub const USER_AGENT: &str = concat!("TimeStack/", env!("CARGO_PKG_VERSION"));
