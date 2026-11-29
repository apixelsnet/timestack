//! Reading a raw message (RFC 5322 and MIME) into what TimeStack keeps.

use mail_parser::MessageParser;
use timestack_core::mail::Protection;
use timestack_core::mail::{Attachment, Contact};

/// A message read from its raw form.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Parsed {
    /// Message-ID.
    pub message_id: String,
    /// The conversation's root message ID.
    pub thread: String,
    /// In-Reply-To.
    pub in_reply_to: String,
    /// From.
    pub from: Contact,
    /// To.
    pub to: Vec<Contact>,
    /// Cc.
    pub cc: Vec<Contact>,
    /// Subject.
    pub subject: String,
    /// Date, Unix milliseconds.
    pub date: i64,
    /// The HTML body as sent, not cleaned.
    pub html: String,
    /// The text body (made from the HTML when there is none).
    pub text: String,
    /// The first words of the text.
    pub snippet: String,
    /// Attachments.
    pub attachments: Vec<Attachment>,
    /// List-Unsubscribe address.
    pub unsubscribe: Option<String>,
    /// From a mailing list.
    pub list: bool,
    /// Marked as sent by a machine (`Auto-Submitted` other than `no`, RFC 3834).
    pub auto_submitted: bool,
    /// A calendar part (`text/calendar`), such as an invitation.
    pub calendar: Option<String>,
    /// Encrypted or signed with OpenPGP (docs/features/43-encrypted-email.md).
    pub protection: Protection,
    /// The sender's public key from an Autocrypt header, armored.
    pub autocrypt: Option<String>,
}

fn contact(name: Option<&str>, address: Option<&str>) -> Option<Contact> {
    let address = address?.trim().to_lowercase();
    if address.is_empty() {
        return None;
    }
    Some(Contact { name: name.unwrap_or_default().trim().trim_matches('"').to_owned(), address })
}

/// Collapses the text's whitespace and keeps the first `n` characters.
#[must_use]
pub fn snippet(text: &str, n: usize) -> String {
    let words: Vec<&str> = text.split_whitespace().filter(|w| !w.starts_with('>')).collect();
    let mut s: String = words.join(" ").chars().take(n).collect();
    if s.chars().count() == n {
        s.push('…');
    }
    s
}

/// Reads a raw message; `None` when it is not one.
#[must_use]
pub fn parse(raw: &[u8]) -> Option<Parsed> {
    let msg = MessageParser::default().parse(raw)?;
    let from = msg.from().and_then(|l| l.first()).and_then(|m| contact(m.name(), m.address())).unwrap_or_default();
    let contacts_of = |l: Option<mail_parser::AddressList<'_>>| -> Vec<Contact> {
        l.map(|l| l.mailboxes().filter_map(|m| contact(m.name(), m.address())).collect()).unwrap_or_default()
    };
    let message_id = msg.message_id().unwrap_or_default().to_owned();
    let in_reply_to = msg.in_reply_to().and_then(|t| t.first()).unwrap_or_default().to_owned();
    let root = msg.references().and_then(|t| t.first()).map(str::to_owned).filter(|r| !r.is_empty());
    let thread = root.or_else(|| Some(in_reply_to.clone()).filter(|r| !r.is_empty())).unwrap_or_else(|| message_id.clone());
    let html = msg.body_html(0).map(|h| h.into_owned()).unwrap_or_default();
    let text = msg.body_text(0).map(|t| t.into_owned()).unwrap_or_default();
    let mut attachments = Vec::new();
    for (index, part) in msg.attachments().enumerate() {
        let mime = part
            .content_type()
            .map(|c| format!("{}/{}", c.ctype(), c.subtype().unwrap_or("octet-stream")))
            .unwrap_or_else(|| "application/octet-stream".to_owned());
        let name = part.attachment_name().map(str::to_owned).unwrap_or_else(|| format!("attachment-{}", index + 1));
        attachments.push(Attachment { index, name, mime, size: part.decoded_len() });
    }
    let calendar = msg
        .parts()
        .find(|p| {
            p.content_type().is_some_and(|c| {
                c.ctype().eq_ignore_ascii_case("text") && c.subtype().is_some_and(|s| s.eq_ignore_ascii_case("calendar"))
            })
        })
        .map(|p| String::from_utf8_lossy(&p.decoded()).into_owned());
    // Calendar files that are attachments are invitations too.
    let attachments: Vec<Attachment> =
        attachments.into_iter().filter(|a| !(calendar.is_some() && a.mime == "text/calendar")).collect();
    let unsubscribe = msg.list_unsubscribe().and_then(|l| {
        l.mailboxes()
            .filter_map(|m| m.address().map(str::to_owned))
            .find(|a| a.starts_with("https://") || a.starts_with("mailto:"))
            .or_else(|| l.first().and_then(|m| m.address().map(str::to_owned)))
    });
    let raw_text = String::from_utf8_lossy(&raw[..raw.len().min(16_384)]).to_lowercase();
    let list = unsubscribe.is_some()
        || raw_text.contains("\nlist-id:")
        || raw_text.contains("\nprecedence: bulk")
        || raw_text.contains("\nprecedence: list");
    // Header names are matched at the start of a line, before the body.
    let head = raw_text.split("\r\n\r\n").next().unwrap_or_default().split("\n\n").next().unwrap_or_default();
    let auto_submitted = head.lines().any(|l| l.strip_prefix("auto-submitted:").is_some_and(|v| v.trim() != "no"));
    let from_address = from.address.clone();
    let protection = crate::pgp::protection(raw);
    let mut parsed = Parsed {
        message_id,
        thread,
        in_reply_to,
        from,
        to: contacts_of(msg.to()),
        cc: contacts_of(msg.cc()),
        subject: msg.subject().unwrap_or("(No subject)").trim().to_owned(),
        date: msg.date().map_or(0, |d| d.to_timestamp() * 1000),
        snippet: snippet(&text, 160),
        html,
        text,
        attachments,
        unsubscribe,
        list,
        auto_submitted,
        calendar,
        protection,
        autocrypt: crate::pgp::read_autocrypt(raw, &from_address),
    };
    if protection == Protection::Encrypted {
        // Nothing of an encrypted body is kept readable: it is read with the key when opened.
        parsed.html = String::new();
        parsed.text = String::new();
        parsed.snippet = "Encrypted email".to_owned();
        parsed.attachments = Vec::new();
        parsed.calendar = None;
    }
    if protection == Protection::Signed {
        // The signature file is not an attachment to open.
        parsed.attachments.retain(|a| a.mime != "application/pgp-signature");
    }
    Some(parsed)
}

