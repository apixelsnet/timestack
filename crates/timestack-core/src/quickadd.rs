//! Quick add: an event from plain words, such as "Lunch with Sam fri 12:30 1h #life"
//! or "gym every monday 7-8am". `ui/src/lib/quick.ts` reads the same way for
//! the sample backend; `quickadd-cases.json` holds both to it.
//!
//! Feature doc: docs/features/20-event-editing-and-quick-add.md

use jiff::Span;
use jiff::civil::{Date, Weekday};
use serde::Serialize;

/// What quick add understood.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuickAdd {
    /// The words that are not a date, time, length or space.
    pub title: String,
    /// The day; for one that repeats, its first.
    pub date: Date,
    /// Start in minutes from midnight; `None` for all day or a task without a time.
    pub start: Option<u16>,
    /// Length in minutes; 0 for all day.
    pub minutes: u16,
    /// A space named with `#`, without the `#`.
    pub space: Option<String>,
    /// Whether the words made it a task ("todo", "task").
    pub task: bool,
    /// How it repeats, as an RRULE value such as `FREQ=WEEKLY;BYDAY=MO`.
    pub repeat: Option<String>,
}

impl QuickAdd {
    /// End in minutes from midnight, kept inside the day.
    #[must_use]
    pub fn end(&self) -> Option<u16> {
        self.start.map(|s| s.saturating_add(self.minutes).min(DAY))
    }
}

/// What the words are read against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Context {
    /// Today.
    pub today: Date,
    /// The length of an event when none is given, in minutes.
    pub minutes: u16,
    /// Whether 3/4 is April 3 rather than March 4.
    pub day_first: bool,
}

const DAY: u16 = 24 * 60;
const NOON: u16 = 12 * 60;

const WEEKDAYS: [(&str, Weekday); 7] = [
    ("sunday", Weekday::Sunday),
    ("monday", Weekday::Monday),
    ("tuesday", Weekday::Tuesday),
    ("wednesday", Weekday::Wednesday),
    ("thursday", Weekday::Thursday),
    ("friday", Weekday::Friday),
    ("saturday", Weekday::Saturday),
];

const WORKDAYS: [Weekday; 5] = [Weekday::Monday, Weekday::Tuesday, Weekday::Wednesday, Weekday::Thursday, Weekday::Friday];

const MONTHS: [&str; 12] =
    ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];

/// Reads quick add words.
#[must_use]
pub fn parse(text: &str, cx: Context) -> QuickAdd {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut r = Reader::new(&words, cx);
    let mut i = 0;
    while i < r.tokens.len() {
        let used = r.read(i).unwrap_or(0);
        for t in r.tokens.iter_mut().skip(i).take(used) {
            t.title = false;
        }
        i += used.max(1);
    }
    r.finish(&words)
}

/// A word, or two that are read together: "7 pm" as `7pm`, "2 hours" as `2hours`.
struct Token {
    text: String,
    first: usize,
    words: usize,
    /// Not understood: part of the title.
    title: bool,
}

fn tokens(words: &[&str]) -> Vec<Token> {
    const JOINED: [&str; 15] =
        ["am", "pm", "a.m", "p.m", "a.m.", "p.m.", "h", "hr", "hrs", "hour", "hours", "min", "mins", "minute", "minutes"];
    let lower: Vec<String> = words.iter().map(|w| w.to_lowercase().trim_end_matches([',', ';']).to_owned()).collect();
    let mut out = Vec::with_capacity(lower.len());
    let mut i = 0;
    while let Some(word) = lower.get(i) {
        let number =
            word.starts_with(|c: char| c.is_ascii_digit()) && word.chars().all(|c| c.is_ascii_digit() || c == ':' || c == '.');
        let unit = lower.get(i + 1).filter(|next| number && JOINED.contains(&next.as_str()));
        let (text, words) = match unit {
            Some(unit) => (format!("{word}{}", unit.replace('.', "")), 2),
            None => (word.clone(), 1),
        };
        out.push(Token { text, first: i, words, title: true });
        i += words;
    }
    out
}

