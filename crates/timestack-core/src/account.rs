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
    /// For IMAP accounts: the name the mail servers sign in with, when it
    /// is not the email address (iCloud with an address on your own domain
    /// signs in with the `@icloud.com` address). Empty: the email address.
    #[serde(default)]
    pub login: String,
    /// For IMAP accounts: other addresses this mailbox sends from, such as
    /// the addresses of an iCloud+ custom domain, whose mail all arrives in
    /// the one mailbox. Lowercase, without `user`.
    #[serde(default)]
    pub aliases: Vec<String>,
    /// Synced only when asked (Sync now), not every few minutes or when the
    /// server says new mail has come.
    #[serde(default)]
    pub manual: bool,
}

/// Addresses that are not email addresses, from [`parse_addresses`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("these are not email addresses: {}", .0.join(", "))]
pub struct BadAddresses(pub Vec<String>);

/// Reads a list of email addresses as typed or pasted: one per line, or
/// separated by commas, semicolons or spaces, each optionally in `<…>`.
/// Lowercase, in the order given, each once.
///
/// # Errors
/// Lists every entry that is not an email address.
pub fn parse_addresses(text: &str) -> Result<Vec<String>, BadAddresses> {
    let (mut good, mut bad) = (Vec::<String>::new(), Vec::new());
    for part in text.split(|c: char| c == ',' || c == ';' || c.is_whitespace()).filter(|p| !p.is_empty()) {
        let a = part.trim_start_matches('<').trim_end_matches('>').to_lowercase();
        let ok = a.split_once('@').is_some_and(|(local, domain)| {
            !local.is_empty()
                && !domain.contains('@')
                && domain.contains('.')
                && !domain.starts_with('.')
                && !domain.ends_with('.')
                && !a.contains("..")
        });
        if !ok {
            bad.push(part.to_owned());
        } else if !good.contains(&a) {
            good.push(a);
        }
    }
    if bad.is_empty() { Ok(good) } else { Err(BadAddresses(bad)) }
}

impl Account {
    /// Every address this account sends from: its own, then the others.
    pub fn addresses(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.user.as_str()).chain(self.aliases.iter().map(String::as_str))
    }

    /// Whether `address` is one of this account's (any case).
    #[must_use]
    pub fn sends_from(&self, address: &str) -> bool {
        self.addresses().any(|a| a.eq_ignore_ascii_case(address.trim()))
    }

    /// The name the mail servers sign in with: `login` when set, else the
    /// email address.
    #[must_use]
    pub fn sign_in_name(&self) -> &str {
        let login = self.login.trim();
        if login.is_empty() { &self.user } else { login }
    }

    /// The secret store key for this account's password or token.
    #[must_use]
    pub fn secret_key(&self) -> String {
        Self::secret_key_of(&self.id)
    }

    /// The secret store key for the password or token of the account `id`.
    #[must_use]
    pub fn secret_key_of(id: &Id) -> String {
        format!("TimeStack/{id}")
    }

    /// Whether a sync is due at `now_ms`; never for an account synced only
    /// when asked.
    #[must_use]
    pub fn sync_due(&self, now_ms: i64) -> bool {
        !self.manual && now_ms - self.synced >= self.kind.sync_minutes() * 60_000
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signs_in_with_the_login_when_set() {
        let json = r#"{"id":"01M8","kind":"imap","name":"Pixel","user":"me@example.net"}"#;
        let mut a: Account = serde_json::from_str(json).unwrap();
        assert_eq!(a.login, "", "older records have no login");
        assert!(!a.manual && a.sync_due(a.kind.sync_minutes() * 60_000), "older records sync on their own");
        a.manual = true;
        assert!(!a.sync_due(i64::MAX), "one synced only when asked is never due");
        a.manual = false;
        assert_eq!(a.sign_in_name(), "me@example.net");
        a.login = " me@icloud.com ".into();
        assert_eq!(a.sign_in_name(), "me@icloud.com");
        assert_eq!(a.user, "me@example.net", "mail is still sent from the address");
        assert!(a.aliases.is_empty(), "older records have no other addresses");
    }

    #[test]
    fn addresses_are_read_in_bulk() {
        let text = "hello@example.net, Sales@Example.net\n<billing@example.net>; hello@example.net\n\n  support@example.net ";
        assert_eq!(
            parse_addresses(text).unwrap(),
            ["hello@example.net", "sales@example.net", "billing@example.net", "support@example.net"],
            "any separator, lowercase, once each"
        );
        assert_eq!(parse_addresses("  \n ").unwrap(), Vec::<String>::new());
        assert_eq!(
            parse_addresses("ok@example.net, nope, a@b, x@@example.net, y@example..net").unwrap_err(),
            BadAddresses(vec!["nope".into(), "a@b".into(), "x@@example.net".into(), "y@example..net".into()]),
            "every bad one is named"
        );
    }

    #[test]
    fn a_mailbox_sends_from_its_other_addresses() {
        let json = r#"{"id":"01M8","kind":"imap","name":"Pixel","user":"me@example.net","aliases":["hello@example.net"]}"#;
        let a: Account = serde_json::from_str(json).unwrap();
        assert_eq!(a.addresses().collect::<Vec<_>>(), ["me@example.net", "hello@example.net"]);
        assert!(a.sends_from("Hello@Example.net "));
        assert!(!a.sends_from("other@example.net"));
    }
}
