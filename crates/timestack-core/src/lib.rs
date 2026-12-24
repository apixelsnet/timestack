//! TimeStack's model, shared by the agent, the window and the command line.
//!
//! Nothing here calls the operating system beyond the clock and the random
//! source, so every test runs on Linux.
//!
//! Feature doc: docs/features/01-foundation.md

pub mod account;
pub mod channel;
pub mod color;
pub mod contact;
pub mod contact_sync;
pub mod day;
pub mod followup;
pub mod id;
pub mod item;
pub mod links;
pub mod mail;
pub mod mailnotify;
pub mod mailsearch;
pub mod meeting;
pub mod mirror;
pub mod net;
pub mod progress;
pub mod quickadd;
pub mod recur;
pub mod reminders;
pub mod settings;
pub mod settings_file;
pub mod sounds;
pub mod space;
pub mod update;

pub use account::{Account, AccountKind};
pub use color::Color;
pub use contact::{Birthday, Person};
pub use id::Id;
pub use item::{
    Answer, Calendar, CalendarId, Countdown, DayPart, Guest, Habit, Icon, Item, ItemKind, MeetingKind, Remind, Remote, Scope,
    Source, TaskLink, series_with,
};
pub use progress::{DoneTask, FocusRun, FocusSession, break_after};
pub use space::{HourRange, Preset, Schedule, Space, SpaceId};

/// Milliseconds since the Unix epoch, for `updated` times and IDs.
#[must_use]
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}
