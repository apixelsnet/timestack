//! Calendars from elsewhere: iCalendar (.ics) files and links, and CalDAV
//! servers such as iCloud, Fastmail and Nextcloud. Google and Microsoft
//! arrive in their own modules (docs/features/04-google.md, 05-microsoft.md).
//!
//! Feature doc: docs/features/06-caldav-and-ics.md

pub mod caldav;
pub mod feed;
pub mod ics;
pub mod map;
mod xml;

/// What can go wrong talking to a calendar server.
#[derive(Debug, thiserror::Error)]
pub enum CalendarError {
    /// The network request failed.
    #[error("could not reach the server: {0}")]
    Http(#[from] reqwest::Error),
    /// The server refused the user name or password.
    #[error("the server did not accept the user name or password")]
    Auth,
    /// The server answered with an error.
    #[error("the server answered {0}")]
    Status(u16),
    /// The address is not a valid URL.
    #[error("not a web address: {0}")]
    Url(#[from] url::ParseError),
    /// The server's answer could not be read.
    #[error("unexpected answer from the server: {0}")]
    Parse(String),
    /// No calendars were found at the address.
    #[error("no calendars found at that address")]
    NoCalendars,
}

/// Result of a calendar call.
pub type Result<T> = std::result::Result<T, CalendarError>;

/// The user agent sent with every request.
pub const USER_AGENT: &str = concat!("TimeStack/", env!("CARGO_PKG_VERSION"));
