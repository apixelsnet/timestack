//! Search words in mail search, such as `from:sam subject:"q4 numbers"
//! is:unread in:archive after:2026-11-01`. What is not a search word, or
//! has a value that means nothing, is searched as text.
//!
//! The window shows the same words as chips (`ui/src/lib/searchwords.ts`
//! keeps in step with this file).
//!
//! Feature doc: docs/features/10-filters-and-lenses.md

use jiff::civil::Date;

/// A state an email can be in, for `is:`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Not read yet.
    Unread,
    /// Read.
    Read,
    /// Starred.
    Starred,
    /// Pinned to the top of its list.
    Pinned,
    /// Its conversation is muted.
    Muted,
}

/// One word of a search, as understood.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Word {
    /// Text, searched in the subject, the people and the text of emails;
    /// also each word that is not a search word.
    Text(String),
    /// `from:`: the sender's name or address contains it.
    From(String),
    /// `to:` or `cc:`: a recipient's name or address contains it.
    To(String),
    /// `with:`: the email is from or to someone (Cc too) whose name or
    /// address contains it; several, split by commas, for any of them, as
    /// a person's card asks for all their addresses.
    With(String),
    /// `subject:`: the subject contains it.
    Subject(String),
    /// `has:file` (or `has:attachment`).
    HasFile,
    /// `has:link`: a link to an online meeting.
    HasLink,
    /// `is:unread`, `is:read`, `is:starred`, `is:pinned`, `is:muted`.
    Is(State),
    /// `in:`: a folder, by its name, such as `archive` or `Projects/Beacon`.
    In(String),
    /// `after:2026-11-01`: on that day or later.
    After(Date),
    /// `before:2026-11-01`: before that day.
    Before(Date),
    /// `space:`: a space, by its name.
    Space(String),
    /// `stack:`: one of the inbox's stacks.
    Stack(String),
}

/// The inbox's stacks, as `stack:` takes them.
pub const STACKS: [&str; 5] = ["people", "plans", "updates", "newsletters", "receipts"];

/// The pieces of a search: words, and values in double quotes kept whole,
/// as in `subject:"q4 numbers"` or `"slide 3"`.
fn pieces(q: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    for c in q.chars() {
        match c {
            '"' => quoted = !quoted,
            c if c.is_whitespace() && !quoted => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn date(v: &str) -> Option<Date> {
    v.replace('/', "-").parse::<Date>().ok()
}

/// One piece as a search word, or `None` when it is plain text.
fn word(piece: &str) -> Option<Word> {
    let (key, value) = piece.split_once(':')?;
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    let lower = value.to_lowercase();
    Some(match key.to_lowercase().as_str() {
        "from" => Word::From(value.to_owned()),
        "to" | "cc" => Word::To(value.to_owned()),
        "with" => Word::With(value.to_owned()),
        "subject" => Word::Subject(value.to_owned()),
        "has" => match lower.as_str() {
            "file" | "files" | "attachment" | "attachments" => Word::HasFile,
            "link" | "meeting" => Word::HasLink,
            _ => return None,
        },
        "is" => Word::Is(match lower.as_str() {
            "unread" => State::Unread,
            "read" => State::Read,
            "starred" => State::Starred,
            "pinned" => State::Pinned,
            "muted" => State::Muted,
            _ => return None,
        }),
        "in" => Word::In(value.to_owned()),
        "after" => Word::After(date(value)?),
        "before" => Word::Before(date(value)?),
        "space" => Word::Space(value.to_owned()),
        "stack" if STACKS.contains(&lower.as_str()) => Word::Stack(lower),
        _ => return None,
    })
}

/// The words of a search. Plain text comes as one [`Word::Text`] for each
/// piece, so a phrase in double quotes stays one.
#[must_use]
pub fn parse(q: &str) -> Vec<Word> {
    pieces(q).into_iter().map(|p| word(&p).unwrap_or(Word::Text(p))).collect()
}

/// The standard folder an `in:` name means, if it is one: `inbox`,
/// `sent`, `drafts`, `archive`, `spam`, `trash`, or the lists `starred`
/// and `snoozed`.
#[must_use]
pub fn standard_folder(name: &str) -> Option<&'static str> {
    Some(match name.to_lowercase().as_str() {
        "inbox" => "inbox",
        "sent" | "sent items" | "sent mail" => "sent",
        "drafts" | "draft" => "drafts",
        "archive" | "all mail" => "archive",
        "spam" | "junk" => "spam",
        "trash" | "deleted" | "deleted items" | "bin" => "trash",
        "starred" => "starred",
        "snoozed" => "snoozed",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_words() {
        let words = parse(r#"from:sam subject:"q4 numbers" is:unread has:file in:"Projects/Beacon" slide "page 3""#);
        assert_eq!(
            words,
            [
                Word::From("sam".into()),
                Word::Subject("q4 numbers".into()),
                Word::Is(State::Unread),
                Word::HasFile,
                Word::In("Projects/Beacon".into()),
                Word::Text("slide".into()),
                Word::Text("page 3".into()),
            ],
            "words, quoted values and a phrase"
        );
        assert_eq!(
            parse("after:2026-11-01 before:2026/12/01 space:Work stack:Receipts cc:kim has:link with:a@x.com,b@y.com"),
            [
                Word::After(jiff::civil::date(2026, 11, 1)),
                Word::Before(jiff::civil::date(2026, 12, 1)),
                Word::Space("Work".into()),
                Word::Stack("receipts".into()),
                Word::To("kim".into()),
                Word::HasLink,
                Word::With("a@x.com,b@y.com".into()),
            ],
            "dates, spaces, stacks"
        );
        assert_eq!(
            parse("is:lost after:soon re: note:x stack:other"),
            [
                Word::Text("is:lost".into()),
                Word::Text("after:soon".into()),
                Word::Text("re:".into()),
                Word::Text("note:x".into()),
                Word::Text("stack:other".into()),
            ],
            "what means nothing is text"
        );
        assert!(parse("   ").is_empty(), "nothing");
        assert_eq!(standard_folder("Deleted Items"), Some("trash"));
        assert_eq!(standard_folder("Projects"), None);
    }
}