/// How something repeats, before its first day is known.
struct Repeat {
    freq: &'static str,
    interval: u16,
    days: Vec<Weekday>,
}

struct Reader {
    cx: Context,
    tokens: Vec<Token>,
    date: Option<Date>,
    start: Option<u16>,
    /// The time of a part of the day, such as "tomorrow evening", when no other is given.
    part: Option<u16>,
    minutes: Option<u16>,
    all_day: bool,
    space: Option<String>,
    task: bool,
    repeat: Option<Repeat>,
}

impl Reader {
    fn new(words: &[&str], cx: Context) -> Self {
        Self {
            cx,
            tokens: tokens(words),
            date: None,
            start: None,
            part: None,
            minutes: None,
            all_day: false,
            space: None,
            task: false,
            repeat: None,
        }
    }

    /// The word at `i`, empty past the end.
    fn word(&self, i: usize) -> &str {
        self.tokens.get(i).map_or("", |t| t.text.as_str())
    }

    /// Reads what starts at `i`; returns how many tokens it took.
    fn read(&mut self, i: usize) -> Option<usize> {
        self.mark(i).or_else(|| self.repeats(i)).or_else(|| self.day(i)).or_else(|| self.time(i)).or_else(|| self.length(i))
    }

    /// Takes the word before `i` out of the title when it only leads to what
    /// was understood at `i`, such as "at" before a time.
    fn drop_before(&mut self, i: usize, leads: &[&str]) {
        if let Some(t) = i.checked_sub(1).and_then(|p| self.tokens.get_mut(p))
            && leads.contains(&t.text.as_str())
        {
            t.title = false;
        }
    }

    /// `#space`, "task", "all day".
    fn mark(&mut self, i: usize) -> Option<usize> {
        let word = self.word(i).to_owned();
        if let Some(tag) = word.strip_prefix('#').filter(|t| !t.is_empty()) {
            self.space = Some(tag.to_owned());
            return Some(1);
        }
        match word.as_str() {
            "todo" | "task" => {
                self.task = true;
                Some(1)
            }
            "all-day" => {
                self.all_day = true;
                Some(1)
            }
            "all" if self.word(i + 1) == "day" => {
                self.all_day = true;
                Some(2)
            }
            _ => None,
        }
    }

    /// "every monday", "every other week", "every 2 months", "every mon, wed and fri".
    fn repeats(&mut self, i: usize) -> Option<usize> {
        if !matches!(self.word(i), "every" | "each") {
            return None;
        }
        let mut at = i + 1;
        let interval: u16 = match self.word(at) {
            "other" => 2,
            n => n.parse().ok().filter(|n| (2..100).contains(n)).unwrap_or(1),
        };
        if interval > 1 {
            at += 1;
        }
        let mut days = Vec::new();
        let freq = match self.word(at) {
            "day" | "days" => "DAILY",
            "week" | "weeks" => "WEEKLY",
            "month" | "months" => "MONTHLY",
            "year" | "years" => "YEARLY",
            "weekday" | "weekdays" if interval == 1 => {
                days.extend(WORKDAYS);
                "WEEKLY"
            }
            first => {
                days.push(weekday(first)?);
                while let Some((day, used)) = self.another_day(at + 1) {
                    if !days.contains(&day) {
                        days.push(day);
                    }
                    at += used;
                }
                days.sort_by_key(|d| d.to_monday_zero_offset());
                "WEEKLY"
            }
        };
        self.repeat = Some(Repeat { freq, interval, days });
        Some(at + 1 - i)
    }

    /// The next day of a list, with or without "and" before it.
    fn another_day(&self, i: usize) -> Option<(Weekday, usize)> {
        let skip = usize::from(matches!(self.word(i), "and" | "&" | "+"));
        weekday(self.word(i + skip)).map(|d| (d, skip + 1))
    }

