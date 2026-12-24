//! Items on the calendar: events, tasks and focus blocks; calendars, habits
//! and countdowns.
//!
//! Feature doc: docs/features/07-today.md

use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use crate::{Color, Id, SpaceId};

/// What an item is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ItemKind {
    /// A meeting, appointment or anything else at a time.
    #[default]
    Event,
    /// Something to do, with or without a time.
    Task,
    /// Time kept free for deep work.
    Focus,
}

impl ItemKind {
    /// The name stored in the database.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Event => "event",
            Self::Task => "task",
            Self::Focus => "focus",
        }
    }
}

/// The small picture shown before an item's title.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Icon {
    /// People meeting.
    #[default]
    Meet,
    /// A call.
    Call,
    /// Sport or the gym.
    Fit,
    /// A meal.
    Food,
    /// A trip or a flight.
    Travel,
    /// Deep work.
    Focus,
    /// Making something.
    Build,
    /// Games.
    Game,
    /// A doctor or health.
    Health,
    /// Home and family.
    Home,
    /// Something special.
    Star,
    /// A task.
    Task,
}

/// The ID of a calendar, such as `local` or a provider's own ID.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CalendarId(String);

impl CalendarId {
    /// The ID of the calendar for events made in TimeStack.
    pub const LOCAL: &'static str = "local";

    /// Wraps a calendar ID.
    #[must_use]
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// The calendar for events made in TimeStack.
    #[must_use]
    pub fn local() -> Self {
        Self(Self::LOCAL.to_owned())
    }

    /// The ID as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for CalendarId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Where a calendar comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// Kept on this PC by TimeStack.
    Local,
    /// Google Calendar.
    Google,
    /// Microsoft 365 or Outlook.com.
    Microsoft,
    /// A CalDAV server, such as iCloud.
    CalDav,
    /// A subscribed .ics link.
    Ics,
}

/// A calendar and the space it belongs to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Calendar {
    /// Its ID.
    pub id: CalendarId,
    /// Its name.
    pub name: String,
    /// Where it comes from.
    pub source: Source,
    /// The account it belongs to, such as an email address; empty for local.
    #[serde(default)]
    pub account: String,
    /// Its own color, if it has one.
    #[serde(default)]
    pub color: Option<Color>,
    /// The space its events belong to; `None` for items that carry their own.
    #[serde(default)]
    pub space: Option<SpaceId>,
    /// Shown in the calendar.
    #[serde(default = "yes")]
    pub visible: bool,
    /// Events cannot be changed in TimeStack.
    #[serde(default)]
    pub read_only: bool,
    /// Its address on the server (CalDAV collection URL); empty for local.
    #[serde(default)]
    pub remote: String,
    /// Its server sends invitations to an event's guests and records their
    /// answers: Google, Microsoft, and CalDAV servers that schedule
    /// (docs/features/45-guests.md).
    #[serde(default)]
    pub invites: bool,
}

const fn yes() -> bool {
    true
}

/// The calendar every install has.
#[must_use]
pub fn local_calendar() -> Calendar {
    Calendar {
        id: CalendarId::local(),
        name: "On this PC".to_owned(),
        source: Source::Local,
        account: String::new(),
        color: None,
        space: None,
        visible: true,
        read_only: false,
        remote: String::new(),
        invites: false,
    }
}

