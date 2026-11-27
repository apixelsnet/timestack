//! Progress: focus sessions kept in the database, and the done tasks that
//! records, milestones and the mosaic count.
//!
//! Feature doc: docs/features/37-progress.md

use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use crate::{CalendarId, Id, SpaceId};

/// One run of the focus timer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusSession {
    /// Its ID, time-ordered.
    pub id: Id,
    /// The day it ran.
    pub date: Date,
    /// When it started, in minutes from midnight; none for minutes carried
    /// over from the window's old day totals.
    #[serde(default)]
    pub start: Option<u16>,
    /// Minutes focused.
    pub minutes: u16,
    /// What it was for: a task's title, or empty for anything.
    #[serde(default)]
    pub label: String,
    /// The space it counts toward, when one was known.
    #[serde(default)]
    pub space: Option<SpaceId>,
    /// It ran to the end rather than being stopped.
    #[serde(default)]
    pub finished: bool,
}

/// A task that was checked off, as progress counts it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DoneTask {
    /// The task's day.
    pub date: Date,
    /// Its own space, when it has one.
    pub space: Option<SpaceId>,
    /// Its calendar, whose space counts when the task has none.
    pub calendar: CalendarId,
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn sessions_round_trip_and_read_short_records() {
        let s = FocusSession {
            id: Id::from_string("f1"),
            date: date(2026, 11, 24),
            start: Some(540),
            minutes: 25,
            label: "Write report".into(),
            space: Some(SpaceId::new("work")),
            finished: true,
        };
        let json = serde_json::to_string(&s).unwrap();
        assert!(json.contains(r#""date":"2026-11-24""#), "ISO day: {json}");
        assert_eq!(serde_json::from_str::<FocusSession>(&json).unwrap(), s, "round trip");

        let old: FocusSession = serde_json::from_str(r#"{"id":"x","date":"2026-11-20","minutes":40}"#).unwrap();
        assert_eq!((old.start, old.finished, old.space), (None, false, None), "missing fields take defaults");
    }
}
