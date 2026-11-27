//! Writing messages: MIME with text and HTML parts, attachments, and the
//! headers that keep replies in their conversation.
//!
//! Feature doc: docs/features/15-mail-writing.md

use mail_builder::MessageBuilder;
use mail_builder::headers::address::Address;
use timestack_core::mail::Contact;

use crate::{MailError, Result};

/// A message to send.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Draft {
    /// Sender.
    pub from: Contact,
    /// Recipients.
    pub to: Vec<Contact>,
    /// Copied.
    pub cc: Vec<Contact>,
    /// Subject.
    pub subject: String,
    /// HTML body.
    pub html: String,
    /// The message this answers.
    pub in_reply_to: String,
    /// Files: name, media type, bytes.
    pub attachments: Vec<(String, String, Vec<u8>)>,
    /// A calendar part, such as an invitation reply.
    pub calendar: Option<String>,
}

/// Reads "Sam <sam@x.com>, bo@x.com; Kim Lee <kim@x.com>" into contacts.
#[must_use]
pub fn contacts(list: &str) -> Vec<Contact> {
    list.split([',', ';'])
        .filter_map(|part| {
            let part = part.trim();
            if part.is_empty() {
                return None;
            }
            match (part.rfind('<'), part.rfind('>')) {
                (Some(a), Some(b)) if b > a => Some(Contact {
                    name: part[..a].trim().trim_matches('"').to_owned(),
                    address: part[a + 1..b].trim().to_lowercase(),
                }),
                _ => Some(Contact { name: String::new(), address: part.to_lowercase() }),
            }
        })
        .filter(|c| c.address.contains('@'))
        .collect()
}

fn text_of(html: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    let html =
        html.replace("<br>", "\n").replace("<br/>", "\n").replace("</p>", "\n\n").replace("</div>", "\n").replace("</li>", "\n");
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&nbsp;", " ").replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").trim().to_owned()
}

fn address(c: &Contact) -> Address<'_> {
    if c.name.is_empty() {
        Address::new_address(None::<&str>, c.address.as_str())
    } else {
        Address::new_address(Some(c.name.as_str()), c.address.as_str())
    }
}

/// The HTML part as a whole document: spam filters score a bare fragment
/// (no `<html>`) higher.
fn document(html: &str) -> String {
    let head = html.trim_start().get(..14).unwrap_or("").to_ascii_lowercase();
    if head.starts_with("<!doctype") || head.starts_with("<html") {
        return html.to_owned();
    }
    format!("<!DOCTYPE html>\r\n<html><head><meta charset=\"utf-8\"></head><body>{html}</body></html>")
}

/// Builds the raw message with the given Message-ID.
///
/// # Errors
/// When there is no recipient or the message cannot be written.
pub fn build(d: &Draft, message_id: &str) -> Result<Vec<u8>> {
    if d.to.is_empty() && d.cc.is_empty() {
        return Err(MailError::Format("add at least one recipient".into()));
    }
    let to: Vec<Address<'_>> = d.to.iter().map(address).collect();
    let mut b = MessageBuilder::new()
        .from(address(&d.from))
        .to(to)
        .subject(d.subject.as_str())
        .message_id(message_id)
        .text_body(text_of(&d.html))
        .html_body(document(&d.html));
    if !d.cc.is_empty() {
        let cc: Vec<Address<'_>> = d.cc.iter().map(address).collect();
        b = b.cc(cc);
    }
    if !d.in_reply_to.is_empty() {
        b = b.in_reply_to(d.in_reply_to.as_str()).references(d.in_reply_to.as_str());
    }
    for (name, mime, bytes) in &d.attachments {
        b = b.attachment(mime.as_str(), name.as_str(), bytes.as_slice());
    }
    if let Some(cal) = &d.calendar {
        b = b.attachment("text/calendar; method=REPLY", "reply.ics", cal.as_bytes());
    }
    b.write_to_vec().map_err(|e| MailError::Format(e.to_string()))
}

/// The address part of every recipient.
#[must_use]
pub fn recipients(d: &Draft) -> Vec<String> {
    d.to.iter().chain(&d.cc).map(|c| c.address.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse;

    #[test]
    fn builds_what_the_reader_reads() {
        let to = contacts("Sam Lee <Sam@Example.com>; bo@example.com, not-an-address");
        assert_eq!(to.len(), 2, "two valid recipients");
        let d = Draft {
            from: Contact { name: "Ana".into(), address: "ana@example.com".into() },
            to,
            subject: "Re: Lunch".into(),
            html: "<p>Yes &amp; see you <b>Friday</b>.</p>".into(),
            in_reply_to: "m2@example.com".into(),
            attachments: vec![("a.txt".into(), "text/plain".into(), b"hello".to_vec())],
            ..Draft::default()
        };
        let raw = build(&d, "new@timestack").unwrap();
        let p = parse(&raw).unwrap();
        assert_eq!(p.subject, "Re: Lunch", "subject");
        assert_eq!(p.in_reply_to, "m2@example.com", "threaded");
        assert!(p.text.contains("Yes & see you Friday."), "text part: {}", p.text);
        assert_eq!(p.attachments.len(), 1, "attachment");
        assert!(build(&Draft::default(), "x").is_err(), "no recipient");
        let text = String::from_utf8_lossy(&raw);
        for header in ["Date: ", "MIME-Version: 1.0", "Message-ID: <new@timestack>", "From: \"Ana\" <ana@example.com>"] {
            assert!(text.contains(header), "{header} in:\n{text}");
        }
        assert!(p.html.contains("<html>") && p.html.contains("<b>Friday</b>"), "a whole document: {}", p.html);
        assert_eq!(document("<html><body>x</body></html>"), "<html><body>x</body></html>", "kept as it is");
    }
}