/// An event, task or focus block.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    /// Its ID.
    pub id: Id,
    /// Event, task or focus.
    #[serde(default)]
    pub kind: ItemKind,
    /// Its title.
    pub title: String,
    /// Its calendar.
    pub calendar: CalendarId,
    /// Its own space; when `None`, the calendar's space.
    #[serde(default)]
    pub space: Option<SpaceId>,
    /// The day it is on, or starts on.
    pub date: Date,
    /// The last day of an item over several days.
    #[serde(default)]
    pub end_date: Option<Date>,
    /// Start in minutes from midnight; `None` for all day.
    #[serde(default)]
    pub start: Option<u16>,
    /// End in minutes from midnight.
    #[serde(default)]
    pub end: Option<u16>,
    /// Its icon.
    #[serde(default)]
    pub icon: Icon,
    /// Where.
    #[serde(default)]
    pub location: String,
    /// Notes.
    #[serde(default)]
    pub notes: String,
    /// Tags, such as `travel`.
    #[serde(default)]
    pub tags: Vec<String>,
    /// For tasks: done.
    #[serde(default)]
    pub done: bool,
    /// For tasks: estimated minutes.
    #[serde(default)]
    pub estimate: Option<u16>,
    /// Came from an email.
    #[serde(default)]
    pub from_email: bool,
    /// Last change, Unix milliseconds.
    #[serde(default)]
    pub updated: i64,
    /// How it repeats, as an iCalendar RRULE value such as `FREQ=WEEKLY;BYDAY=MO`.
    #[serde(default)]
    pub repeat: Option<String>,
    /// Days of a repeating item that were removed.
    #[serde(default)]
    pub skip: Vec<Date>,
    /// Days of a repeating item that are done. One time of it says so with
    /// `done`, and has none of these.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub done_on: Vec<Date>,
    /// For one time of a repeating item: the item that repeats.
    #[serde(default)]
    pub series: Option<Id>,
    /// Where the item lives on a calendar server, for items that sync.
    #[serde(default)]
    pub remote: Option<Remote>,
    /// The online meeting's join link (https); empty when none
    /// (docs/features/41-meeting-links-and-travel.md).
    #[serde(default)]
    pub meeting: String,
    /// A meeting link to have the calendar make when the event is saved
    /// there: Google Meet on a Google calendar, Teams on a Microsoft one.
    #[serde(default)]
    pub meeting_new: Option<MeetingKind>,
    /// Minutes to get there, kept free before the start; `None` for none.
    #[serde(default)]
    pub travel: Option<u16>,
    /// When it reminds; `None` for the time in Settings. Kept on this PC.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remind: Option<Remind>,
    /// The habit it is a session of.
    #[serde(default)]
    pub habit: Option<Id>,
    /// For a task kept in step with Google Tasks or Microsoft To Do: where it
    /// is there.
    #[serde(default)]
    pub task_link: Option<TaskLink>,
    /// The people invited, with their answers (docs/features/45-guests.md).
    #[serde(default)]
    pub guests: Vec<Guest>,
    /// Who invited you, when the event is someone else's; empty when it is
    /// yours. Its guests are then shown, not changed.
    #[serde(default)]
    pub organizer: String,
}

/// Someone invited to an event.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Guest {
    /// Their email address, in lower case.
    pub address: String,
    /// Their name, when known.
    #[serde(default)]
    pub name: String,
    /// Their answer.
    #[serde(default)]
    pub answer: Answer,
}

impl Guest {
    /// A guest with no answer yet; the address is kept in lower case.
    #[must_use]
    pub fn new(address: &str, name: &str) -> Self {
        Self { address: address.trim().to_lowercase(), name: name.trim().to_owned(), answer: Answer::None }
    }
}

/// A guest's answer to an invitation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Answer {
    /// No answer yet.
    #[default]
    None,
    /// Accepted.
    Accepted,
    /// Declined.
    Declined,
    /// Maybe (tentative).
    Maybe,
}

impl Answer {
    /// From an iCalendar PARTSTAT, a Google `responseStatus` or a Microsoft
    /// `response`, in any case.
    ///
    /// ```
    /// use timestack_core::Answer;
    /// assert_eq!(Answer::parse("ACCEPTED"), Answer::Accepted);
    /// assert_eq!(Answer::parse("tentativelyAccepted"), Answer::Maybe);
    /// assert_eq!(Answer::parse("needsAction"), Answer::None);
    /// ```
    #[must_use]
    pub fn parse(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "accepted" | "organizer" => Self::Accepted,
            "declined" => Self::Declined,
            "tentative" | "tentativelyaccepted" => Self::Maybe,
            _ => Self::None,
        }
    }
}

/// Where a task kept in step with Google Tasks or Microsoft To Do is there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskLink {
    /// The account it comes through.
    pub account: Id,
    /// The list it is on.
    pub list: String,
    /// Its ID there.
    pub id: String,
}

/// An online meeting a calendar can make for an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MeetingKind {
    /// Google Meet, made by Google Calendar.
    Meet,
    /// Microsoft Teams, made by Outlook.
    Teams,
}

/// An item's place on a calendar server.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Remote {
    /// The event's iCalendar UID.
    pub uid: String,
    /// Its address on the server (CalDAV href or provider ID).
    #[serde(default)]
    pub href: String,
    /// Its version on the server (ETag), for safe writes.
    #[serde(default)]
    pub etag: String,
    /// One time of an event that repeats on the server.
    #[serde(default)]
    pub recurring: bool,
    /// For one time of a Google or Microsoft event that repeats: the ID of
    /// the event it is a time of, to change or delete every time. Empty
    /// otherwise, and for records from before 1.2.
    #[serde(default)]
    pub series: String,
}

