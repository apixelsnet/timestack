//! Email as TimeStack keeps it: messages, folders, stacks and attachments.
//!
//! Feature doc: docs/features/14-mail-accounts-and-reading.md

use serde::{Deserialize, Serialize};

use crate::Id;

/// A person: a name and an address.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contact {
    /// Display name; may be empty.
    #[serde(default)]
    pub name: String,
    /// Email address, lower case.
    pub address: String,
}

impl Contact {
    /// The name, or the address when there is no name.
    #[must_use]
    pub fn label(&self) -> &str {
        if self.name.is_empty() { &self.address } else { &self.name }
    }
}

/// Where an inbox message is filed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stack {
    /// People who wrote to you.
    #[default]
    People,
    /// Invitations, bookings and anything with a date.
    Plans,
    /// Notifications from services.
    Updates,
    /// Mailing lists and newsletters.
    Newsletters,
    /// Orders, receipts and invoices.
    Receipts,
}

impl Stack {
    /// The name stored in the database.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::People => "people",
            Self::Plans => "plans",
            Self::Updates => "updates",
            Self::Newsletters => "newsletters",
            Self::Receipts => "receipts",
        }
    }

    /// The stack stored under `name`.
    ///
    /// ```
    /// use timestack_core::mail::Stack;
    /// assert_eq!(Stack::named("updates"), Some(Stack::Updates));
    /// assert_eq!(Stack::named("other"), None);
    /// ```
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        [Self::People, Self::Plans, Self::Updates, Self::Newsletters, Self::Receipts].into_iter().find(|s| s.name() == name)
    }
}

/// A file attached to a message.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attachment {
    /// Its place among the message's attachments.
    pub index: usize,
    /// File name.
    pub name: String,
    /// Media type, such as `application/pdf`.
    pub mime: String,
    /// Size in bytes.
    pub size: usize,
}

/// Something in an email that belongs on the calendar or task list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    /// `invite`, `reservation`, `due`.
    pub kind: String,
    /// What it is, such as "Flight to Tokyo".
    pub title: String,
    /// The day, `YYYY-MM-DD`.
    pub date: String,
    /// Start in minutes from midnight; `None` for all day.
    #[serde(default)]
    pub start: Option<u16>,
    /// End in minutes from midnight.
    #[serde(default)]
    pub end: Option<u16>,
    /// Where.
    #[serde(default)]
    pub location: String,
    /// The invitation's UID, for answering it.
    #[serde(default)]
    pub uid: String,
    /// Who sent the invitation.
    #[serde(default)]
    pub organizer: String,
}

/// One email, without its body.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    /// Its ID in TimeStack.
    pub id: Id,
    /// The account it belongs to.
    pub account: Id,
    /// Folder: `inbox`, `sent`, `drafts`, `archive`, `trash`, `spam`, or a folder name.
    pub folder: String,
    /// Its place at the provider: IMAP `folder/uid`, Gmail or Graph ID.
    pub remote: String,
    /// The conversation it belongs to.
    pub thread: String,
    /// The Message-ID header.
    #[serde(default)]
    pub message_id: String,
    /// Sender.
    pub from: Contact,
    /// Recipients.
    #[serde(default)]
    pub to: Vec<Contact>,
    /// Copied.
    #[serde(default)]
    pub cc: Vec<Contact>,
    /// Subject.
    pub subject: String,
    /// The first words of the text.
    #[serde(default)]
    pub snippet: String,
    /// When it was sent, Unix milliseconds.
    pub date: i64,
    /// Not read yet.
    #[serde(default)]
    pub unread: bool,
    /// Starred (flagged).
    #[serde(default)]
    pub starred: bool,
    /// Kept at the top of the list.
    #[serde(default)]
    pub pinned: bool,
    /// Quiet: no notifications, left out of Today.
    #[serde(default)]
    pub muted: bool,
    /// Its stack in the inbox.
    #[serde(default)]
    pub stack: Stack,
    /// Hidden until this time, Unix milliseconds.
    #[serde(default)]
    pub snoozed: Option<i64>,
    /// A task was made from it.
    #[serde(default)]
    pub tasked: bool,
    /// Its attachments.
    #[serde(default)]
    pub attachments: Vec<Attachment>,
    /// The List-Unsubscribe address.
    #[serde(default)]
    pub unsubscribe: Option<String>,
    /// Remote images in the body.
    #[serde(default)]
    pub images: bool,
    /// Something to put on the calendar.
    #[serde(default)]
    pub suggestion: Option<Suggestion>,
    /// Needs a reply: from a person, asks something, not answered yet.
    #[serde(default)]
    pub needs_reply: bool,
    /// The In-Reply-To header.
    #[serde(default)]
    pub in_reply_to: String,
    /// OpenPGP: encrypted, signed, or neither (docs/features/43-encrypted-email.md).
    #[serde(default)]
    pub protection: Protection,
}

