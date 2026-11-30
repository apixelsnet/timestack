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
pub mod pgp;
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
    /// A web API no longer has what was asked for.
    #[error("it is no longer on the mail server")]
    Gone,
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

/// The most read from one Gmail or Graph JSON answer: a whole message in
/// base64 (Gmail takes up to 25 MB, and base64 adds a third) fits.
pub(crate) const MAX_JSON_BYTES: usize = 64 << 20;
/// The most read for one message's MIME (Outlook takes up to 150 MB).
pub(crate) const MAX_MIME_BYTES: usize = 160 << 20;

/// Reads an answer's bytes, at most `max`: a declared length over it is
/// refused at once, and anything longer is cut off while reading.
pub(crate) async fn read_bytes(mut resp: reqwest::Response, max: usize) -> Result<Vec<u8>> {
    let too_large = || MailError::Api(format!("the answer is larger than {} MB", max >> 20));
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
    Ok(buf)
}

/// An answer whose status says the request was done.
pub(crate) fn done(resp: reqwest::Response) -> Result<reqwest::Response> {
    match resp.status().as_u16() {
        401 | 403 => Err(MailError::Token),
        404 | 410 => Err(MailError::Gone),
        s if !(200..300).contains(&s) => Err(MailError::Api(format!("the server answered {s}"))),
        _ => Ok(resp),
    }
}

pub(crate) async fn json<T: serde::de::DeserializeOwned>(resp: reqwest::Response) -> Result<T> {
    Ok(serde_json::from_slice(&read_bytes(done(resp)?, MAX_JSON_BYTES).await?)?)
}

pub(crate) async fn ok(resp: reqwest::Response) -> Result<()> {
    done(resp).map(|_| ())
}

/// Result of a mail call.
pub type Result<T> = std::result::Result<T, MailError>;

impl From<async_imap::error::Error> for MailError {
    fn from(e: async_imap::error::Error) -> Self {
        match e {
            // The network failed or the server stopped answering: not something the server said.
            async_imap::error::Error::Io(io) => Self::Io(io),
            async_imap::error::Error::ConnectionLost => Self::Io(imap::ended()),
            other => Self::Imap(other.to_string()),
        }
    }
}