/// When an item reminds, when that is not what Settings say.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Remind {
    /// Not at all.
    Never,
    /// This many minutes before it starts, or before it is time to leave.
    /// An item without a time counts from 9:00 on its day.
    Before(u16),
}

/// Which times of a repeating item a change or a deletion is for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Scope {
    /// Only the time it was made on.
    #[default]
    One,
    /// That time and the later ones. Only for items that repeat in TimeStack.
    Following,
    /// Every time.
    All,
}

/// The first time of a repeating event (`master`), with a change made to one
/// of its times (`before`, now `after`) made to every time: the title,
/// place, notes and call, the times of day (or all day), and the same move
/// in days. How it repeats stays.
#[must_use]
pub fn series_with(master: &Item, before: &Item, after: &Item) -> Item {
    let days = before.date.until(after.date).map_or(0, |s| s.get_days());
    let shift = |d: Date| d.saturating_add(jiff::Span::new().days(days));
    let mut m = master.clone();
    m.title.clone_from(&after.title);
    m.location.clone_from(&after.location);
    m.notes.clone_from(&after.notes);
    m.meeting.clone_from(&after.meeting);
    m.meeting_new = after.meeting_new;
    m.date = shift(master.date);
    m.start = after.start;
    m.end = after.end;
    m.end_date = after.end_date.map(|e| {
        let long = after.date.until(e).map_or(0, |s| s.get_days());
        m.date.saturating_add(jiff::Span::new().days(long))
    });
    m
}

impl Item {
    /// A new event with only the required parts set.
    #[must_use]
    pub fn new(id: Id, title: impl Into<String>, calendar: CalendarId, date: Date) -> Self {
        Self {
            id,
            kind: ItemKind::Event,
            title: title.into(),
            calendar,
            space: None,
            date,
            end_date: None,
            start: None,
            end: None,
            icon: Icon::Meet,
            location: String::new(),
            notes: String::new(),
            tags: Vec::new(),
            done: false,
            estimate: None,
            from_email: false,
            updated: 0,
            repeat: None,
            skip: Vec::new(),
            done_on: Vec::new(),
            series: None,
            remote: None,
            meeting: String::new(),
            meeting_new: None,
            travel: None,
            remind: None,
            habit: None,
            task_link: None,
            guests: Vec::new(),
            organizer: String::new(),
        }
    }

    /// Minutes the item takes on its day; 0 for all-day items.
    #[must_use]
    pub fn minutes(&self) -> u16 {
        match (self.start, self.end) {
            (Some(s), Some(e)) if e > s => e - s,
            _ => 0,
        }
    }

    /// The link to join the item's online meeting: its own, else one found
    /// in its place or notes.
    #[must_use]
    pub fn join_link(&self) -> Option<String> {
        crate::meeting::checked(&self.meeting)
            .or_else(|| crate::meeting::find(&self.location))
            .or_else(|| crate::meeting::find(&self.notes))
    }

    /// Minutes kept free before the start to get there.
    #[must_use]
    pub fn travel_minutes(&self) -> u16 {
        self.travel.unwrap_or(0).min(24 * 60)
    }

    /// Whether the item is on the given day.
    #[must_use]
    pub fn is_on(&self, day: Date) -> bool {
        let last = self.end_date.unwrap_or(self.date);
        self.date <= day && day <= last
    }
}

/// The time of day a habit is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DayPart {
    /// 6:00 to 12:00.
    Morning,
    /// 12:00 to 18:00.
    Afternoon,
    /// 18:00 to 23:00.
    Evening,
    /// Any time of day; also what a newer version may have added.
    #[default]
    #[serde(other)]
    Any,
}

/// A repeating goal, such as "gym 3 times a week".
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Habit {
    /// Its ID.
    pub id: Id,
    /// What to do.
    pub title: String,
    /// The space it belongs to.
    pub space: SpaceId,
    /// Times a week.
    pub per_week: u8,
    /// Minutes each time.
    pub minutes: u16,
    /// When it fits best.
    #[serde(default)]
    pub part: DayPart,
    /// Days it was done.
    #[serde(default)]
    pub done: Vec<Date>,
}

impl Habit {
    /// Times done in the week that starts on `week_start`.
    #[must_use]
    pub fn done_in_week(&self, week_start: Date) -> usize {
        let end = week_start.saturating_add(jiff::Span::new().days(7));
        self.done.iter().filter(|d| **d >= week_start && **d < end).count()
    }

