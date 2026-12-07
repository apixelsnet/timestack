//! iCalendar (RFC 5545) events: reading what calendar apps write, and
//! writing events back for CalDAV and export.

use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;

/// A moment as written in a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum When {
    /// A whole day (`VALUE=DATE`).
    Date(Date),
    /// A wall-clock time with no zone: the reader's own time.
    Floating(DateTime),
    /// A time in UTC (ends with `Z`).
    Utc(DateTime),
    /// A wall-clock time in a named zone (`TZID=`).
    Zoned(DateTime, String),
}

/// Common Windows zone names (Outlook writes them) and their IANA names.
const WINDOWS_ZONES: [(&str, &str); 16] = [
    ("Pacific Standard Time", "America/Los_Angeles"),
    ("Mountain Standard Time", "America/Denver"),
    ("Central Standard Time", "America/Chicago"),
    ("Eastern Standard Time", "America/New_York"),
    ("GMT Standard Time", "Europe/London"),
    ("W. Europe Standard Time", "Europe/Berlin"),
    ("Romance Standard Time", "Europe/Paris"),
    ("Central Europe Standard Time", "Europe/Budapest"),
    ("Tokyo Standard Time", "Asia/Tokyo"),
    ("China Standard Time", "Asia/Shanghai"),
    ("Singapore Standard Time", "Asia/Singapore"),
    ("Taipei Standard Time", "Asia/Taipei"),
    ("India Standard Time", "Asia/Kolkata"),
    ("AUS Eastern Standard Time", "Australia/Sydney"),
    ("UTC", "UTC"),
    ("Coordinated Universal Time", "UTC"),
];

/// The zone a TZID names: an IANA name, a Windows name, or none.
#[must_use]
pub fn zone(tzid: &str) -> Option<TimeZone> {
    let id = tzid.trim_matches('"');
    TimeZone::get(id)
        .ok()
        .or_else(|| WINDOWS_ZONES.iter().find(|(w, _)| *w == id).and_then(|(_, iana)| TimeZone::get(iana).ok()))
        .or_else(|| id.rsplit('/').next().and_then(|tail| TimeZone::get(tail).ok()))
}

impl When {
    /// The day and, for timed values, the minute of the day in `tz`.
    #[must_use]
    pub fn local(&self, tz: &TimeZone) -> (Date, Option<u16>) {
        let dt = match self {
            Self::Date(d) => return (*d, None),
            Self::Floating(dt) => *dt,
            Self::Utc(dt) => TimeZone::UTC.to_timestamp(*dt).map_or(*dt, |ts| tz.to_datetime(ts)),
            Self::Zoned(dt, id) => match zone(id) {
                Some(z) => z.to_timestamp(*dt).map_or(*dt, |ts| tz.to_datetime(ts)),
                None => *dt,
            },
        };
        let minute = u16::try_from(i32::from(dt.hour()) * 60 + i32::from(dt.minute())).unwrap_or(0);
        (dt.date(), Some(minute))
    }

    /// Whether it is a whole day.
    #[must_use]
    pub const fn is_date(&self) -> bool {
        matches!(self, Self::Date(_))
    }
}

/// An event read from a file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VEvent {
    /// UID.
    pub uid: String,
    /// SUMMARY.
    pub summary: String,
    /// LOCATION.
    pub location: String,
    /// DESCRIPTION.
    pub description: String,
    /// DTSTART.
    pub start: Option<When>,
    /// DTEND.
    pub end: Option<When>,
    /// DURATION in minutes.
    pub duration: Option<i64>,
    /// RRULE value.
    pub rrule: Option<String>,
    /// EXDATE values.
    pub exdates: Vec<When>,
    /// RECURRENCE-ID: this event changes one time of a repeating event.
    pub recurrence_id: Option<When>,
    /// STATUS:CANCELLED.
    pub cancelled: bool,
    /// URL, or a call link a server adds (X-GOOGLE-CONFERENCE, Teams).
    pub url: String,
    /// ORGANIZER's address, in lower case.
    pub organizer: String,
    /// ATTENDEEs: the people invited, with their answers (PARTSTAT).
    pub attendees: Vec<timestack_core::Guest>,
}

/// The address of a `mailto:` value, in lower case; empty for others.
fn mailto(v: &str) -> String {
    let v = v.trim();
    match v.get(..7) {
        Some(p) if p.eq_ignore_ascii_case("mailto:") => v[7..].trim().to_lowercase(),
        _ => String::new(),
    }
}