    /// "today", "tomorrow morning", "next tue", "in 3 days", "dec 3", "24/12".
    fn day(&mut self, i: usize) -> Option<usize> {
        let today = self.cx.today;
        let word = self.word(i).trim_end_matches('.').to_owned();
        let next = self.word(i + 1).to_owned();
        let (date, used) = match word.as_str() {
            "today" => (today, 1),
            "tonight" => {
                self.part = Some(19 * 60);
                (today, 1)
            }
            "tomorrow" | "tmr" | "tmrw" => (plus_days(today, 1), 1),
            "weekend" => (weekend(today), 1),
            "this" if next == "weekend" => (weekend(today), 2),
            "this" => {
                if let Some(part) = part_of_day(&next) {
                    self.part = Some(part);
                    (today, 2)
                } else {
                    (coming(today, weekday(&next)?), 2)
                }
            }
            "next" => match next.as_str() {
                "week" => (coming(plus_days(today, 1), Weekday::Monday), 2),
                "month" => (today.last_of_month().tomorrow().ok()?, 2),
                "weekend" => (plus_days(weekend(today), 7), 2),
                _ => (plus_days(coming(today, weekday(&next)?), 7), 2),
            },
            "in" => {
                let n = count(&next)?;
                let ahead = match self.word(i + 2) {
                    "day" | "days" => Span::new().days(n),
                    "week" | "weeks" => Span::new().weeks(n),
                    "month" | "months" => Span::new().months(n),
                    _ => return None,
                };
                (today.saturating_add(ahead), 3)
            }
            _ => match weekday(&word) {
                Some(d) => (coming(today, d), 1),
                None => self.written_date(i)?,
            },
        };
        self.date = Some(date);
        self.drop_before(i, &["on", "by", "from", "starting"]);
        // "tomorrow morning"; elsewhere these words are part of the title.
        if let Some(part) = part_of_day(self.word(i + used)) {
            self.part = Some(part);
            return Some(used + 1);
        }
        Some(used)
    }

    /// "dec 3", "3 dec 2027", "24/12", "24.12.", "2026-12-24".
    fn written_date(&self, i: usize) -> Option<(Date, usize)> {
        let (a, b) = (self.word(i), self.word(i + 1));
        let named = month(a).zip(day_number(b)).or_else(|| month(b).zip(day_number(a)));
        if let Some((m, d)) = named {
            return match year(self.word(i + 2)) {
                Some(y) => Date::new(y, m, d).ok().map(|date| (date, 3)),
                None => coming_date(self.cx.today, m, d).map(|date| (date, 2)),
            };
        }
        numeric_date(a, self.cx).map(|date| (date, 1))
    }

    /// "9am", "at 9", "12:30-13:30", "3pm to 5pm".
    fn time(&mut self, i: usize) -> Option<usize> {
        let led = i.checked_sub(1).map_or("", |p| self.word(p)).to_owned();
        let known = matches!(led.as_str(), "at" | "from");
        let word = self.word(i).to_owned();
        let ((start, end), used) = if let Some((a, b)) = word.split_once(['-', '–', '—']) {
            (range(&Clock::read(a)?, &Clock::read(b)?, known)?, 1)
        } else {
            let from = Clock::read(&word)?;
            let to = matches!(self.word(i + 1), "to" | "until" | "till" | "-" | "–" | "—")
                .then(|| Clock::read(self.word(i + 2)))
                .flatten()
                .and_then(|to| range(&from, &to, known));
            let Some(span) = to else {
                if !from.explicit() && led != "at" {
                    return None;
                }
                self.start = Some(Some(from.minutes(None)).filter(|m| *m < DAY)?);
                self.drop_before(i, &["at", "from", "by"]);
                return Some(1);
            };
            (span, 3)
        };
        self.start = Some(start);
        self.minutes = Some(end - start);
        self.drop_before(i, &["at", "from"]);
        Some(used)
    }

    /// "1h", "for 45 min", "1.5 hours"; "in 20 minutes" is not a length.
    fn length(&mut self, i: usize) -> Option<usize> {
        if i.checked_sub(1).is_some_and(|p| matches!(self.word(p), "in" | "every" | "each")) {
            return None;
        }
        self.minutes = Some(length(self.word(i))?);
        self.drop_before(i, &["for"]);
        Some(1)
    }

