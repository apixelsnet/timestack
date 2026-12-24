//! Repeating items: the days an iCalendar RRULE falls on.
//!
//! Supports FREQ (DAILY, WEEKLY, MONTHLY, YEARLY), INTERVAL, COUNT, UNTIL,
//! BYDAY (with an ordinal for monthly and yearly rules, such as `2TU` or
//! `-1FR`), BYMONTHDAY and BYMONTH: what calendar apps write in practice.
//!
//! Feature doc: docs/features/20-event-editing-and-quick-add.md

use jiff::civil::{Date, Weekday};

use crate::{Id, Item, Scope};

/// How often a rule repeats.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Freq {
    /// Every day.
    Daily,
    /// Every week.
    Weekly,
    /// Every month.
    Monthly,
    /// Every year.
    Yearly,
}

/// A parsed RRULE.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    freq: Freq,
    interval: i32,
    count: Option<u32>,
    until: Option<Date>,
    by_day: Vec<(i8, Weekday)>,
    by_month_day: Vec<i8>,
    by_month: Vec<i8>,
}

/// An RRULE that cannot be read.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("cannot read the repeat rule {0:?}")]
pub struct RuleError(String);

fn weekday(code: &str) -> Option<Weekday> {
    Some(match code {
        "MO" => Weekday::Monday,
        "TU" => Weekday::Tuesday,
        "WE" => Weekday::Wednesday,
        "TH" => Weekday::Thursday,
        "FR" => Weekday::Friday,
        "SA" => Weekday::Saturday,
        "SU" => Weekday::Sunday,
        _ => return None,
    })
}

/// The two letters of a day in a rule, such as `MO`.
pub(crate) const fn code(day: Weekday) -> &'static str {
    match day {
        Weekday::Monday => "MO",
        Weekday::Tuesday => "TU",
        Weekday::Wednesday => "WE",
        Weekday::Thursday => "TH",
        Weekday::Friday => "FR",
        Weekday::Saturday => "SA",
        Weekday::Sunday => "SU",
    }
}

fn parse_until(v: &str) -> Option<Date> {
    let d = v.get(..8)?;
    let y: i16 = d.get(..4)?.parse().ok()?;
    let m: i8 = d.get(4..6)?.parse().ok()?;
    let day: i8 = d.get(6..8)?.parse().ok()?;
    Date::new(y, m, day).ok()
}

impl Rule {
    /// Reads an RRULE value (with or without the `RRULE:` prefix).
    ///
    /// # Errors
    /// When FREQ is missing or unknown, or a part cannot be read.
    pub fn parse(text: &str) -> Result<Self, RuleError> {
        let bad = || RuleError(text.to_owned());
        let body = text.trim().trim_start_matches("RRULE:");
        let mut rule = Self {
            freq: Freq::Daily,
            interval: 1,
            count: None,
            until: None,
            by_day: vec![],
            by_month_day: vec![],
            by_month: vec![],
        };
        let mut freq = None;
        for part in body.split(';').filter(|p| !p.is_empty()) {
            let (k, v) = part.split_once('=').ok_or_else(bad)?;
            match k.to_ascii_uppercase().as_str() {
                "FREQ" => {
                    freq = Some(match v.to_ascii_uppercase().as_str() {
                        "DAILY" => Freq::Daily,
                        "WEEKLY" => Freq::Weekly,
                        "MONTHLY" => Freq::Monthly,
                        "YEARLY" => Freq::Yearly,
                        _ => return Err(bad()),
                    });
                }
                "INTERVAL" => rule.interval = v.parse().ok().filter(|n| *n >= 1).ok_or_else(bad)?,
                "COUNT" => rule.count = Some(v.parse().map_err(|_| bad())?),
                "UNTIL" => rule.until = Some(parse_until(v).ok_or_else(bad)?),
                "BYDAY" => {
                    for d in v.split(',') {
                        let d = d.trim().to_ascii_uppercase();
                        let split = d.len().checked_sub(2).ok_or_else(bad)?;
                        let (n, w) = d.split_at(split);
                        let n: i8 = if n.is_empty() { 0 } else { n.trim_start_matches('+').parse().map_err(|_| bad())? };
                        rule.by_day.push((n, weekday(w).ok_or_else(bad)?));
                    }
                }
                "BYMONTHDAY" => {
                    for d in v.split(',') {
                        rule.by_month_day.push(d.trim().parse().map_err(|_| bad())?);
                    }
                }
                "BYMONTH" => {
                    for d in v.split(',') {
                        rule.by_month.push(d.trim().parse().map_err(|_| bad())?);
                    }
                }
                // WKST, BYSETPOS and others are rare; ignored.
                _ => {}
            }
        }
        rule.freq = freq.ok_or_else(bad)?;
        Ok(rule)
    }

