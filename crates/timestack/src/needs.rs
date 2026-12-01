//! Today's **Email that needs you**: unread email that asks something not
//! answered yet, or has something to put on the calendar that is still ahead.
//! One-time codes are left out: they are used at once, then worth nothing.
//!
//! Feature doc: docs/features/07-today.md

use jiff::civil::Date;
use timestack_core::mail::{Message, Suggestion};
use timestack_mail::stacks;
use timestack_store::{MailQuery, Store};

/// How many the card shows.
const SHOWN: usize = 3;
/// How many unread emails are looked at, newest first.
const LOOKED_AT: u32 = 200;

/// Whether an email only brings a one-time code or a link to sign in or to
/// confirm an address. Its text is read only when the subject leaves it open.
pub fn is_code(s: &Store, m: &Message) -> bool {
    stacks::one_time_code(&m.subject, || match s.message_body(&m.id) {
        Ok(Some((_, text))) if !text.trim().is_empty() => text,
        _ => m.snippet.clone(),
    })
}

/// Whether an event or booking is not over yet. A bill stays after its day:
/// it can still be unpaid.
fn ahead(x: &Suggestion, today: Date, minute: u16) -> bool {
    if x.kind == "due" {
        return true;
    }
    x.date.parse::<Date>().map_or(true, |day| day > today || (day == today && x.end.or(x.start).is_none_or(|end| end > minute)))
}

/// The newest emails that need the person, at most [`SHOWN`].
///
/// # Errors
/// When the database cannot be read.
pub fn list(s: &Store, accounts: Vec<String>, today: Date, minute: u16) -> timestack_store::Result<Vec<Message>> {
    let q = MailQuery { folder: "inbox".into(), accounts, unread: true, limit: LOOKED_AT, ..MailQuery::default() };
    let mut out = Vec::new();
    for mut m in s.messages(&q)? {
        if m.muted {
            continue;
        }
        m.needs_reply = m.needs_reply && !s.answered(&m)?;
        let dated = !m.tasked && m.suggestion.as_ref().is_some_and(|x| ahead(x, today, minute));
        if (m.needs_reply || dated) && !is_code(s, &m) {
            out.push(m);
            if out.len() == SHOWN {
                break;
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const TODAY: Date = jiff::civil::date(2026, 12, 1);

    /// An unread email in the inbox that needs a reply, with `more` changed.
    fn put(s: &mut Store, id: &str, date: i64, more: serde_json::Value) {
        let mut v = json!({
            "id": id, "account": "A", "folder": "inbox", "remote": id, "thread": format!("t-{id}"), "messageId": format!("{id}@x"),
            "from": { "name": "Sam", "address": "sam@x.com" }, "subject": format!("Email {id}"), "date": date, "unread": true,
            "needsReply": true,
        });
        let text = more.get("text").and_then(|t| t.as_str()).unwrap_or("Can you look at this?").to_owned();
        for (k, x) in more.as_object().unwrap().iter().filter(|(k, _)| *k != "text") {
            v[k] = x.clone();
        }
        s.put_message(&serde_json::from_value(v).unwrap(), "", &text, None).unwrap();
    }

    fn shown(s: &Store, minute: u16) -> Vec<String> {
        list(s, vec!["A".into()], TODAY, minute).unwrap().iter().map(|m| m.id.as_str().to_owned()).collect()
    }

    #[test]
    fn only_unread_email_that_still_needs_you() {
        let mut s = Store::open_in_memory().unwrap();
        put(&mut s, "asks", 100, json!({}));
        put(&mut s, "read", 99, json!({ "unread": false }));
        put(&mut s, "muted", 98, json!({ "muted": true }));
        put(&mut s, "archived", 97, json!({ "folder": "archive" }));
        put(&mut s, "plain", 96, json!({ "needsReply": false }));
        put(&mut s, "other", 95, json!({ "account": "B" }));
        // Seen: an expired code stayed on Today, also after it was opened.
        put(&mut s, "code", 94, json!({ "subject": "Partner Center - Action Center - Email Address Verification OTP" }));
        put(&mut s, "code2", 93, json!({ "subject": "Security code", "text": "Use this code: 123456. Questions?" }));
        assert_eq!(shown(&s, 600), ["asks"], "nothing else needs you");

        // Answered, and still unread.
        put(&mut s, "reply", 101, json!({ "folder": "sent", "thread": "t-asks", "unread": false, "needsReply": false }));
        assert!(shown(&s, 600).is_empty(), "an answered email does not need you");
        // They wrote again after that.
        put(&mut s, "again", 102, json!({ "thread": "t-asks" }));
        assert_eq!(shown(&s, 600), ["again"], "a newer question does");
        s.change_messages(&[timestack_core::Id::from_string("again")], |m| m.unread = false).unwrap();
        assert!(shown(&s, 600).is_empty(), "once read, it goes");
    }

    #[test]
    fn events_go_once_they_are_over_and_three_show() {
        let mut s = Store::open_in_memory().unwrap();
        let on = |kind: &str, date: &str, start: Option<u16>, end: Option<u16>| json!({ "needsReply": false, "suggestion": { "kind": kind, "title": "x", "date": date, "start": start, "end": end } });
        put(&mut s, "over", 1, on("invite", "2026-11-30", Some(600), Some(660)));
        put(&mut s, "now", 2, on("invite", "2026-12-01", Some(600), Some(660)));
        put(&mut s, "bill", 3, on("due", "2026-11-20", None, None));
        assert_eq!(shown(&s, 630), ["bill", "now"], "going on");
        assert_eq!(shown(&s, 660), ["bill"], "it ended");
        let mut added = on("reservation", "2026-12-09", None, None);
        added["tasked"] = json!(true);
        put(&mut s, "added", 4, added);
        assert_eq!(shown(&s, 660), ["bill"], "a task was made from it");
        for (id, date) in [("a", 10), ("b", 11), ("c", 12)] {
            put(&mut s, id, date, json!({}));
        }
        assert_eq!(shown(&s, 660), ["c", "b", "a"], "the newest three");
    }
}
