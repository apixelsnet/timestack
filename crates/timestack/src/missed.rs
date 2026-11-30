//! Emails a server has but did not send when a sync asked for them: it
//! refused, was too busy, or sent no text. A sync goes on past them, so one
//! email that cannot be read does not hold up the rest, and they are kept in
//! a list here and asked for again until they come or are gone.
//!
//! Feature doc: docs/features/14-mail-accounts-and-reading.md

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use timestack_core::now_ms;

use crate::sync::with_store;

const MINUTE_MS: i64 = 60_000;
const DAY_MS: i64 = 24 * 60 * MINUTE_MS;
/// Failures after which an email is still asked for in the very next sync.
const AT_ONCE: u32 = 2;

/// How asking for an email went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    /// It is kept here, or gone from the server: nothing is left to ask for.
    Done,
    /// The server did not send it.
    Failed,
    /// It was not asked for on its own, because the server refused or failed others first.
    NotYet,
}

/// When an email is asked for again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Wait {
    /// How often the server did not send it.
    tries: u32,
    /// The earliest time to ask again, Unix milliseconds.
    next: i64,
}

/// The emails of a folder or mailbox to ask for again, by their ID on the server.
#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
struct Missed(BTreeMap<String, Wait>);

impl Missed {
    fn read(stored: Option<&str>) -> Self {
        stored.and_then(|s| serde_json::from_str(s).ok()).unwrap_or_default()
    }

    fn set(&mut self, id: &str, asked: Asked, now: i64) {
        match asked {
            Asked::Done => {
                self.0.remove(id);
            }
            Asked::Failed => {
                let wait = self.0.entry(id.to_owned()).or_default();
                wait.tries = wait.tries.saturating_add(1);
                wait.next = now + delay(wait.tries);
            }
            Asked::NotYet => {
                self.0.entry(id.to_owned()).or_default();
            }
        }
    }

    fn due(&self, now: i64) -> Vec<String> {
        self.0.iter().filter(|(_, w)| w.next <= now).map(|(id, _)| id.clone()).collect()
    }
}

/// How long to wait after a number of failures: none at first, then 5
/// minutes, doubling up to a day, so an email that never comes costs little.
fn delay(tries: u32) -> i64 {
    match tries.checked_sub(AT_ONCE + 1) {
        None => 0,
        Some(n) => ((5 * MINUTE_MS) << n.min(10)).min(DAY_MS),
    }
}

/// The emails to ask for again now.
pub fn due(app: &AppHandle, key: &str) -> Result<Vec<String>, String> {
    Ok(Missed::read(with_store(app, |s| s.meta(key))?.as_deref()).due(now_ms()))
}

/// Every email to ask for again, now or later.
pub fn all(app: &AppHandle, key: &str) -> Result<Vec<String>, String> {
    Ok(Missed::read(with_store(app, |s| s.meta(key))?.as_deref()).0.into_keys().collect())
}

/// Keeps how asking for emails went. Save this before the sync's place moves
/// past them: the other way around, closing TimeStack in between loses them.
pub fn keep<'a>(app: &AppHandle, key: &str, asked: impl IntoIterator<Item = (&'a str, Asked)>) -> Result<(), String> {
    let now = now_ms();
    with_store(app, |s| {
        let stored = s.meta(key)?;
        let mut missed = Missed::read(stored.as_deref());
        for (id, how) in asked {
            missed.set(id, how, now);
        }
        let new = if missed.0.is_empty() { None } else { Some(serde_json::to_string(&missed)?) };
        if new == stored { Ok(()) } else { s.set_meta(key, new.as_deref()) }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missed_emails_are_asked_for_again_until_done() {
        let mut m = Missed::default();
        m.set("1", Asked::NotYet, 100);
        m.set("2", Asked::Failed, 100);
        assert_eq!(m.due(100), ["1", "2"], "both in the next sync");
        m.set("2", Asked::Failed, 200);
        assert_eq!(m.due(200), ["1", "2"], "and again");
        m.set("2", Asked::Failed, 300);
        assert_eq!(m.due(300), ["1"], "one that keeps failing waits");
        m.set("2", Asked::NotYet, 301);
        assert_eq!(m.due(302), ["1"], "its wait is kept");
        assert_eq!(m.due(300 + 5 * MINUTE_MS), ["1", "2"], "then it is asked for again");
        let stored = serde_json::to_string(&m).unwrap();
        assert_eq!(Missed::read(Some(&stored)), m, "kept between syncs");
        m.set("1", Asked::Done, 400);
        m.set("2", Asked::Done, 400);
        m.set("3", Asked::Done, 400);
        assert_eq!(m, Missed::default(), "nothing is left once they are done");
    }

    #[test]
    fn waits_grow_to_a_day_and_no_further() {
        assert_eq!([1, 2, 3, 4].map(delay), [0, 0, 5 * MINUTE_MS, 10 * MINUTE_MS], "soon at first, then doubling");
        assert_eq!([12, 13, 500, u32::MAX].map(delay), [DAY_MS; 4], "at most a day");
        assert_eq!(Missed::read(None), Missed::default(), "nothing kept");
        assert_eq!(Missed::read(Some("not a list")), Missed::default(), "nor anything that cannot be read");
    }
}
