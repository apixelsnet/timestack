//! Repeating items: the days an iCalendar RRULE falls on.
//!
//! Supports FREQ (DAILY, WEEKLY, MONTHLY, YEARLY), INTERVAL, COUNT, UNTIL,
//! BYDAY (with an ordinal for monthly and yearly rules, such as `2TU` or
//! `-1FR`), BYMONTHDAY and BYMONTH: what calendar apps write in practice.
//!
//! Feature doc: docs/features/20-event-editing-and-quick-add.md

use jiff::civil::{Date, Weekday};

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
