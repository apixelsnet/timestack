//! Copies of a space's events in another calendar: live sync (the events
//! themselves) and busy holds ("Busy" at the same times). This decides what
//! to create, change and delete; the app talks to the providers.
//!
//! Feature doc: docs/features/24-live-sync.md, docs/features/25-busy-holds-and-export.md

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::{Item, ItemKind};

/// The text that marks a busy hold TimeStack made, so it is not shown twice.
pub const HOLD_NOTE: &str = "Held by TimeStack";

/// What a copied event looks like at the provider, for noticing changes.
#[must_use]
pub fn fingerprint(it: &Item, busy: bool) -> String {
    if busy {
        format!("{}|{:?}|{:?}|{:?}", it.date, it.end_date, it.start, it.end)
    } else {
        format!("{}|{}|{:?}|{:?}|{:?}|{}|{}", it.title, it.date, it.end_date, it.start, it.end, it.location, it.notes)
    }
}

/// The event a mirror writes: the item itself, or a busy hold.
#[must_use]
pub fn copy_of(it: &Item, busy: bool) -> Item {
    let mut c = it.clone();
    c.repeat = None;
    c.done_on = Vec::new();
    c.series = None;
    c.remote = None;
    // A copy never asks a calendar to make a call, and travel time stays on this PC.
    c.meeting_new = None;
    c.travel = None;
    c.remind = None;
    c.habit = None;
    if busy {
        c.title = "Busy".to_owned();
        c.location = String::new();
        c.notes = HOLD_NOTE.to_owned();
        // A hold shows only that the time is taken: no call link.
        c.meeting = String::new();
    }
    c
}

/// Whether an item belongs in a mirror: timed events and focus blocks for
/// holds; any event for live sync.
#[must_use]
pub fn wanted(it: &Item, busy: bool) -> bool {
    if it.notes == HOLD_NOTE || it.kind == ItemKind::Task {
        return false;
    }
    !busy || it.start.is_some()
}

/// One copied event: its provider ID and fingerprint.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Copied {
    /// The provider's ID for the copy.
    pub remote: String,
    /// What it looked like when written.
    pub print: String,
}

/// What to do to bring the copy up to date.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    /// Source keys to create.
    pub create: Vec<String>,
    /// Source keys to change, with their provider IDs.
    pub update: Vec<(String, String)>,
    /// Source keys gone, with their provider IDs to delete.
    pub delete: Vec<(String, String)>,
}

/// Compares the source (key and fingerprint) with what was written before.
#[must_use]
pub fn plan(source: &[(String, String)], written: &HashMap<String, Copied>) -> Plan {
    let mut p = Plan::default();
    for (key, print) in source {
        match written.get(key) {
            None => p.create.push(key.clone()),
            Some(c) if &c.print != print => p.update.push((key.clone(), c.remote.clone())),
            Some(_) => {}
        }
    }
    let mut gone: Vec<(String, String)> = written
        .iter()
        .filter(|(k, _)| !source.iter().any(|(s, _)| s == *k))
        .map(|(k, c)| (k.clone(), c.remote.clone()))
        .collect();
    gone.sort();
    p.delete = gone;
    p
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;
    use crate::{CalendarId, Id};

    #[test]
    fn plans_and_holds() {
        let mut written = HashMap::new();
        written.insert("a".to_owned(), Copied { remote: "r-a".into(), print: "1".into() });
        written.insert("b".to_owned(), Copied { remote: "r-b".into(), print: "2".into() });
        written.insert("c".to_owned(), Copied { remote: "r-c".into(), print: "3".into() });
        let source =
            vec![("a".to_owned(), "1".to_owned()), ("b".to_owned(), "changed".to_owned()), ("d".to_owned(), "4".to_owned())];
        let p = plan(&source, &written);
        assert_eq!(p.create, ["d"], "new");
        assert_eq!(p.update, [("b".to_owned(), "r-b".to_owned())], "changed");
        assert_eq!(p.delete, [("c".to_owned(), "r-c".to_owned())], "gone");

        let mut it = Item::new(Id::from_string("i"), "Doctor", CalendarId::local(), date(2026, 11, 24));
        it.start = Some(600);
        it.end = Some(660);
        it.location = "Clinic".into();
        let hold = copy_of(&it, true);
        assert_eq!(
            (hold.title.as_str(), hold.location.as_str(), hold.notes.as_str()),
            ("Busy", "", HOLD_NOTE),
            "no details in a hold"
        );
        assert!(!wanted(&hold, true), "a hold is never copied again");
        assert_eq!(fingerprint(&it, true), fingerprint(&hold, true), "holds change only with the time");
        it.start = None;
        assert!(!wanted(&it, true) && wanted(&it, false), "all-day events are not held but are synced");
    }
}
