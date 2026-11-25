//! Accounts: where calendars (and later mail) come from.
//!
//! Feature doc: docs/features/06-caldav-and-ics.md

use serde::{Deserialize, Serialize};

use crate::{Id, SpaceId};

/// The kind of account.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AccountKind {
    /// A CalDAV server: iCloud, Fastmail, Nextcloud and others.
    CalDav,
    /// A subscribed .ics link, read-only.
    Ics,
    /// Google.
    Google,
    /// Microsoft 365 or Outlook.com.
    Microsoft,
    /// An IMAP mailbox.
    Imap,
}

impl AccountKind {
    /// Minutes between syncs.
    #[must_use]
    pub const fn sync_minutes(self) -> i64 {
        match self {
            Self::Ics => 60,
            Self::CalDav | Self::Google | Self::Microsoft | Self::Imap => 2,
        }
    }
}

/// A connected account. Its password or token is kept by the operating
/// system's secret store under [`Account::secret_key`], never here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    /// Its ID.
    pub id: Id,
    /// What it is.
    pub kind: AccountKind,
    /// Name shown in Settings › Accounts.
    pub name: String,
    /// Server or link address.
    #[serde(default)]
    pub url: String,
    /// User name or email address.
    #[serde(default)]
    pub user: String,
    /// The space new calendars of this account go to.
    #[serde(default)]
    pub space: Option<SpaceId>,
    /// Last successful sync, Unix milliseconds; 0 for never.
    #[serde(default)]
    pub synced: i64,
    /// The last sync problem, in plain words.
    #[serde(default)]
    pub error: Option<String>,
    /// The account also carries mail.
    #[serde(default)]
    pub mail: bool,
    /// For IMAP accounts: the outgoing server, such as `smtps://smtp.example.com:465`.
    #[serde(default)]
    pub smtp: String,
}

impl Account {
    /// The secret store key for this account's password or token.
    #[must_use]
    pub fn secret_key(&self) -> String {
        format!("TimeStack/{}", self.id)
    }

    /// Whether a sync is due at `now_ms`.
    #[must_use]
    pub fn sync_due(&self, now_ms: i64) -> bool {
        now_ms - self.synced >= self.kind.sync_minutes() * 60_000
    }
}