    /// The rule written back as an RRULE value.
    #[must_use]
    pub fn to_rrule(&self) -> String {
        let mut out = format!(
            "FREQ={}",
            match self.freq {
                Freq::Daily => "DAILY",
                Freq::Weekly => "WEEKLY",
                Freq::Monthly => "MONTHLY",
                Freq::Yearly => "YEARLY",
            }
        );
        if self.interval > 1 {
            out.push_str(&format!(";INTERVAL={}", self.interval));
        }
        if !self.by_day.is_empty() {
            let days: Vec<String> =
                self.by_day.iter().map(|(n, d)| if *n == 0 { code(*d).to_owned() } else { format!("{n}{}", code(*d)) }).collect();
            out.push_str(&format!(";BYDAY={}", days.join(",")));
        }
        if let Some(c) = self.count {
            out.push_str(&format!(";COUNT={c}"));
        }
        if let Some(u) = self.until {
            out.push_str(&format!(";UNTIL={}", u.strftime("%Y%m%d")));
        }
        out
    }

    /// How often it repeats.
    #[must_use]
    pub const fn freq(&self) -> Freq {
        self.freq
    }

    fn matches(&self, start: Date, day: Date) -> bool {
        let days = (day - start).get_days();
        if !self.by_month.is_empty() && !self.by_month.contains(&day.month()) {
            return false;
        }
        match self.freq {
            Freq::Daily => days % self.interval == 0,
            Freq::Weekly => {
                let monday = |d: Date| d.saturating_sub(jiff::Span::new().days(i64::from(d.weekday().to_monday_zero_offset())));
                let weeks = (monday(day) - monday(start)).get_days() / 7;
                let on = if self.by_day.is_empty() {
                    day.weekday() == start.weekday()
                } else {
                    self.by_day.iter().any(|(_, w)| *w == day.weekday())
                };
                weeks % self.interval == 0 && on
            }
            Freq::Monthly => {
                let months =
                    (i32::from(day.year()) - i32::from(start.year())) * 12 + i32::from(day.month()) - i32::from(start.month());
                months % self.interval == 0 && self.day_in_month(start, day)
            }
            Freq::Yearly => {
                let years = i32::from(day.year()) - i32::from(start.year());
                let month_ok = if self.by_month.is_empty() { day.month() == start.month() } else { true };
                years % self.interval == 0 && month_ok && self.day_in_month(start, day)
            }
        }
    }

    fn day_in_month(&self, start: Date, day: Date) -> bool {
        if !self.by_day.is_empty() {
            return self.by_day.iter().any(|(n, w)| {
                if day.weekday() != *w {
                    return false;
                }
                let nth = (day.day() - 1) / 7 + 1;
                let last = (day.days_in_month() - day.day()) / 7 + 1;
                *n == 0 || *n == nth || (*n < 0 && -*n == last)
            });
        }
        if !self.by_month_day.is_empty() {
            let len = day.days_in_month();
            return self.by_month_day.iter().any(|m| if *m > 0 { day.day() == *m } else { day.day() == len + 1 + *m });
        }
        day.day() == start.day()
    }

    /// The days from `start` (the first time) that fall between `from` and
    /// `to`, both included, at most `limit` of them, leaving out `skip`.
    #[must_use]
    pub fn days(&self, start: Date, from: Date, to: Date, skip: &[Date], limit: usize) -> Vec<Date> {
        let mut out = Vec::new();
        let mut seen: u32 = 0;
        let mut day = start;
        // Twenty years of days at most, whatever the rule says.
        for _ in 0..7400 {
            if day > to || self.until.is_some_and(|u| day > u) || self.count.is_some_and(|c| seen >= c) {
                break;
            }
            if day == start || self.matches(start, day) {
                seen += 1;
                if day >= from && !skip.contains(&day) {
                    out.push(day);
                    if out.len() >= limit {
                        break;
                    }
                }
            }
            day = day.saturating_add(jiff::Span::new().days(1));
        }
        out
    }
}

