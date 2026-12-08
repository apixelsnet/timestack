//! When new email is announced, and in what words. Email that arrives close
//! together is one notification, and the next one waits until some minutes
//! after the last, so a busy mailbox does not bring one for each email.
//!
//! Feature doc: docs/features/26-reminders.md

use crate::Id;

/// Email that arrives within this time is announced together, in milliseconds.
pub const GATHER_MS: i64 = 4_000;
/// The least time between two notifications at first, in minutes.
const EVERY: i64 = 5;
/// More than this many are counted as "999+".
pub const MOST: usize = 999;

/// The least time between two notifications of new email, in milliseconds:
/// the `mailEvery` setting, in minutes (0: as it arrives).
#[must_use]
pub fn every_ms(settings: &serde_json::Value) -> i64 {
    let minutes = settings.get("mailEvery").and_then(serde_json::Value::as_i64).filter(|m| (0..=60).contains(m));
    minutes.unwrap_or(EVERY) * 60_000
}

/// An email that was not announced yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewMail {
    /// Its ID.
    pub id: Id,
    /// Its sender, as shown.
    pub from: String,
    /// Its subject.
    pub subject: String,
    /// When it was sent, Unix milliseconds.
    pub date: i64,
}

/// What a notification of new email says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notice {
    /// The one email that came in.
    One(NewMail),
    /// Several: their number, and who they are from.
    Many {
        /// Such as "5 new emails".
        title: String,
        /// Such as "From Sam Lee, Kim Park and 2 others".
        line: String,
        /// How many came in.
        total: usize,
        /// Who they are from, newest first, each once.
        from: Vec<String>,
    },
}

/// New email that waits to be announced.
#[derive(Debug, Default)]
pub struct Waiting {
    mail: Vec<NewMail>,
    /// When the first of `mail` came in, Unix milliseconds.
    since: i64,
    /// When the last notification was shown.
    last: Option<i64>,
}

impl Waiting {
    /// Nothing waits.
    #[must_use]
    pub const fn new() -> Self {
        Self { mail: Vec::new(), since: 0, last: None }
    }

    /// Adds email that just came in.
    pub fn add(&mut self, mail: Vec<NewMail>, now: i64) {
        if self.mail.is_empty() {
            self.since = now;
        }
        for m in mail {
            if self.mail.len() <= MOST && !self.mail.iter().any(|x| x.id == m.id) {
                self.mail.push(m);
            }
        }
    }

    /// How long until what waits is announced, in milliseconds; `None` when
    /// nothing waits.
    #[must_use]
    pub fn due_in(&self, now: i64, every: i64) -> Option<i64> {
        if self.mail.is_empty() {
            return None;
        }
        // Times ahead of the clock (it was set back) do not hold anything up.
        let gathered = self.since.min(now) + GATHER_MS;
        let spaced = self.last.filter(|last| *last <= now).map_or(gathered, |last| last + every);
        Some((gathered.max(spaced) - now).max(0))
    }

    /// Forgets what waits, without announcing it.
    pub fn clear(&mut self) {
        self.mail.clear();
    }

    /// Takes what waits. Nothing waits after this; see [`Waiting::shown`].
    pub fn take(&mut self) -> Vec<NewMail> {
        std::mem::take(&mut self.mail)
    }

    /// A notification was shown: the next one is spaced from it.
    pub const fn shown(&mut self, now: i64) {
        self.last = Some(now);
    }
}