    fn finish(mut self, words: &[&str]) -> QuickAdd {
        self.last_word_repeats();
        let mut date = self.date.unwrap_or(self.cx.today);
        let repeat = self.repeat.take().map(|r| {
            // The first of its days, from the day given on.
            if let Some(first) = r.days.iter().map(|d| coming(date, *d)).min() {
                date = first;
            }
            r.rule(date)
        });
        let title: Vec<&str> =
            self.tokens.iter().filter(|t| t.title).flat_map(|t| words.iter().skip(t.first).take(t.words)).copied().collect();
        QuickAdd {
            title: title.join(" ").trim_end_matches([',', ';']).to_owned(),
            date,
            start: self.start.or(self.part).filter(|_| !self.all_day),
            minutes: if self.all_day { 0 } else { self.minutes.unwrap_or(self.cx.minutes) },
            space: self.space,
            task: self.task,
            repeat,
        }
    }

    /// "standup 9:30 daily" repeats; "daily standup 9:30" and "write weekly
    /// report" keep the word, as it says what it is.
    fn last_word_repeats(&mut self) {
        if self.repeat.is_some() || self.tokens.iter().filter(|t| t.title).count() < 2 {
            return;
        }
        let Some(last) = self.tokens.iter_mut().rfind(|t| t.title) else { return };
        let (freq, interval) = match last.text.as_str() {
            "daily" => ("DAILY", 1),
            "weekly" => ("WEEKLY", 1),
            "biweekly" | "fortnightly" => ("WEEKLY", 2),
            "monthly" => ("MONTHLY", 1),
            "yearly" | "annually" => ("YEARLY", 1),
            _ => return,
        };
        last.title = false;
        self.repeat = Some(Repeat { freq, interval, days: Vec::new() });
    }
}

impl Repeat {
    /// The RRULE value, for a first day.
    fn rule(&self, first: Date) -> String {
        let mut out = format!("FREQ={}", self.freq);
        if self.interval > 1 {
            out.push_str(&format!(";INTERVAL={}", self.interval));
        }
        match self.freq {
            "WEEKLY" if self.days.is_empty() => out.push_str(&format!(";BYDAY={}", crate::recur::code(first.weekday()))),
            "WEEKLY" => {
                let days: Vec<&str> = self.days.iter().map(|d| crate::recur::code(*d)).collect();
                out.push_str(&format!(";BYDAY={}", days.join(",")));
            }
            "MONTHLY" => out.push_str(&format!(";BYMONTHDAY={}", first.day())),
            _ => {}
        }
        out
    }
}

/// A time as written.
struct Clock {
    hour: u16,
    minute: u16,
    pm: Option<bool>,
    colon: bool,
}

impl Clock {
    /// `9`, `9am`, `9:30`, `21.15`, `noon`.
    fn read(word: &str) -> Option<Self> {
        match word {
            "noon" | "midday" => return Some(Self { hour: 12, minute: 0, pm: Some(true), colon: false }),
            "midnight" => return Some(Self { hour: 12, minute: 0, pm: Some(false), colon: false }),
            _ => {}
        }
        let (body, pm) = if let Some(b) = word.strip_suffix("am") {
            (b, Some(false))
        } else if let Some(b) = word.strip_suffix("pm") {
            (b, Some(true))
        } else {
            (word, None)
        };
        let (h, m) = body.split_once([':', '.']).map_or((body, None), |(h, m)| (h, Some(m)));
        let hour = digits(h, 2)?;
        let minute = match m {
            Some(m) if m.len() == 2 => digits(m, 2)?,
            Some(_) => return None,
            None => 0,
        };
        let fits = if pm.is_some() { (1..=12).contains(&hour) } else { hour < 24 || (hour == 24 && minute == 0) };
        (fits && minute < 60).then_some(Self { hour, minute, pm, colon: m.is_some() })
    }

    /// Reads as a time on its own, not as a plain number.
    const fn explicit(&self) -> bool {
        self.pm.is_some() || self.colon
    }

