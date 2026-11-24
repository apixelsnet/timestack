//! Email: reading and cleaning messages, sorting them into stacks, finding
//! dates in them, IMAP and SMTP, and composing.
//!
//! Feature doc: docs/features/14-mail-accounts-and-reading.md

pub mod clean;
pub mod compose;
pub mod extract;
pub mod imap;
pub mod parse;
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
}

/// Result of a mail call.
pub type Result<T> = std::result::Result<T, MailError>;

impl From<async_imap::error::Error> for MailError {
    fn from(e: async_imap::error::Error) -> Self {
        Self::Imap(e.to_string())
    }
}