/// One of your own OpenPGP keys, for an address you send from
/// (docs/features/43-encrypted-email.md). The private key is kept sealed:
/// encrypted with a key held in the system's secret store, so the database
/// and its backups never hold it readable.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnKey {
    /// Its ID.
    pub id: Id,
    /// The address it is for, lower case.
    pub address: String,
    /// Its fingerprint, upper-case hex.
    pub fingerprint: String,
    /// The public key, armored: what others need to write to you.
    pub public: String,
    /// The private key, sealed (base64); never sent to the window.
    #[serde(default)]
    pub sealed: String,
    /// When it was made or added, Unix milliseconds.
    pub created: i64,
}

/// How an email is protected with OpenPGP.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Protection {
    /// Neither encrypted nor signed.
    #[default]
    Plain,
    /// Signed; the body is readable without a key.
    Signed,
    /// Encrypted (and perhaps signed inside): the body is read with the
    /// private key when the email is opened, and never stored readable.
    Encrypted,
}

/// Splits an email's text into what its writer wrote and the earlier email
/// it quotes, at the first quote line: `> …`, `On … wrote:` (also when
/// wrapped over two lines), `-----Original Message-----`, or an Outlook
/// `From:` header followed by `Sent:` or `Date:`. The quote is empty when
/// there is none, and when nothing comes before it (a reply written between
/// the quoted lines is kept whole).
#[must_use]
pub fn split_quote(text: &str) -> (&str, &str) {
    match quote_at(text) {
        Some(at) if !text[..at].trim().is_empty() => (text[..at].trim_end(), text[at..].trim()),
        _ => (text, ""),
    }
}

/// Where the first quote line of [`split_quote`] starts, in bytes.
#[must_use]
pub fn quote_at(text: &str) -> Option<usize> {
    let mut lines = Vec::new();
    let mut pos = 0;
    for line in text.split_inclusive('\n') {
        lines.push((pos, line.trim()));
        pos += line.len();
    }
    lines.iter().enumerate().find_map(|(i, &(start, t))| {
        let next = lines.get(i + 1).map_or("", |&(_, l)| l);
        let soon = |head: &str| lines.iter().skip(i + 1).take(4).any(|&(_, l)| l.starts_with(head));
        let wrapped = next.ends_with("wrote:") && !next.starts_with("On ") && t.len() + next.len() < 240;
        let quote = t.starts_with('>')
            || (t.starts_with("On ") && (t.ends_with("wrote:") || wrapped))
            || (t.starts_with("-----") && t.to_ascii_lowercase().contains("original message"))
            || (t.len() >= 10 && t.chars().all(|c| c == '_') && next.starts_with("From:"))
            || (t.starts_with("From:") && (soon("Sent:") || soon("Date:")));
        quote.then_some(start)
    })
}

#[cfg(test)]
mod tests {
    use super::split_quote;

    #[test]
    fn quotes_are_split_off() {
        let gmail = "Acknowledged.\n\nOn Fri, Nov 27, 2026 at 3:27 PM <a@example.net> wrote:\n\n> Dear Sir,\n> Please test.\n";
        assert_eq!(
            split_quote(gmail),
            ("Acknowledged.", "On Fri, Nov 27, 2026 at 3:27 PM <a@example.net> wrote:\n\n> Dear Sir,\n> Please test.")
        );
        let wrapped = "Yes.\n\nOn Fri, Nov 27, 2026 at 3:27 PM Sam Lee <a@example.net>\nwrote:\n> Can you?";
        assert_eq!(split_quote(wrapped).0, "Yes.");
        let outlook =
            "Fine by me.\n\n________________________________\nFrom: Sam <a@example.net>\nSent: Friday\nSubject: Plan\n\nOld";
        assert_eq!(split_quote(outlook).0, "Fine by me.");
        let original = "Noted.\n-----Original Message-----\nFrom: Sam";
        assert_eq!(split_quote(original).0, "Noted.");
        assert_eq!(split_quote("On Monday we start.\nSee you."), ("On Monday we start.\nSee you.", ""), "no quote");
        let inline = "> Can you come?\nYes.\n> At ten?\nBetter eleven.";
        assert_eq!(split_quote(inline), (inline, ""), "a reply between the quoted lines is kept whole");
    }
}