    /// Minutes from midnight, with `pm` for a time that does not say.
    fn minutes(&self, pm: Option<bool>) -> u16 {
        match self.pm.or(pm.filter(|_| (1..=12).contains(&self.hour))) {
            Some(pm) => (self.hour % 12 + if pm { 12 } else { 0 }) * 60 + self.minute,
            None => self.hour * 60 + self.minute,
        }
    }
}

/// Start and end of "9-10am", "11am-1", "22:00-1:00"; past midnight it ends at
/// midnight. Two plain numbers are a time only when `known` ("from 9 to 11").
fn range(from: &Clock, to: &Clock, known: bool) -> Option<(u16, u16)> {
    if !(known || from.explicit() || to.explicit()) {
        return None;
    }
    let (mut start, mut end) = (from.minutes(to.pm), to.minutes(from.pm));
    if start >= end {
        if from.pm.is_none() && to.pm.is_some() && start >= NOON {
            // 11-1pm is from 11 in the morning.
            start -= NOON;
        } else if to.pm.is_none() && end <= NOON && end + NOON > start {
            // 11:30-1:00 is until 1 in the afternoon.
            end += NOON;
        }
    }
    (start < DAY).then_some((start, if end <= start { DAY } else { end }))
}

/// A length such as `1h`, `90m`, `1h30`, `1.5h`, `45min`, `2hours`.
fn length(word: &str) -> Option<u16> {
    let at = word.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ','))?;
    let (number, unit) = word.split_at(at);
    let minutes = if matches!(unit, "m" | "min" | "mins" | "minute" | "minutes") {
        digits(number, 4)?
    } else {
        let rest = ["hours", "hour", "hrs", "hr", "h"].iter().find_map(|h| unit.strip_prefix(h))?;
        match number.split_once(['.', ',']) {
            // 1.5 hours; 1.25 hours.
            Some((h, part)) if rest.is_empty() => {
                let hundredths = digits(part, 2)? * if part.len() == 1 { 10 } else { 1 };
                digits(h, 2)? * 60 + hundredths * 60 / 100
            }
            Some(_) => return None,
            None => {
                let rest = rest.trim_end_matches("min").trim_end_matches('m');
                let more = if rest.is_empty() { 0 } else { digits(rest, 2).filter(|m| *m < 60)? };
                digits(number, 2)? * 60 + more
            }
        }
    };
    (minutes > 0).then_some(minutes.min(DAY))
}

/// A number of up to `most` digits and nothing else.
fn digits(text: &str, most: usize) -> Option<u16> {
    let plain = !text.is_empty() && text.len() <= most && text.bytes().all(|b| b.is_ascii_digit());
    plain.then(|| text.parse().ok()).flatten()
}

/// "3", "a", "two": how many days, weeks or months ahead.
fn count(word: &str) -> Option<i64> {
    match word {
        "a" | "one" => Some(1),
        "two" => Some(2),
        "three" => Some(3),
        "four" => Some(4),
        _ => digits(word, 3).map(i64::from),
    }
}

fn weekday(word: &str) -> Option<Weekday> {
    let word = word.trim_end_matches('.');
    WEEKDAYS.iter().find(|(full, _)| word.len() >= 3 && full.starts_with(word)).map(|(_, d)| *d)
}

fn month(word: &str) -> Option<i8> {
    let word = word.trim_end_matches('.');
    if word == "sept" {
        return Some(9);
    }
    let at = MONTHS.iter().position(|full| word.len() >= 3 && full.starts_with(word))?;
    i8::try_from(at + 1).ok()
}

/// "3", "3rd", "3.": a day of the month.
fn day_number(word: &str) -> Option<i8> {
    let word = ["st", "nd", "rd", "th", "."].iter().find_map(|end| word.strip_suffix(end)).unwrap_or(word);
    digits(word, 2).and_then(|d| i8::try_from(d).ok()).filter(|d| (1..=31).contains(d))
}

fn year(word: &str) -> Option<i16> {
    digits(word, 4).filter(|y| (2000..2200).contains(y)).and_then(|y| i16::try_from(y).ok())
}