fn plus(day: Date, days: i32) -> Date {
    day.saturating_add(jiff::Span::new().days(days))
}

/// The day of one time of a repeating item, from its ID (`<series>@<day>`).
#[must_use]
pub fn day_of(id: &Id) -> Option<Date> {
    id.as_str().rsplit_once('@').and_then(|(_, day)| day.parse().ok())
}

/// Checks off the time on `day` of a repeating item, or opens it again,
/// leaving its other times as they are.
pub fn mark(series: &mut Item, day: Date, done: bool) {
    if done == (series.done || series.done_on.contains(&day)) {
        return;
    }
    series.done = false;
    series.done_on.retain(|d| *d != day);
    if done {
        series.done_on.push(day);
        series.done_on.sort_unstable();
    }
}

/// `master` with a change to its time on `day` made to every time. A move to
/// another day moves them all by as many days. A time that was left out is
/// there again, which is how leaving it out is undone.
#[must_use]
pub fn change_all(master: &Item, day: Date, change: &Item) -> Item {
    let moved = (change.date - day).get_days();
    let mut it = change.clone();
    it.id = master.id.clone();
    it.series = None;
    it.date = plus(master.date, moved);
    it.end_date = change.end_date.map(|end| plus(it.date, (end - change.date).get_days()));
    it.skip = master.skip.iter().filter(|d| **d != day).map(|d| plus(*d, moved)).collect();
    it.done_on = master.done_on.iter().map(|d| plus(*d, moved)).collect();
    it.done = master.done;
    if it.repeat.is_none() {
        it.repeat.clone_from(&master.repeat);
    }
    mark(&mut it, change.date, change.done);
    it
}

/// The parts of a rule but those that end it.
fn endless(rule: &str) -> String {
    let ends = |p: &&str| !p.get(..6).is_some_and(|k| k.eq_ignore_ascii_case("COUNT=") || k.eq_ignore_ascii_case("UNTIL="));
    rule.trim().trim_start_matches("RRULE:").split(';').filter(|p| !p.is_empty()).filter(ends).collect::<Vec<_>>().join(";")
}