/// Joins folded lines (a line starting with a space or tab continues the one before).
fn unfold(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for raw in text.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if let Some(rest) = line.strip_prefix(' ').or_else(|| line.strip_prefix('\t'))
            && let Some(last) = out.last_mut()
        {
            last.push_str(rest);
            continue;
        }
        if !line.is_empty() {
            out.push(line.to_owned());
        }
    }
    out
}

/// Splits `NAME;P1=V1;P2="V2":value`.
/// A property's name, parameters and value.
type Property = (String, Vec<(String, String)>, String);

fn property(line: &str) -> Option<Property> {
    let mut in_quotes = false;
    let colon = line.char_indices().find(|(_, c)| {
        if *c == '"' {
            in_quotes = !in_quotes;
        }
        *c == ':' && !in_quotes
    })?;
    let (head, value) = (&line[..colon.0], &line[colon.0 + 1..]);
    let mut parts = head.split(';');
    let name = parts.next()?.to_ascii_uppercase();
    let params =
        parts.filter_map(|p| p.split_once('=')).map(|(k, v)| (k.to_ascii_uppercase(), v.trim_matches('"').to_owned())).collect();
    Some((name, params, value.to_owned()))
}

fn unescape(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    let mut chars = v.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n' | 'N') => out.push('\n'),
                Some(other) => out.push(other),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn escape(v: &str) -> String {
    v.replace('\\', "\\\\").replace(';', "\\;").replace(',', "\\,").replace('\n', "\\n")
}

fn num<T: std::str::FromStr>(s: &str, a: usize, b: usize) -> Option<T> {
    s.get(a..b)?.parse().ok()
}

/// Reads `20261124`, `20261124T104000`, `20261124T104000Z`.
fn when(value: &str, params: &[(String, String)]) -> Option<When> {
    let v = value.trim();
    let date = Date::new(num(v, 0, 4)?, num(v, 4, 6)?, num(v, 6, 8)?).ok()?;
    let is_date = params.iter().any(|(k, p)| k == "VALUE" && p.eq_ignore_ascii_case("DATE")) || v.len() == 8;
    if is_date {
        return Some(When::Date(date));
    }
    let dt = date.at(num(v, 9, 11)?, num(v, 11, 13)?, num(v, 13, 15).unwrap_or(0), 0);
    if v.ends_with('Z') || v.ends_with('z') {
        return Some(When::Utc(dt));
    }
    match params.iter().find(|(k, _)| k == "TZID") {
        Some((_, id)) => Some(When::Zoned(dt, id.clone())),
        None => Some(When::Floating(dt)),
    }
}

/// Reads `PT1H30M`, `P1D`, `-PT15M` into minutes.
fn duration(v: &str) -> Option<i64> {
    let (neg, v) = v.strip_prefix('-').map_or((false, v), |r| (true, r));
    let v = v.trim_start_matches('+').strip_prefix('P')?;
    let mut total = 0i64;
    let mut n = String::new();
    let mut in_time = false;
    for c in v.chars() {
        match c {
            'T' => in_time = true,
            '0'..='9' => n.push(c),
            _ => {
                let x: i64 = n.parse().ok()?;
                n.clear();
                total += match (c, in_time) {
                    ('W', _) => x * 7 * 1440,
                    ('D', _) => x * 1440,
                    ('H', true) => x * 60,
                    ('M', true) => x,
                    ('S', true) => x / 60,
                    _ => return None,
                };
            }
        }
    }
    Some(if neg { -total } else { total })
}

/// Reads every event of a calendar file. Events without a start are left out.
#[must_use]
pub fn parse(text: &str) -> Vec<VEvent> {
    let mut out = Vec::new();
    let mut cur: Option<VEvent> = None;
    let mut depth = 0u32;
    for line in unfold(text) {
        let Some((name, params, value)) = property(&line) else { continue };
        match (name.as_str(), cur.is_some()) {
            ("BEGIN", false) if value.eq_ignore_ascii_case("VEVENT") => cur = Some(VEvent::default()),
            ("BEGIN", true) => depth += 1,
            ("END", true) if depth > 0 => depth -= 1,
            ("END", true) => {
                if let Some(ev) = cur.take().filter(|e| e.start.is_some()) {
                    out.push(ev);
                }
            }
            (_, true) if depth == 0 => {
                let Some(ev) = cur.as_mut() else { continue };
                match name.as_str() {
                    "UID" => ev.uid = value.trim().to_owned(),
                    "SUMMARY" => ev.summary = unescape(&value),
                    "LOCATION" => ev.location = unescape(&value),
                    "DESCRIPTION" => ev.description = unescape(&value),
                    "DTSTART" => ev.start = when(&value, &params),
                    "DTEND" => ev.end = when(&value, &params),
                    "DURATION" => ev.duration = duration(&value),
                    "RRULE" => ev.rrule = Some(value.trim().to_owned()),
                    "EXDATE" => ev.exdates.extend(value.split(',').filter_map(|v| when(v, &params))),
                    "RECURRENCE-ID" => ev.recurrence_id = when(&value, &params),
                    "STATUS" => ev.cancelled = value.trim().eq_ignore_ascii_case("CANCELLED"),
                    "ORGANIZER" => ev.organizer = mailto(&value),
                    "ATTENDEE" => {
                        let param = |k: &str| params.iter().find(|(p, _)| p == k).map(|(_, v)| v.as_str()).unwrap_or_default();
                        let address = mailto(&value);
                        if address.contains('@')
                            && !param("CUTYPE").eq_ignore_ascii_case("ROOM")
                            && !param("CUTYPE").eq_ignore_ascii_case("RESOURCE")
                        {
                            let mut g = timestack_core::Guest::new(&address, param("CN"));
                            g.answer = timestack_core::Answer::parse(param("PARTSTAT"));
                            ev.attendees.push(g);
                        }
                    }
                    "URL"
                    | "X-GOOGLE-CONFERENCE"
                    | "X-MICROSOFT-SKYPETEAMSMEETINGURL"
                    | "X-MICROSOFT-ONLINEMEETINGEXTERNALLINK"
                        if ev.url.is_empty() =>
                    {
                        ev.url = value.trim().to_owned();
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    out
}

fn utc_stamp(dt: DateTime, tz: &TimeZone) -> String {
    let utc = tz.to_timestamp(dt).map_or(dt, |ts| TimeZone::UTC.to_datetime(ts));
    utc.strftime("%Y%m%dT%H%M%SZ").to_string()
}

/// One event to write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Out<'a> {
    /// UID.
    pub uid: &'a str,
    /// SUMMARY.
    pub summary: &'a str,
    /// LOCATION.
    pub location: &'a str,
    /// DESCRIPTION.
    pub description: &'a str,
    /// First day.
    pub date: Date,
    /// Last day, for events over several days.
    pub end_date: Option<Date>,
    /// Start and end minutes; `None` for all day.
    pub times: Option<(u16, u16)>,
    /// RRULE value.
    pub rrule: Option<&'a str>,
    /// Days removed from a repeating event.
    pub exdates: &'a [Date],
    /// The meeting link (URL); empty for none.
    pub url: &'a str,
    /// ORGANIZER's address; written only with guests.
    pub organizer: &'a str,
    /// The people invited, as ATTENDEEs; a server that schedules sends
    /// them the invitations.
    pub guests: &'a [timestack_core::Guest],
}

/// A content line ending in CRLF, folded at 75 bytes (RFC 5545 3.1), never
/// inside a character.
fn fold(line: &str) -> String {
    let mut out = String::with_capacity(line.len() + 8);
    let mut width = 0;
    for c in line.chars() {
        if width + c.len_utf8() > 75 {
            out.push_str("\r\n ");
            width = 1;
        }
        out.push(c);
        width += c.len_utf8();
    }
    out.push_str("\r\n");
    out
}

/// A parameter value, quoted when it holds characters that would end it.
fn param_value(v: &str) -> String {
    let v: String = v.chars().filter(|c| !matches!(c, '"' | '\r' | '\n')).collect();
    if v.contains([';', ':', ',']) { format!("\"{v}\"") } else { v }
}

/// Writes events as one calendar file. Times are written in UTC from `tz`.
#[must_use]
pub fn write(events: &[Out<'_>], tz: &TimeZone, stamp: DateTime) -> String {
    let mut s = String::from("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//TimeStack//TimeStack//EN\r\nCALSCALE:GREGORIAN\r\n");
    for e in events {
        s.push_str("BEGIN:VEVENT\r\n");
        s.push_str(&format!("UID:{}\r\nDTSTAMP:{}\r\n", e.uid, utc_stamp(stamp, tz)));
        match e.times {
            Some((from, to)) => {
                let at = |m: u16| e.date.at(i8::try_from(m / 60).unwrap_or(0), i8::try_from(m % 60).unwrap_or(0), 0, 0);
                let end = if to >= 1440 { e.date.saturating_add(jiff::Span::new().days(1)).at(0, 0, 0, 0) } else { at(to) };
                s.push_str(&format!("DTSTART:{}\r\nDTEND:{}\r\n", utc_stamp(at(from), tz), utc_stamp(end, tz)));
            }
            None => {
                let last = e.end_date.unwrap_or(e.date).saturating_add(jiff::Span::new().days(1));
                s.push_str(&format!(
                    "DTSTART;VALUE=DATE:{}\r\nDTEND;VALUE=DATE:{}\r\n",
                    e.date.strftime("%Y%m%d"),
                    last.strftime("%Y%m%d")
                ));
            }
        }
        if let Some(r) = e.rrule {
            s.push_str(&format!("RRULE:{r}\r\n"));
        }
        for x in e.exdates {
            s.push_str(&format!("EXDATE;VALUE=DATE:{}\r\n", x.strftime("%Y%m%d")));
        }
        s.push_str(&format!("SUMMARY:{}\r\n", escape(e.summary)));
        if !e.location.is_empty() {
            s.push_str(&format!("LOCATION:{}\r\n", escape(e.location)));
        }
        if !e.description.is_empty() {
            s.push_str(&format!("DESCRIPTION:{}\r\n", escape(e.description)));
        }
        if let Some(url) = timestack_core::meeting::checked(e.url) {
            s.push_str(&format!("URL:{url}\r\n"));
        }
        if !e.guests.is_empty() && e.organizer.contains('@') {
            s.push_str(&format!("ORGANIZER:mailto:{}\r\n", e.organizer));
            for g in e.guests {
                let partstat = match g.answer {
                    timestack_core::Answer::None => "NEEDS-ACTION;RSVP=TRUE",
                    timestack_core::Answer::Accepted => "ACCEPTED",
                    timestack_core::Answer::Declined => "DECLINED",
                    timestack_core::Answer::Maybe => "TENTATIVE",
                };
                let cn = if g.name.is_empty() { String::new() } else { format!(";CN={}", param_value(&g.name)) };
                s.push_str(&fold(&format!("ATTENDEE{cn};ROLE=REQ-PARTICIPANT;PARTSTAT={partstat}:mailto:{}", g.address)));
            }
        }
        s.push_str("END:VEVENT\r\n");
    }
    s.push_str("END:VCALENDAR\r\n");
    s
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    const GOOGLE: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTIMEZONE\r\nTZID:Europe/Berlin\r\nBEGIN:STANDARD\r\nDTSTART:19701025T030000\r\nEND:STANDARD\r\nEND:VTIMEZONE\r\nBEGIN:VEVENT\r\nDTSTART;TZID=Europe/Berlin:20261124T150000\r\nDTEND;TZID=Europe/Berlin:20261124T160000\r\nUID:abc@google.com\r\nSUMMARY:Design review\\, round 2\r\nLOCATION:Room 4\r\nDESCRIPTION:Line one\\nline two that is folded\r\n  across lines\r\nBEGIN:VALARM\r\nTRIGGER:-PT10M\r\nEND:VALARM\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nDTSTART;VALUE=DATE:20261225\r\nDTEND;VALUE=DATE:20261226\r\nUID:xmas\r\nSUMMARY:Christmas\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nDTSTART:20261201T090000Z\r\nDURATION:PT45M\r\nRRULE:FREQ=WEEKLY;COUNT=3\r\nEXDATE:20261208T090000Z\r\nUID:weekly\r\nSUMMARY:Sync\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

    #[test]
    fn reads_google_style_file() {
        let evs = parse(GOOGLE);
        assert_eq!(evs.len(), 3, "three events, alarms ignored");
        assert_eq!(evs[0].summary, "Design review, round 2", "escaped comma");
        assert_eq!(evs[0].description, "Line one\nline two that is folded across lines", "folded and newline");
        let berlin_in_utc = evs[0].start.as_ref().unwrap().local(&TimeZone::UTC);
        assert_eq!(berlin_in_utc, (date(2026, 11, 24), Some(14 * 60)), "Berlin 15:00 is 14:00 UTC in winter");
        assert_eq!(evs[1].start, Some(When::Date(date(2026, 12, 25))), "all day");
        assert_eq!(evs[2].duration, Some(45), "duration");
        assert_eq!(evs[2].exdates.len(), 1, "one exception");
    }

    #[test]
    fn windows_zone_names_and_durations() {
        let e =
            parse("BEGIN:VEVENT\nUID:o\nDTSTART;TZID=\"Pacific Standard Time\":20261124T090000\nDURATION:P1DT2H\nEND:VEVENT\n");
        assert_eq!(e[0].start.as_ref().unwrap().local(&TimeZone::UTC), (date(2026, 11, 24), Some(17 * 60)), "Pacific is UTC-8");
        assert_eq!(e[0].duration, Some(1440 + 120), "a day and two hours");
        assert!(parse("BEGIN:VEVENT\nUID:x\nEND:VEVENT\n").is_empty(), "no start, no event");
    }

    #[test]
    fn writes_what_it_reads() {
        let out = Out {
            uid: "u1",
            summary: "Lunch; with Sam, Ana",
            location: "",
            description: "",
            date: date(2026, 11, 27),
            end_date: None,
            times: Some((750, 810)),
            rrule: Some("FREQ=WEEKLY"),
            exdates: &[],
            url: "https://meet.jit.si/TimeStack-test",
            organizer: "",
            guests: &[],
        };
        let text = write(&[out], &TimeZone::UTC, date(2026, 11, 24).at(10, 0, 0, 0));
        let back = parse(&text);
        assert_eq!(back[0].summary, "Lunch; with Sam, Ana", "summary round trip");
        assert_eq!(back[0].url, "https://meet.jit.si/TimeStack-test", "meeting link round trip");
        assert_eq!(back[0].start, Some(When::Utc(date(2026, 11, 27).at(12, 30, 0, 0))), "start in UTC");
        assert_eq!(back[0].rrule.as_deref(), Some("FREQ=WEEKLY"), "rule kept");
        assert!(!text.contains("ORGANIZER") && !text.contains("ATTENDEE"), "no guests, no organizer");
    }

    #[test]
    fn guests_round_trip_with_their_answers() {
        let mut sam = timestack_core::Guest::new("Sam@Example.com", "Lee, Sam");
        sam.answer = timestack_core::Answer::Accepted;
        let guests = [sam, timestack_core::Guest::new("priya@contoso.com", "")];
        let out = Out {
            uid: "u2",
            summary: "Planning",
            location: "",
            description: "",
            date: date(2026, 12, 9),
            end_date: None,
            times: Some((600, 660)),
            rrule: None,
            exdates: &[],
            url: "",
            organizer: "ana@fastmail.com",
            guests: &guests,
        };
        let text = write(&[out], &TimeZone::UTC, date(2026, 12, 7).at(10, 0, 0, 0));
        assert!(text.contains("ORGANIZER:mailto:ana@fastmail.com\r\n"), "organizer: {text}");
        assert!(text.contains("CN=\"Lee, Sam\""), "a name with a comma is quoted: {text}");
        let unfolded = text.replace("\r\n ", "");
        assert!(unfolded.contains("PARTSTAT=NEEDS-ACTION;RSVP=TRUE:mailto:priya@contoso.com"), "a new guest is asked: {text}");
        assert!(text.lines().all(|l| l.len() <= 76), "lines folded: {text}");
        let back = parse(&text);
        assert_eq!(back[0].organizer, "ana@fastmail.com", "organizer read");
        assert_eq!(back[0].attendees.len(), 2, "both guests read");
        assert_eq!(back[0].attendees[0].address, "sam@example.com", "address in lower case");
        assert_eq!(back[0].attendees[0].name, "Lee, Sam", "name read");
        assert_eq!(back[0].attendees[0].answer, timestack_core::Answer::Accepted, "answer read");
        assert_eq!(back[0].attendees[1].answer, timestack_core::Answer::None, "no answer yet");
        let room =
            parse("BEGIN:VEVENT\nUID:r\nDTSTART:20261209T100000Z\nATTENDEE;CUTYPE=ROOM:mailto:room4@contoso.com\nEND:VEVENT\n");
        assert!(room[0].attendees.is_empty(), "rooms are not guests");
    }
}
