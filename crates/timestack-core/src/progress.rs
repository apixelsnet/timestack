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

/// A focus timer that is running or paused (docs/features/22-focus-timer.md).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusRun {
    /// The ID of the session it becomes, so it is recorded once.
    pub id: Id,
    /// The day it started.
    pub date: Date,
    /// When it started, in minutes from midnight.
    #[serde(default)]
    pub start: Option<u16>,
    /// Its length in seconds, with the time added while it ran.
    pub total: u32,
    /// When it ends (Unix ms), while it runs.
    pub ends_at: i64,
    /// The seconds left, while it is paused.
    #[serde(default)]
    pub paused_left: Option<u32>,
    /// What it is for: a task's title, or empty for anything.
    #[serde(default)]
    pub label: String,
    /// The space it counts toward, when one is known.
    #[serde(default)]
    pub space: Option<SpaceId>,
    /// A break after one. It is not recorded.
    #[serde(default)]
    pub rest: bool,
}

/// How long a break to take after focusing for `minutes`: 5 minutes after
/// 25, 10 after 50, 15 after 90.
#[must_use]
pub const fn break_after(minutes: u16) -> u16 {
    match minutes {
        ..40 => 5,
        40..75 => 10,
        75.. => 15,
    }
}

impl FocusRun {
    /// How much of it is over at `now` (Unix ms), in percent.
    #[must_use]
    pub fn percent(&self, now: i64) -> u8 {
        let over = u64::from(self.total.saturating_sub(self.left(now))) * 100;
        u8::try_from(over / u64::from(self.total.max(1))).unwrap_or(100)
    }

    /// The seconds left at `now` (Unix ms).
    #[must_use]
    pub fn left(&self, now: i64) -> u32 {
        self.paused_left.unwrap_or_else(|| {
            let ms = self.ends_at.saturating_sub(now).max(0);
            u32::try_from(ms.saturating_add(999) / 1000).unwrap_or(u32::MAX).min(self.total)
        })
    }

    /// Whether it has reached its end.
    #[must_use]
    pub fn ended(&self, now: i64) -> bool {
        self.paused_left.is_none() && self.ends_at <= now
    }

    /// The same run, paused at `now`.
    #[must_use]
    pub fn paused(&self, now: i64) -> Self {
        Self { paused_left: Some(self.left(now)), ..self.clone() }
    }

    /// The session of a run that reached its end.
    #[must_use]
    pub fn session(&self) -> FocusSession {
        FocusSession {
            id: self.id.clone(),
            date: self.date,
            start: self.start,
            minutes: u16::try_from((self.total + 30) / 60).unwrap_or(u16::MAX),
            label: self.label.clone(),
            space: self.space.clone(),
            finished: true,
        }
    }
}

#[cfg(test)]
mod run_tests {
    use super::*;

    #[test]
    fn a_run_tells_how_much_is_over_and_the_break_after_it() {
        let run = FocusRun {
            id: Id::from_string("r"),
            date: jiff::civil::date(2026, 11, 24),
            start: None,
            total: 1500,
            ends_at: 1_500_000,
            paused_left: None,
            label: String::new(),
            space: None,
            rest: false,
        };
        assert_eq!([0, 750_000, 1_500_000, 9_000_000].map(|now| run.percent(now)), [0, 50, 100, 100]);
        assert_eq!(run.paused(375_000).percent(1_400_000), 25, "it stands still");
        assert_eq!([25, 50, 90].map(break_after), [5, 10, 15]);
    }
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
    fn a_run_ends_by_the_clock() {
        let run: FocusRun = serde_json::from_str(
            r#"{"id":"f1","date":"2026-11-24","start":640,"total":1500,"endsAt":1500000,"label":"Write report"}"#,
        )
        .unwrap();
        assert_eq!((run.left(0), run.left(60_000), run.left(60_001)), (1500, 1440, 1440), "whole seconds left");
        assert!(
            !run.ended(1_499_999) && run.ended(1_500_000) && run.ended(9_999_999),
            "over at its end, however late it is looked at"
        );
        let paused = run.paused(600_000);
        assert_eq!((paused.left(0), paused.left(9_999_999)), (900, 900), "a pause keeps what is left");
        assert!(!paused.ended(9_999_999), "a paused run does not end");
        let s = run.session();
        assert_eq!((s.id.as_str(), s.minutes, s.start, s.finished), ("f1", 25, Some(640), true), "the session it becomes");
    }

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
