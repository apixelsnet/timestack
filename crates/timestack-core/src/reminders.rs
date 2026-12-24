//! When to remind: events coming up within the lead time, times missed while
//! the PC slept, quiet hours, the morning digest, and the question after a
//! habit's session.
//!
//! Feature docs: docs/features/26-reminders.md, docs/features/23-habits.md

use jiff::civil::Date;

use crate::{Habit, Item, ItemKind, Remind};

/// How far back a missed reminder is still shown, in minutes (after sleep).
pub const CATCH_UP: i32 = 10;

/// The longest time before its start that an item can remind, in days.
pub const AHEAD_DAYS: u16 = 7;

/// When an item without a time reminds on its day, in minutes from midnight.
pub const UNTIMED_AT: u16 = 9 * 60;

/// Minutes in a day.
const DAY: i32 = 24 * 60;

/// The key that marks one time of an item as reminded.
#[must_use]
pub fn key(item: &Item) -> String {
    format!("{}@{}", item.series.as_ref().unwrap_or(&item.id), item.date)
}

/// Whether `minute` falls in quiet hours from `from` to `to` (hours; the
/// span may cross midnight).
#[must_use]
pub fn in_quiet(minute: u16, from: u8, to: u8) -> bool {
    let (f, t) = (u16::from(from) * 60, u16::from(to) * 60);
    if f == t {
        return false;
    }
    if f < t { minute >= f && minute < t } else { minute >= f || minute < t }
}

/// A call link in the text: Teams, Zoom, Google Meet, Webex and the other
/// services of [`crate::meeting::HOSTS`], matched by the link's host.
#[must_use]
pub fn join_link(text: &str) -> Option<String> {
    crate::meeting::find(text)
}

/// How far away an item is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Away {
    /// Minutes until the start, or until it is time to leave when the item
    /// has travel time (negative: that long ago). Without a time, until
    /// [`UNTIMED_AT`] on its day.
    pub minutes: i32,
    /// Days until its day; 0 today.
    pub days: i32,
}

/// How far away `item` is at `now` (minutes from midnight) of `today`.
#[must_use]
pub fn away(item: &Item, today: Date, now: u16) -> Away {
    let days = (item.date - today).get_days();
    // With travel time, the reminder is about leaving: it counts down to the start less the travel.
    let at = item.start.map_or(i32::from(UNTIMED_AT), |s| i32::from(s) - i32::from(item.travel_minutes()));
    Away { minutes: days * DAY + at - i32::from(now), days }
}

/// An item to remind about now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Due {
    /// Index into the items given.
    pub index: usize,
    /// How far away it is.
    pub away: Away,
}

/// Items to remind about at `now` (minutes from midnight) of `today`: each
/// at its own time ([`Item::remind`]), or, when it has none, timed ones
/// `lead` minutes before (`None`: not at all). Also those that started up to
/// [`CATCH_UP`] minutes ago, and those without a time until the end of their
/// day. Not those reminded about (`done(item)`) or finished.
pub fn due(items: &[Item], today: Date, now: u16, lead: Option<u16>, done: impl Fn(&Item) -> bool) -> Vec<Due> {
    let lead_of = |it: &Item| match it.remind {
        Some(Remind::Never) => None,
        Some(Remind::Before(minutes)) => Some(minutes),
        None => lead.filter(|_| it.start.is_some()),
    };
    items
        .iter()
        .enumerate()
        .filter(|(_, it)| !it.done)
        .filter_map(|(index, it)| {
            let away = away(it, today, now);
            let late = if it.start.is_some() { CATCH_UP } else { DAY - i32::from(UNTIMED_AT) };
            let window = -late..=i32::from(lead_of(it)?);
            (window.contains(&away.minutes) && !done(it)).then_some(Due { index, away })
        })
        .collect()
}

/// Whether to tell how far away an item is by its day ("Tomorrow"), not by
/// the minutes left.
#[must_use]
pub fn by_day(item: &Item, away: Away) -> bool {
    item.start.is_none() || (away.days > 0 && away.minutes > DAY / 4)
}

