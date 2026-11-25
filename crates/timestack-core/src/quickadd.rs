//! Quick add: an event from plain words, such as "Lunch with Sam fri 12:30 1h #life".
//!
//! Feature doc: docs/features/20-event-editing-and-quick-add.md

use jiff::civil::{Date, Weekday};
use serde::Serialize;

/// What quick add understood.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuickAdd {
    /// The words that are not a date, time, length or space.
    pub title: String,
    /// The day.
    pub date: Date,
    /// Start in minutes from midnight; `None` for all day or a task without a time.
    pub start: Option<u16>,
    /// Length in minutes; 0 for all day.
    pub minutes: u16,
    /// A space named with `#`, without the `#`.
    pub space: Option<String>,
    /// Whether the words made it a task ("todo", "task").
    pub task: bool,
}

impl QuickAdd {
    /// End in minutes from midnight, kept inside the day.
    #[must_use]
    pub fn end(&self) -> Option<u16> {
        self.start.map(|s| s.saturating_add(self.minutes).min(24 * 60))
    }
}

const WEEKDAYS: [(&str, &str, Weekday); 7] = [
    ("sun", "sunday", Weekday::Sunday),
    ("mon", "monday", Weekday::Monday),
    ("tue", "tuesday", Weekday::Tuesday),
    ("wed", "wednesday", Weekday::Wednesday),
    ("thu", "thursday", Weekday::Thursday),
    ("fri", "friday", Weekday::Friday),
    ("sat", "saturday", Weekday::Saturday),
];

const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];

fn weekday(word: &str) -> Option<Weekday> {
    WEEKDAYS.iter().find(|(short, full, _)| word.starts_with(short) && full.starts_with(word)).map(|(_, _, d)| *d)
}

fn month(word: &str) -> Option<i8> {
    if word.len() < 3 {
        return None;
    }
    MONTHS.iter().position(|m| word.starts_with(m)).and_then(|i| i8::try_from(i + 1).ok())
}

/// A time such as `9am`, `9:30`, `21:15`, `9.30pm`, `noon`; a bare number
/// such as `9` only right after "at".
fn time(word: &str, after_at: bool) -> Option<u16> {
    match word {
        "noon" | "midday" => return Some(12 * 60),
        "midnight" => return Some(0),
        _ => {}
    }
    let (body, pm) = if let Some(b) = word.strip_suffix("am") {
        (b, Some(false))
    } else if let Some(b) = word.strip_suffix("pm") {
        (b, Some(true))
    } else {
        (word, None)
    };
    let (h, m) = match body.split_once([':', '.']) {
        Some((h, m)) => (h.parse::<u16>().ok()?, m.parse::<u16>().ok()?),
        None if pm.is_some() || after_at => (body.parse::<u16>().ok()?, 0),
        None => return None,
    };
    if m >= 60 {
        return None;
    }
    let h = match pm {
        Some(pm) if (1..=12).contains(&h) => (h % 12) + if pm { 12 } else { 0 },
        Some(_) => return None,
        None if h < 24 => h,
        None => return None,
    };
    Some(h * 60 + m)
}

/// A length such as `1h`, `90m`, `1h30`, `45min`, `2hrs`, `2hours`.
fn length(word: &str) -> Option<u16> {
    let w = word.trim_end_matches('s');
    if let Some((h, rest)) = w.split_once('h') {
        let hours: u16 = h.parse().ok()?;
        let rest = rest.trim_start_matches("our").trim_start_matches('r');
        let minutes: u16 = if rest.is_empty() { 0 } else { rest.trim_end_matches('m').parse().ok()? };
        return hours.checked_mul(60)?.checked_add(minutes);
    }
    let m = w.strip_suffix("min").or_else(|| w.strip_suffix('m'))?;
    m.parse().ok()
}

fn next_weekday(today: Date, target: Weekday) -> Date {
    let ahead = (target.to_sunday_zero_offset() - today.weekday().to_sunday_zero_offset()).rem_euclid(7);
    today.saturating_add(jiff::Span::new().days(i64::from(ahead)))
}

fn day_number(word: &str) -> Option<i8> {
    word.trim_end_matches([',', '.']).trim_end_matches(char::is_alphabetic).parse().ok()
}