/// The notification for these emails; `None` for none.
#[must_use]
pub fn notice(mut mail: Vec<NewMail>) -> Option<Notice> {
    if mail.len() < 2 {
        return mail.pop().map(Notice::One);
    }
    mail.sort_by_key(|m| std::cmp::Reverse(m.date));
    let mut names: Vec<&str> = Vec::new();
    for m in &mail {
        if !names.contains(&m.from.as_str()) {
            names.push(&m.from);
        }
    }
    let from: Vec<String> = names.iter().map(|n| (*n).to_owned()).collect();
    let line = match names.as_slice() {
        [a] => format!("From {a}"),
        [a, b] => format!("From {a} and {b}"),
        [a, b, c] => format!("From {a}, {b} and {c}"),
        [a, b, rest @ ..] => format!("From {a}, {b} and {} others", rest.len()),
        [] => String::new(),
    };
    let count = if mail.len() > MOST { format!("{MOST}+") } else { mail.len().to_string() };
    Some(Notice::Many { title: format!("{count} new emails"), line, total: mail.len(), from })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn mail(id: &str, from: &str, date: i64) -> NewMail {
        NewMail { id: Id::from_string(id), from: from.into(), subject: format!("Subject {id}"), date }
    }

    #[test]
    fn email_close_together_is_announced_once_and_then_spaced() {
        let every = every_ms(&json!({}));
        assert_eq!(every, 300_000, "five minutes at first");
        let mut w = Waiting::new();
        assert_eq!(w.due_in(1_000, every), None, "nothing waits");
        w.add(vec![mail("1", "Sam", 1)], 1_000);
        // Another account's sync, two seconds later, and the same email once more.
        w.add(vec![mail("2", "Kim", 2), mail("1", "Sam", 1)], 3_000);
        assert_eq!(w.due_in(3_000, every), Some(2_000), "soon after the first, not after each one");
        assert_eq!(w.due_in(9_000, every), Some(0), "due");
        assert_eq!(w.take().len(), 2, "each email once");
        w.shown(9_000);
        assert_eq!(w.due_in(9_000, every), None, "all announced");

        w.add(vec![mail("3", "Ana", 3)], 10_000);
        assert_eq!(w.due_in(10_000, every), Some(299_000), "five minutes after the last one");
        assert_eq!(w.due_in(10_000, 0), Some(GATHER_MS), "a shorter time counts at once");
        assert_eq!(w.due_in(400_000, every), Some(0), "due later");
        assert_eq!(w.due_in(5_000, every), Some(GATHER_MS), "the clock was set back");
        w.clear();
        assert_eq!(w.due_in(400_000, every), None, "forgotten");
        w.add((0..2_000).map(|i| mail(&i.to_string(), "Sam", i)).collect(), 500_000);
        assert_eq!(w.take().len(), MOST + 1, "only so many are kept");
    }

    #[test]
    fn the_words_of_a_notification() {
        assert_eq!(notice(vec![]), None, "nothing");
        assert_eq!(notice(vec![mail("1", "Sam", 1)]), Some(Notice::One(mail("1", "Sam", 1))), "one says what it is");
        let words = |names: &[&str]| {
            let all = names.iter().zip(1..).map(|(n, i)| mail(&i.to_string(), n, i)).collect();
            match notice(all) {
                Some(Notice::Many { title, line, .. }) => format!("{title}: {line}"),
                other => format!("{other:?}"),
            }
        };
        assert_eq!(words(&["Sam", "Sam"]), "2 new emails: From Sam", "one sender once");
        assert_eq!(words(&["Sam", "Kim"]), "2 new emails: From Kim and Sam", "newest first");
        assert_eq!(words(&["Sam", "Kim", "Ana"]), "3 new emails: From Ana, Kim and Sam", "three");
        assert_eq!(words(&["Sam", "Kim", "Ana", "Lee", "Lee"]), "5 new emails: From Lee, Ana and 2 others", "more");
        let many = notice((0..1_000).map(|i| mail(&i.to_string(), "Sam", i)).collect());
        assert!(matches!(many, Some(Notice::Many { title, .. }) if title == "999+ new emails"), "a lot");
    }

    #[test]
    fn the_time_between_notifications() {
        assert_eq!(every_ms(&json!({ "mailEvery": 0 })), 0, "as it arrives");
        assert_eq!(every_ms(&json!({ "mailEvery": 60 })), 3_600_000, "an hour");
        for odd in [json!({ "mailEvery": -5 }), json!({ "mailEvery": 100_000 }), json!({ "mailEvery": "often" })] {
            assert_eq!(every_ms(&odd), 300_000, "{odd}");
        }
    }
}