    /// Weeks in a row in which the goal was met, ending with the week before
    /// `week_start`; the current week counts too once it is met.
    #[must_use]
    pub fn streak(&self, week_start: Date) -> u32 {
        let goal = usize::from(self.per_week);
        let mut streak = u32::from(self.done_in_week(week_start) >= goal);
        let mut start = week_start;
        loop {
            start = start.saturating_sub(jiff::Span::new().days(7));
            if self.done_in_week(start) < goal || streak > 520 {
                return streak;
            }
            streak += 1;
        }
    }
}

/// Days left to a trip, a launch or a deadline.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Countdown {
    /// Its ID.
    pub id: Id,
    /// What it counts down to.
    pub title: String,
    /// The day.
    pub date: Date,
    /// The space it belongs to.
    pub space: SpaceId,
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn habit_weeks_and_streaks() {
        let monday = date(2026, 11, 23);
        let h = Habit {
            id: Id::from_string("h"),
            title: "Gym".into(),
            space: SpaceId::new("life"),
            per_week: 2,
            minutes: 60,
            part: DayPart::Any,
            done: vec![date(2026, 11, 9), date(2026, 11, 11), date(2026, 11, 16), date(2026, 11, 18), date(2026, 11, 24)],
        };
        assert_eq!(h.done_in_week(monday), 1, "one this week");
        assert_eq!(h.streak(monday), 2, "two full weeks before this one");
    }

    #[test]
    fn older_habits_and_events_load_and_the_new_fields_are_kept() {
        let old = r#"{"id":"h","title":"Gym","space":"life","perWeek":2,"minutes":60,"done":["2026-11-24"]}"#;
        let h: Habit = serde_json::from_str(old).unwrap();
        assert_eq!((h.part, h.done.len()), (DayPart::Any, 1), "any time unless set");
        let evening = serde_json::to_string(&Habit { part: DayPart::Evening, ..h }).unwrap();
        assert!(evening.contains(r#""part":"evening""#), "as the window writes it: {evening}");
        assert_eq!(serde_json::from_str::<Habit>(&evening).unwrap().part, DayPart::Evening, "kept");
        let newer = evening.replace("evening", "night");
        assert_eq!(serde_json::from_str::<Habit>(&newer).unwrap().part, DayPart::Any, "one this version does not know");

        let mut it = Item::new(Id::from_string("i"), "Gym", CalendarId::local(), date(2026, 12, 3));
        it.habit = Some(Id::from_string("h"));
        let mut data = serde_json::to_value(&it).unwrap();
        assert_eq!(serde_json::from_value::<Item>(data.clone()).unwrap().habit, it.habit, "the event's habit");
        data.as_object_mut().unwrap().remove("habit");
        assert_eq!(serde_json::from_value::<Item>(data).unwrap().habit, None, "an older event");
    }

    #[test]
    fn a_change_to_one_time_goes_to_every_time() {
        let mut master = Item::new(Id::from_string("m"), "Standup", CalendarId::local(), date(2026, 11, 2));
        (master.start, master.end) = (Some(540), Some(555));
        master.location = "Room 1".into();
        let mut before = master.clone();
        before.date = date(2026, 11, 24);
        let mut after = before.clone();
        after.title = "Daily standup".into();
        after.date = date(2026, 11, 25);
        (after.start, after.end) = (Some(600), Some(630));
        let all = series_with(&master, &before, &after);
        assert_eq!((all.title.as_str(), all.location.as_str()), ("Daily standup", "Room 1"));
        assert_eq!((all.date, all.start, all.end), (date(2026, 11, 3), Some(600), Some(630)), "a day later, at the new time");
        after.date = before.date;
        (after.start, after.end, after.end_date) = (None, None, Some(date(2026, 11, 25)));
        let all = series_with(&master, &before, &after);
        assert_eq!((all.date, all.start, all.end_date), (date(2026, 11, 2), None, Some(date(2026, 11, 3))), "all day, two days");
    }

    #[test]
    fn items_span_days() {
        let mut it = Item::new(Id::from_string("i"), "Tokyo", CalendarId::local(), date(2026, 12, 3));
        it.end_date = Some(date(2026, 12, 9));
        it.icon = Icon::Travel;
        assert!(it.is_on(date(2026, 12, 5)), "inside the trip");
        assert!(!it.is_on(date(2026, 12, 10)), "after the trip");
        it.start = Some(600);
        it.end = Some(690);
        assert_eq!(it.minutes(), 90, "an hour and a half");
    }
}