/// The morning digest: a title and a line, or `None` on an empty day.
#[must_use]
pub fn digest(items: &[Item], today: Date, fmt_time: impl Fn(u16) -> String) -> Option<(String, String)> {
    let d = day_digest(items, today)?;
    let events = match d.events {
        0 => "No events".to_owned(),
        1 => "1 event".to_owned(),
        n => format!("{n} events"),
    };
    let tasks_words = match d.tasks {
        0 => String::new(),
        1 => ", 1 task".to_owned(),
        n => format!(", {n} tasks"),
    };
    let first = d.first.map(|(at, title)| format!("First: {} {title}", fmt_time(at))).unwrap_or_default();
    Some((format!("Today: {events}{tasks_words}"), first))
}

/// What the morning digest counts: today's timed events, open tasks, and the
/// first event's start and title.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DayDigest {
    /// Timed events today.
    pub events: usize,
    /// Tasks due today and not done.
    pub tasks: usize,
    /// The first event: minutes after midnight and its title.
    pub first: Option<(u16, String)>,
}

/// The digest of a day; `None` when it has no events and no tasks.
#[must_use]
pub fn day_digest(items: &[Item], today: Date) -> Option<DayDigest> {
    let mut timed: Vec<&Item> =
        items.iter().filter(|i| i.date == today && i.start.is_some() && i.kind != ItemKind::Task).collect();
    timed.sort_by_key(|i| i.start);
    let tasks = items.iter().filter(|i| i.date == today && i.kind == ItemKind::Task && !i.done).count();
    if timed.is_empty() && tasks == 0 {
        return None;
    }
    let first = timed.first().map(|f| (f.start.unwrap_or(0), f.title.clone()));
    Some(DayDigest { events: timed.len(), tasks, first })
}

/// How long after a habit's session ends its question is still asked, in
/// minutes, for a PC that slept through the end.
pub const CHECK_IN_LATE: i32 = 120;

/// A habit's session that has ended today and is not logged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckIn {
    /// Index into the items given.
    pub item: usize,
    /// Index into the habits given.
    pub habit: usize,
}

/// The key that marks the question after one session as asked.
#[must_use]
pub fn check_in_key(item: &Item) -> String {
    format!("habit:{}", key(item))
}