/// "2026-12-24", "24.12.", "24.12.2026", "12/24", "24/12/26".
fn numeric_date(word: &str, cx: Context) -> Option<Date> {
    // "24/7" is always on, not July 24.
    if word == "24/7" {
        return None;
    }
    let small = |t: &str| digits(t, 2).and_then(|n| i8::try_from(n).ok());
    if let [y, m, d] = word.split('-').collect::<Vec<_>>()[..] {
        return Date::new(year(y)?, small(m)?, small(d)?).ok();
    }
    let slashed = word.contains('/');
    let parts: Vec<&str> = word.split(if slashed { '/' } else { '.' }).collect();
    let (a, b, y) = match parts[..] {
        [a, b] if slashed => (a, b, None),
        [a, b, ""] if !slashed => (a, b, None),
        [a, b, y] if y.len() == 4 => (a, b, Some(year(y)?)),
        [a, b, y] if y.len() == 2 => (a, b, Some(2000 + i16::from(small(y)?))),
        _ => return None,
    };
    let (a, b) = (small(a)?, small(b)?);
    // Dots are day first everywhere; a number over 12 can only be the day.
    let day_first = !slashed || a > 12 || (b <= 12 && cx.day_first);
    let (d, m) = if day_first { (a, b) } else { (b, a) };
    match y {
        Some(y) => Date::new(y, m, d).ok(),
        None => coming_date(cx.today, m, d),
    }
}

fn plus_days(date: Date, days: i64) -> Date {
    date.saturating_add(Span::new().days(days))
}

/// The first `day` from `date` on.
fn coming(date: Date, day: Weekday) -> Date {
    let ahead = (day.to_sunday_zero_offset() - date.weekday().to_sunday_zero_offset()).rem_euclid(7);
    plus_days(date, i64::from(ahead))
}

/// Saturday, or today while the weekend is on.
fn weekend(today: Date) -> Date {
    if today.weekday() == Weekday::Sunday { today } else { coming(today, Weekday::Saturday) }
}

/// A day of a month, this year or else the next.
fn coming_date(today: Date, month: i8, day: i8) -> Option<Date> {
    let this_year = Date::new(today.year(), month, day).ok().filter(|d| *d >= today);
    this_year.or_else(|| Date::new(today.year() + 1, month, day).ok())
}

/// When a part of the day starts, for words right after a day.
fn part_of_day(word: &str) -> Option<u16> {
    match word {
        "morning" => Some(9 * 60),
        "afternoon" => Some(14 * 60),
        "evening" => Some(19 * 60),
        "night" => Some(20 * 60),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;
    use serde::Deserialize;

    use super::*;

    /// The cases `ui/e2e/quick-words.spec.ts` checks too.
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Case {
        text: String,
        #[serde(default)]
        day_first: bool,
        today: Date,
        title: String,
        date: Date,
        start: Option<u16>,
        minutes: u16,
        #[serde(default)]
        space: Option<String>,
        #[serde(default)]
        task: bool,
        #[serde(default)]
        repeat: Option<String>,
    }

    #[test]
    fn reads_every_case() {
        let cases: Vec<Case> = serde_json::from_str(include_str!("quickadd-cases.json")).unwrap();
        assert!(cases.len() > 60, "the cases are there");
        for c in cases {
            let got = parse(&c.text, Context { today: c.today, minutes: 30, day_first: c.day_first });
            let want = QuickAdd {
                title: c.title,
                date: c.date,
                start: c.start,
                minutes: c.minutes,
                space: c.space,
                task: c.task,
                repeat: c.repeat,
            };
            assert_eq!(got, want, "{:?}", c.text);
            if let Some(rule) = &got.repeat {
                assert!(crate::recur::Rule::parse(rule).is_ok(), "{rule} is a rule");
            }
        }
    }

    #[test]
    fn ends_inside_the_day() {
        let q = parse("Party 11pm 3h", Context { today: date(2026, 11, 24), minutes: 30, day_first: false });
        assert_eq!((q.start, q.end()), (Some(23 * 60), Some(24 * 60)), "until midnight");
    }
}