/// Reads quick add words against `today`. `default_minutes` is the length
/// when none is given.
#[must_use]
pub fn parse(text: &str, today: Date, default_minutes: u16) -> QuickAdd {
    let words: Vec<&str> = text.split_whitespace().collect();
    let lower: Vec<String> = words.iter().map(|w| w.to_lowercase().trim_end_matches([',', ';']).to_owned()).collect();
    let mut keep = vec![true; words.len()];
    let mut date = None;
    let mut start = None;
    let mut minutes = None;
    let mut space = None;
    let mut task = false;
    let mut next = false;
    let mut i = 0;
    while i < words.len() {
        let w = lower[i].as_str();
        let prev = i.checked_sub(1).map(|p| lower[p].as_str());
        let following = lower.get(i + 1).map(String::as_str);
        let after_at = prev == Some("at");
        let mut used = true;
        if let Some(tag) = w.strip_prefix('#') {
            used = !tag.is_empty();
            if used {
                space = Some(tag.to_owned());
            }
        } else if w == "today" || w == "tonight" {
            date = Some(today);
            if w == "tonight" && start.is_none() {
                start = Some(19 * 60);
            }
        } else if matches!(w, "tomorrow" | "tmr" | "tmrw") {
            date = Some(today.saturating_add(jiff::Span::new().days(1)));
        } else if w == "next" && following.and_then(weekday).is_some() {
            next = true;
        } else if let Some(d) = weekday(w.trim_end_matches('.')) {
            let mut day = next_weekday(today, d);
            if next {
                day = day.saturating_add(jiff::Span::new().days(7));
                next = false;
            }
            date = Some(day);
        } else if let Some(m) = month(w) {
            let after = following.and_then(day_number);
            let before = prev.filter(|_| keep[i - 1]).and_then(day_number);
            if let Some(d) = after {
                keep[i + 1] = false;
                date = resolve(today, m, d);
                i += 1;
            } else if let Some(d) = before {
                keep[i - 1] = false;
                date = resolve(today, m, d);
            } else {
                used = false;
            }
        } else if w == "all-day" || (w == "all" && following == Some("day")) {
            if w == "all" {
                keep[i + 1] = false;
                i += 1;
            }
            minutes = Some(0);
        } else if w == "todo" || w == "task" {
            task = true;
        } else if let Some(t) = time(w, after_at) {
            start = Some(t);
            if after_at {
                keep[i - 1] = false;
            }
        } else if let Some(len) = length(w) {
            minutes = Some(len);
            if prev == Some("for") {
                keep[i - 1] = false;
            }
        } else {
            used = false;
        }
        if used {
            // `i` may have moved past a word this one consumed; mark the word itself.
            let own = if keep.get(i).is_some_and(|k| !*k) && i > 0 && keep[i - 1] { i - 1 } else { i };
            if let Some(k) = keep.get_mut(own) {
                *k = false;
            }
        }
        i += 1;
    }
    let all_day = minutes == Some(0);
    let title: Vec<&str> = words.iter().zip(&keep).filter(|(_, k)| **k).map(|(w, _)| *w).collect();
    QuickAdd {
        title: title.join(" "),
        date: date.unwrap_or(today),
        start: if all_day { None } else { start },
        minutes: if all_day { 0 } else { minutes.unwrap_or(default_minutes) },
        space,
        task,
    }
}

fn resolve(today: Date, month: i8, day: i8) -> Option<Date> {
    let this_year = Date::new(today.year(), month, day).ok()?;
    if this_year >= today { Some(this_year) } else { Date::new(today.year() + 1, month, day).ok() }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    fn tue() -> Date {
        date(2026, 11, 24)
    }

    #[test]
    fn weekday_time_length_space() {
        let q = parse("Lunch with Sam fri 12:30 1h #life", tue(), 30);
        assert_eq!(q.title, "Lunch with Sam", "title keeps the other words");
        assert_eq!(q.date, date(2026, 11, 27), "this Friday");
        assert_eq!(q.start, Some(12 * 60 + 30), "half past twelve");
        assert_eq!(q.minutes, 60, "one hour");
        assert_eq!(q.space.as_deref(), Some("life"), "space from #");
        assert_eq!(q.end(), Some(13 * 60 + 30), "ends at 13:30");
    }

    #[test]
    fn am_pm_at_and_tomorrow() {
        let q = parse("Dentist tomorrow at 9", tue(), 30);
        assert_eq!((q.title.as_str(), q.date, q.start), ("Dentist", date(2026, 11, 25), Some(540)), "at 9 is 9:00");
        let q = parse("Call mom 7pm for 45min", tue(), 30);
        assert_eq!((q.title.as_str(), q.start, q.minutes), ("Call mom", Some(19 * 60), 45), "pm and for");
        let q = parse("Pick up 2 boxes", tue(), 30);
        assert_eq!((q.title.as_str(), q.start), ("Pick up 2 boxes", None), "bare numbers stay in the title");
    }

    #[test]
    fn dates_all_day_tasks_next() {
        let q = parse("Tokyo trip dec 3 all day", tue(), 30);
        assert_eq!((q.title.as_str(), q.date, q.start, q.minutes), ("Tokyo trip", date(2026, 12, 3), None, 0), "all day");
        let q = parse("Renew passport 3 jan task", tue(), 30);
        assert_eq!((q.title.as_str(), q.date, q.task), ("Renew passport", date(2027, 1, 3), true), "past months roll over");
        let q = parse("Review next tue 10am", tue(), 30);
        assert_eq!((q.title.as_str(), q.date, q.start), ("Review", date(2026, 12, 1), Some(600)), "next Tuesday");
        let q = parse("Standup tue 9:15", tue(), 15);
        assert_eq!(q.date, tue(), "the same weekday is today");
    }
}