/// Reads the content of a decrypted email: what [`parse`] reads, for an
/// entity that has only content headers (and perhaps a protected subject).
#[must_use]
pub fn parse_inner(inner: &[u8]) -> Option<Parsed> {
    let mut with_head = b"From: <>\r\n".to_vec();
    with_head.extend_from_slice(inner);
    let mut p = parse(&with_head)?;
    p.protection = Protection::Plain;
    p.autocrypt = None;
    Some(p)
}

/// The bytes of one attachment of a raw message.
#[must_use]
pub fn attachment(raw: &[u8], index: usize) -> Option<Vec<u8>> {
    let msg = MessageParser::default().parse(raw)?;
    msg.attachments().nth(index).map(|p| p.decoded().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) const SAMPLE: &[u8] = b"From: \"Sam Lee\" <Sam@Example.com>\r\nTo: Ana <ana@example.com>, bo@example.com\r\nSubject: Lunch on Friday?\r\nDate: Tue, 24 Nov 2026 09:15:00 +0000\r\nMessage-ID: <m2@example.com>\r\nIn-Reply-To: <m1@example.com>\r\nReferences: <m0@example.com> <m1@example.com>\r\nMIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=\"b1\"\r\n\r\n--b1\r\nContent-Type: multipart/alternative; boundary=\"b2\"\r\n\r\n--b2\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nHi Ana,\r\n\r\nAre you free for lunch on Friday at 12:30?\r\n\r\n--b2\r\nContent-Type: text/html; charset=utf-8\r\n\r\n<p>Hi Ana,</p><p>Are you free for <b>lunch</b> on Friday at 12:30?</p><img src=\"https://track.example.com/p.gif\"><script>alert(1)</script>\r\n--b2--\r\n--b1\r\nContent-Type: application/pdf; name=\"menu.pdf\"\r\nContent-Disposition: attachment; filename=\"menu.pdf\"\r\nContent-Transfer-Encoding: base64\r\n\r\nJVBERi0xLjQK\r\n--b1--\r\n";

    #[test]
    fn reads_people_bodies_threads_and_attachments() {
        let p = parse(SAMPLE).unwrap();
        assert_eq!(p.from, Contact { name: "Sam Lee".into(), address: "sam@example.com".into() }, "from, lower-case address");
        assert_eq!(p.to.len(), 2, "two recipients");
        assert_eq!(p.subject, "Lunch on Friday?", "subject");
        assert_eq!(p.thread, "m0@example.com", "thread root from References");
        assert_eq!(p.in_reply_to, "m1@example.com", "reply to");
        assert_eq!(p.date, 1_795_511_700_000, "date");
        assert!(p.html.contains("<b>lunch</b>"), "html kept");
        assert!(p.snippet.starts_with("Hi Ana, Are you free"), "snippet: {}", p.snippet);
        assert_eq!(p.attachments.len(), 1, "one attachment");
        assert_eq!(
            (p.attachments[0].name.as_str(), p.attachments[0].mime.as_str(), p.attachments[0].size),
            ("menu.pdf", "application/pdf", 9),
            "attachment"
        );
        assert_eq!(attachment(SAMPLE, 0).unwrap(), b"%PDF-1.4\n", "attachment bytes");
        assert!(!p.list, "not a list");
    }
}