/// The sessions of `today` to ask about at `now` (minutes from midnight):
/// those of a habit that is not logged today, not ticked, that ended up to
/// [`CHECK_IN_LATE`] minutes ago, and not asked about yet (`asked(key)`).
/// One a habit.
#[must_use]
pub fn check_ins(items: &[Item], habits: &[Habit], today: Date, now: u16, asked: impl Fn(&str) -> bool) -> Vec<CheckIn> {
    let mut out: Vec<CheckIn> = Vec::new();
    for (index, it) in items.iter().enumerate() {
        if it.date != today || it.done || it.kind != ItemKind::Event {
            continue;
        }
        let (Some(id), Some(end)) = (it.habit.as_ref(), it.end) else { continue };
        let Some(habit) = habits.iter().position(|h| h.id == *id && !h.done.contains(&today)) else { continue };
        let since = i32::from(now) - i32::from(end);
        if (0..=CHECK_IN_LATE).contains(&since) && !asked(&check_in_key(it)) && !out.iter().any(|c| c.habit == habit) {
            out.push(CheckIn { item: index, habit });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;
    use crate::{CalendarId, Id};

    fn at(title: &str, start: u16) -> Item {
        let mut it = Item::new(Id::from_string(title), title, CalendarId::local(), date(2026, 11, 24));
        it.start = Some(start);
        it.end = Some(start + 30);
        it
    }

    #[test]
    fn due_window_catch_up_and_marks() {
        let items = vec![at("a", 600), at("b", 615), at("c", 595), at("d", 580), at("e", 700)];
        let d = due(&items, date(2026, 11, 24), 600, Some(15), |it| it.title == "c");
        let names: Vec<(&str, i32)> = d.iter().map(|x| (items[x.index].title.as_str(), x.away.minutes)).collect();
        assert_eq!(names, [("a", 0), ("b", 15)], "c already reminded, d too old, e too far");
        assert!(due(&items, date(2026, 11, 24), 600, None, |_| false).is_empty(), "reminders are off");
        let mut far = at("f", 640);
        far.travel = Some(30);
        let d = due(&[far], date(2026, 11, 24), 600, Some(15), |_| false);
        assert_eq!(d, [Due { index: 0, away: Away { minutes: 10, days: 0 } }], "to leave 30 minutes before the start");
        let d = due(&[at("g", 5)], date(2026, 11, 23), 1435, Some(10), |_| false);
        assert_eq!(d.len(), 1, "just after midnight");
        assert!(!by_day(&at("g", 5), d[0].away), "in minutes, though it is tomorrow");
    }

    #[test]
    fn items_remind_at_their_own_times() {
        let on = |remind, start: Option<u16>| {
            let mut it = at("x", 600);
            (it.remind, it.start) = (remind, start);
            it
        };
        let is_due = |it: &Item, day: i8, now: u16, lead| {
            !due(std::slice::from_ref(it), date(2026, 11, day), now, lead, |_| false).is_empty()
        };
        let never = on(Some(Remind::Never), Some(600));
        assert!(!is_due(&never, 24, 595, Some(15)));
        let hour = on(Some(Remind::Before(60)), Some(600));
        assert!(is_due(&hour, 24, 540, Some(15)) && !is_due(&hour, 24, 539, Some(15)));
        assert!(is_due(&hour, 24, 540, None), "also when Settings say never");
        let day_before = on(Some(Remind::Before(24 * 60)), Some(600));
        assert!(is_due(&day_before, 23, 600, None) && !is_due(&day_before, 23, 599, None));
        assert!(by_day(&day_before, away(&day_before, date(2026, 11, 23), 600)), "Tomorrow");

        let all_day = on(None, None);
        assert!(!is_due(&all_day, 24, 540, Some(15)), "nothing to count down to");
        let nine = on(Some(Remind::Before(0)), None);
        assert!(!is_due(&nine, 24, 539, None) && is_due(&nine, 24, 540, None));
        assert!(is_due(&nine, 24, 1200, None) && !is_due(&nine, 25, 540, None), "until its day ends");
        let mut done = nine;
        done.done = true;
        assert!(!is_due(&done, 24, 540, None));
    }

    #[test]
    fn a_session_that_ended_is_asked_about_once() {
        use crate::{DayPart, SpaceId};
        let day = date(2026, 11, 24);
        let habit = |id: &str, done: Vec<Date>| Habit {
            id: Id::from_string(id),
            title: id.to_owned(),
            space: SpaceId::new("life"),
            per_week: 3,
            minutes: 30,
            part: DayPart::Any,
            done,
        };
        let session = |title: &str, h: &str, start: u16| {
            let mut it = at(title, start);
            it.habit = Some(Id::from_string(h));
            it
        };
        let habits = vec![habit("run", vec![]), habit("read", vec![day])];
        let mut ticked = session("ticked", "run", 540);
        ticked.done = true;
        let items = vec![
            at("plain", 540),
            session("going", "run", 590),
            session("read", "read", 540),
            ticked,
            session("ended", "run", 540),
            session("again", "run", 545),
            session("long ago", "run", 300),
        ];
        let asked = check_ins(&items, &habits, day, 600, |_| false);
        assert_eq!(asked, [CheckIn { item: 4, habit: 0 }], "ended, one a habit; not one going on, logged, ticked or too old");
        let key = check_in_key(&items[4]);
        let again = check_ins(&items, &habits, day, 600, |k| k == key);
        assert_eq!(again, [CheckIn { item: 5, habit: 0 }], "the next session once the first was asked about");
        assert!(check_ins(&items, &habits, date(2026, 11, 25), 600, |_| false).is_empty(), "another day");
    }

    #[test]
    fn quiet_hours_cross_midnight() {
        assert!(in_quiet(23 * 60, 22, 7), "late evening");
        assert!(in_quiet(6 * 60 + 59, 22, 7), "early morning");
        assert!(!in_quiet(7 * 60, 22, 7), "morning");
        assert!(in_quiet(13 * 60, 12, 14), "same-day span");
        assert!(!in_quiet(13 * 60, 9, 9), "empty span");
    }

    #[test]
    fn join_links_words_and_digest() {
        assert_eq!(
            join_link("Join: https://teams.microsoft.com/l/meetup-join/123. Bye").as_deref(),
            Some("https://teams.microsoft.com/l/meetup-join/123"),
            "teams"
        );
        assert_eq!(join_link("see https://example.com"), None, "not a call");

        let items = vec![at("Standup", 570), at("Lunch", 750)];
        let (t, l) = digest(&items, date(2026, 11, 24), |m| format!("{}:{:02}", m / 60, m % 60)).unwrap();
        assert_eq!(t, "Today: 2 events", "title");
        assert_eq!(l, "First: 9:30 Standup", "first event");
        assert!(digest(&[], date(2026, 11, 24), |_| String::new()).is_none(), "empty day");
    }
}