/// How many times `master` has before `day`, those left out included.
fn times_before(master: &Item, day: Date) -> u32 {
    let Some(rule) = master.repeat.as_deref().and_then(|r| Rule::parse(r).ok()) else { return 0 };
    let n = rule.days(master.date, master.date, plus(day, -1), &[], usize::MAX).len();
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// `master` without its time on `day` ([`Scope::One`]) or without that one
/// and the later ones ([`Scope::Following`]). `None` when no time is left,
/// and for [`Scope::All`].
#[must_use]
pub fn without(master: &Item, day: Date, scope: Scope) -> Option<Item> {
    let mut kept = master.clone();
    match scope {
        Scope::One => {
            if !kept.skip.contains(&day) {
                kept.skip.push(day);
            }
            kept.done_on.retain(|d| *d != day);
        }
        Scope::Following => {
            if times_before(master, day) == 0 {
                return None;
            }
            let last = plus(day, -1);
            kept.repeat = master.repeat.as_deref().map(|r| format!("{};UNTIL={}", endless(r), last.strftime("%Y%m%d")));
            kept.skip.retain(|d| *d < day);
            kept.done_on.retain(|d| *d < day);
        }
        Scope::All => return None,
    }
    Some(kept)
}

/// A change to the time of `master` on `day`, for that time alone or for it
/// and the later ones: the item that repeats without them (when any time is
/// left), and the item the change makes, with the ID `id`. For every time,
/// or when no earlier time is left, that is the repeating item itself.
#[must_use]
pub fn split(master: &Item, day: Date, change: &Item, scope: Scope, id: Id) -> (Option<Item>, Item) {
    let kept = without(master, day, scope);
    if kept.is_none() {
        return (None, change_all(master, day, change));
    }
    if scope == Scope::One {
        let mut one = change.clone();
        (one.id, one.series, one.repeat, one.remote, one.task_link) = (id, None, None, None, None);
        one.skip.clear();
        one.done_on.clear();
        return (kept, one);
    }
    let mut rest = master.clone();
    rest.id = id;
    rest.date = day;
    rest.skip.retain(|d| *d >= day);
    rest.done_on.retain(|d| *d >= day);
    // "Ten times" is ten in all, also over the two parts.
    if let Some(count) = master.repeat.as_deref().and_then(|r| Rule::parse(r).ok()).and_then(|r| r.count) {
        let left = count.saturating_sub(times_before(master, day)).max(1);
        rest.repeat = master.repeat.as_deref().map(|r| format!("{};COUNT={left}", endless(r)));
    }
    let mut change = change.clone();
    (change.remote, change.task_link) = (None, None);
    if change.repeat == master.repeat {
        change.repeat = None;
    }
    (kept, change_all(&rest, day, &change))
}

/// Plain words for a rule, such as "Every week on Monday" or "Every 2 days".
#[must_use]
pub fn describe(text: &str) -> String {
    let Ok(rule) = Rule::parse(text) else { return "Repeats".to_owned() };
    let unit = match rule.freq {
        Freq::Daily => "day",
        Freq::Weekly => "week",
        Freq::Monthly => "month",
        Freq::Yearly => "year",
    };
    let mut out = if rule.interval == 1 { format!("Every {unit}") } else { format!("Every {} {unit}s", rule.interval) };
    if rule.freq == Freq::Weekly && !rule.by_day.is_empty() {
        let names: Vec<&str> = rule.by_day.iter().map(|(_, d)| code(*d)).collect();
        out.push_str(&format!(" on {}", names.join(", ")));
    }
    if let Some(c) = rule.count {
        out.push_str(&format!(", {c} times"));
    }
    if let Some(u) = rule.until {
        out.push_str(&format!(", until {}", u.strftime("%b %-d, %Y")));
    }
    out
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn weekly_on_days_with_count() {
        let r = Rule::parse("FREQ=WEEKLY;BYDAY=MO,WE;COUNT=4").unwrap();
        let d = r.days(date(2026, 11, 23), date(2026, 11, 1), date(2027, 1, 1), &[], 100);
        assert_eq!(d, vec![date(2026, 11, 23), date(2026, 11, 25), date(2026, 11, 30), date(2026, 12, 2)], "four times");
    }

    fn water() -> Item {
        let mut it = Item::new(Id::from_string("w"), "Water", crate::CalendarId::local(), date(2026, 11, 2));
        it.repeat = Some("FREQ=WEEKLY;BYDAY=MO;COUNT=10".into());
        it.done_on = vec![date(2026, 11, 9), date(2026, 11, 30)];
        it.skip = vec![date(2026, 11, 16), date(2026, 12, 7)];
        it
    }

    /// The time of `water` on a day, as the store gives it out.
    fn time(day: Date) -> Item {
        let mut it = water();
        it.id = Id::from_string(format!("w@{day}"));
        it.series = Some(Id::from_string("w"));
        (it.date, it.done) = (day, it.done_on.contains(&day));
        it.done_on.clear();
        it
    }

    fn days(it: &Item) -> Vec<Date> {
        let rule = Rule::parse(it.repeat.as_deref().unwrap()).unwrap();
        rule.days(it.date, it.date, date(2027, 12, 31), &it.skip, 100)
    }

    #[test]
    fn a_change_to_one_time_leaves_the_others() {
        let day = date(2026, 11, 23);
        let mut change = time(day);
        (change.title, change.date) = ("Water twice".into(), date(2026, 11, 24));
        let (kept, one) = split(&water(), day, &change, Scope::One, Id::from_string("new"));
        let kept = kept.unwrap();
        assert!(!days(&kept).contains(&day), "the day is free");
        assert_eq!((days(&kept).len(), kept.title.as_str()), (7, "Water"), "ten, less three left out");
        assert_eq!((one.id.as_str(), one.date, &one.repeat, one.skip.len()), ("new", date(2026, 11, 24), &None, 0));
        assert_eq!(day_of(&time(day).id), Some(day));
    }

    #[test]
    fn a_change_to_this_and_following_splits_the_series() {
        let day = date(2026, 11, 23);
        let mut change = time(day);
        (change.title, change.date) = ("Water all".into(), date(2026, 11, 24));
        change.repeat = Some("FREQ=WEEKLY;BYDAY=TU".into());
        let (kept, rest) = split(&water(), day, &change, Scope::Following, Id::from_string("new"));
        let kept = kept.unwrap();
        assert_eq!(days(&kept), [date(2026, 11, 2), date(2026, 11, 9)], "ends the day before");
        assert_eq!(kept.done_on, [date(2026, 11, 9)]);
        assert_eq!((rest.id.as_str(), rest.date), ("new", date(2026, 11, 24)));
        assert_eq!(rest.done_on, [date(2026, 12, 1)], "a day done moves with the change");
        assert!(!days(&rest).contains(&date(2026, 12, 8)), "and so does one left out");

        let (_, same_days) = split(&water(), day, &time(day), Scope::Following, Id::from_string("new"));
        assert_eq!(same_days.repeat.as_deref(), Some("FREQ=WEEKLY;BYDAY=MO;COUNT=7"), "ten in all");
        // From its first time on, it is the whole item.
        let (kept, all) = split(&water(), date(2026, 11, 2), &time(date(2026, 11, 2)), Scope::Following, Id::from_string("new"));
        assert!(kept.is_none());
        assert_eq!(all, water(), "nothing changed");
    }

    #[test]
    fn a_time_left_out_comes_back_when_it_is_saved() {
        let day = date(2026, 11, 23);
        let kept = without(&water(), day, Scope::One).unwrap();
        assert_eq!(change_all(&kept, day, &time(day)), water());
    }

    #[test]
    fn times_are_deleted_alone_or_with_the_later_ones() {
        let day = date(2026, 11, 23);
        assert_eq!(days(&without(&water(), day, Scope::One).unwrap()).len(), 7);
        assert_eq!(days(&without(&water(), day, Scope::Following).unwrap()).len(), 2);
        assert!(without(&water(), date(2026, 11, 2), Scope::Following).is_none(), "no time left");
        assert!(without(&water(), day, Scope::All).is_none());
    }

    #[test]
    fn every_other_week_until_and_skip() {
        let r = Rule::parse("RRULE:FREQ=WEEKLY;INTERVAL=2;UNTIL=20261222T000000Z").unwrap();
        let d = r.days(date(2026, 11, 24), date(2026, 11, 24), date(2027, 3, 1), &[date(2026, 12, 8)], 100);
        assert_eq!(d, vec![date(2026, 11, 24), date(2026, 12, 22)], "every other Tuesday, one skipped");
    }

    #[test]
    fn monthly_nth_and_last_weekday() {
        let second_tue = Rule::parse("FREQ=MONTHLY;BYDAY=2TU").unwrap();
        let d = second_tue.days(date(2026, 11, 10), date(2026, 11, 1), date(2027, 1, 31), &[], 10);
        assert_eq!(d, vec![date(2026, 11, 10), date(2026, 12, 8), date(2027, 1, 12)], "second Tuesdays");
        let last_fri = Rule::parse("FREQ=MONTHLY;BYDAY=-1FR").unwrap();
        let d = last_fri.days(date(2026, 11, 27), date(2026, 11, 1), date(2027, 1, 31), &[], 10);
        assert_eq!(d, vec![date(2026, 11, 27), date(2026, 12, 25), date(2027, 1, 29)], "last Fridays");
    }

    #[test]
    fn daily_yearly_and_window() {
        let r = Rule::parse("FREQ=DAILY;INTERVAL=3").unwrap();
        assert_eq!(
            r.days(date(2026, 11, 1), date(2026, 11, 5), date(2026, 11, 12), &[], 10),
            vec![date(2026, 11, 7), date(2026, 11, 10)],
            "every third day"
        );
        let y = Rule::parse("FREQ=YEARLY").unwrap();
        assert_eq!(
            y.days(date(2020, 2, 29), date(2026, 1, 1), date(2029, 1, 1), &[], 10),
            vec![date(2028, 2, 29)],
            "leap day birthdays"
        );
        assert!(Rule::parse("FREQ=HOURLY").is_err(), "unsupported frequency");
        assert_eq!(describe("FREQ=WEEKLY;BYDAY=MO"), "Every week on MO", "described");
        assert_eq!(
            Rule::parse("FREQ=WEEKLY;BYDAY=MO;COUNT=3").unwrap().to_rrule(),
            "FREQ=WEEKLY;BYDAY=MO;COUNT=3",
            "written back"
        );
    }
}
