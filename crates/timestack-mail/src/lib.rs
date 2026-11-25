//! Email: reading and cleaning messages, sorting them into stacks, finding
//! dates in them, IMAP and SMTP, and composing.
//!
//! Feature doc: docs/features/14-mail-accounts-and-reading.md

pub mod b64;
pub mod clean;
pub mod compose;
pub mod extract;
pub mod gmail;
pub mod graph;
pub mod imap;
pub mod import;
pub mod parse;
pub mod rules;
pub mod smtp;
pub mod stacks;

/// What can go wrong with mail.
#[derive(Debug, thiserror::Error)]
pub enum MailError {
    /// The network or the server failed.
    #[error("{0}")]
    Io(#[from] std::io::Error),
    /// The IMAP server refused.
    #[error("the mail server said: {0}")]
    Imap(String),
    /// The user name or password was refused.
    #[error("the mail server did not accept the user name or password")]
    Auth,
    /// Sending failed.
    #[error("sending failed: {0}")]
    Smtp(String),
    /// A message could not be read or written.
    #[error("{0}")]
    Format(String),
    /// A web API refused or failed.
    #[error("{0}")]
    Api(String),
    /// The access token was refused; sign in again.
    #[error("sign in again: access to the mailbox was refused")]
    Token,
}

impl From<reqwest::Error> for MailError {
    /// Without the address, which can carry a private link, so it never
    /// reaches a message or the log.
    fn from(e: reqwest::Error) -> Self {
        Self::Api(e.without_url().to_string())
    }
}

impl From<serde_json::Error> for MailError {
    fn from(e: serde_json::Error) -> Self {
        Self::Api(format!("unexpected answer: {e}"))
    }
}

/// The user agent sent with every web request.
pub const USER_AGENT: &str = concat!("TimeStack/", env!("CARGO_PKG_VERSION"));

pub(crate) async fn json<T: serde::de::DeserializeOwned>(resp: reqwest::Response) -> Result<T> {
    match resp.status().as_u16() {
        401 | 403 => Err(MailError::Token),
        s if !(200..300).contains(&s) => Err(MailError::Api(format!("the server answered {s}"))),
        _ => Ok(serde_json::from_str(&resp.text().await?)?),
    }
}

pub(crate) async fn ok(resp: reqwest::Response) -> Result<()> {
    match resp.status().as_u16() {
        401 | 403 => Err(MailError::Token),
        s if !(200..300).contains(&s) => Err(MailError::Api(format!("the server answered {s}"))),
        _ => Ok(()),
    }
}

/// Result of a mail call.
pub type Result<T> = std::result::Result<T, MailError>;

impl From<async_imap::error::Error> for MailError {
    fn from(e: async_imap::error::Error) -> Self {
        Self::Imap(e.to_string())
    }
}
