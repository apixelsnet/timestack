//! Dates in mail: invitations (text/calendar), reservations (schema.org
//! JSON-LD in the HTML) and bills with a due date.
//!
//! Feature doc: docs/features/17-mail-and-calendar.md

use jiff::civil::Date;
use jiff::tz::TimeZone;
use timestack_calendar::ics;
use timestack_core::mail::Suggestion;

use crate::parse::Parsed;

const MONTHS: [&str; 12] =
    ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];

fn invite(p: &Parsed, tz: &TimeZone) -> Option<Suggestion> {
    let cal = p.calendar.as_deref()?;
    if !cal.to_uppercase().contains("METHOD:REQUEST") {
        return None;
    }
    let ev = ics::parse(cal).into_iter().next()?;
    let (date, start) = ev.start.as_ref()?.local(tz);
    let end = ev
        .end
        .as_ref()
        .map(|e| e.local(tz).1)
        .unwrap_or(None)
        .or_else(|| ev.duration.and_then(|d| start.map(|s| s.saturating_add(u16::try_from(d).unwrap_or(0)))));
    let organizer = cal
        .lines()
        .find(|l| l.to_uppercase().starts_with("ORGANIZER"))
        .and_then(|l| l.to_lowercase().split("mailto:").nth(1).map(|a| a.trim().to_owned()))
        .unwrap_or_else(|| p.from.address.clone());
    Some(Suggestion {
        kind: "invite".into(),
        title: ev.summary,
        date: date.to_string(),
        start,
        end,
        location: ev.location,
        uid: ev.uid,
        organizer,
    })
}

fn json_value<'a>(v: &'a serde_json::Value, path: &[&str]) -> Option<&'a serde_json::Value> {
    path.iter().try_fold(v, |v, k| v.get(k))
}

fn reservation(p: &Parsed, tz: &TimeZone) -> Option<Suggestion> {
    let html = p.html.as_str();
    let mut rest = html;
    while let Some(i) = rest.find("application/ld+json") {
        let after = &rest[i..];
        let start = after.find('>')? + 1;
        let end = after[start..].find("</script>")? + start;
        let block = &after[start..end];
        rest = &after[end..];
        let Ok(v) = serde_json::from_str::<serde_json::Value>(block.trim()) else { continue };
        let items = if let Some(a) = v.as_array() { a.clone() } else { vec![v] };
        for it in items {
            let kind = it.get("@type").and_then(|t| t.as_str()).unwrap_or_default();
            let (title, when, place) = match kind {
                "FlightReservation" => {
                    let f = it.get("reservationFor")?;
                    let to = json_value(f, &["arrivalAirport", "name"])
                        .or_else(|| json_value(f, &["arrivalAirport", "iataCode"]))
                        .and_then(|x| x.as_str())
                        .unwrap_or("");
                    let num = format!(
                        "{}{}",
                        json_value(f, &["airline", "iataCode"]).and_then(|x| x.as_str()).unwrap_or(""),
                        f.get("flightNumber").and_then(|x| x.as_str()).unwrap_or("")
                    );
                    (
                        format!("Flight {num} to {to}").replace("  ", " "),
                        f.get("departureTime"),
                        json_value(f, &["departureAirport", "name"]),
                    )
                }
                "LodgingReservation" => (
                    format!(
                        "Stay at {}",
                        json_value(&it, &["reservationFor", "name"]).and_then(|x| x.as_str()).unwrap_or("hotel")
                    ),
                    it.get("checkinTime").or_else(|| it.get("checkinDate")),
                    json_value(&it, &["reservationFor", "address", "streetAddress"]),
                ),
                "EventReservation" | "FoodEstablishmentReservation" => (
                    json_value(&it, &["reservationFor", "name"]).and_then(|x| x.as_str()).unwrap_or("Reservation").to_owned(),
                    it.get("startTime").or_else(|| json_value(&it, &["reservationFor", "startDate"])),
                    json_value(&it, &["reservationFor", "location", "name"]),
                ),
                _ => continue,
            };
            let when = when.and_then(|w| w.as_str())?;
            let (date, start) = if let Ok(ts) = when.parse::<jiff::Timestamp>() {
                let dt = tz.to_datetime(ts);
                (dt.date(), u16::try_from(i32::from(dt.hour()) * 60 + i32::from(dt.minute())).ok())
            } else {
                (when.get(..10)?.parse::<Date>().ok()?, None)
            };
            return Some(Suggestion {
                kind: "reservation".into(),
                title,
                date: date.to_string(),
                start,
                end: start.map(|s| s.saturating_add(60).min(1440)),
                location: place.and_then(|x| x.as_str()).unwrap_or_default().to_owned(),
                uid: String::new(),
                organizer: String::new(),
            });
        }
    }
    None
}

/// "due on December 3", "due by Dec 3, 2026", "payment due 2026-12-03".
fn due(p: &Parsed, today: Date) -> Option<Suggestion> {
    let text = format!("{} {}", p.subject, p.text).to_lowercase();
    let i = text.find("due ")?;
    let after = &text[i + 4..];
    let after = after.trim_start_matches("on ").trim_start_matches("by ").trim_start_matches("date ").trim_start_matches(": ");
    let date = if let Some(iso) = after.get(..10).and_then(|s| s.parse::<Date>().ok()) {
        iso
    } else {
        let mut words = after.split(|c: char| c.is_whitespace() || c == ',').filter(|w| !w.is_empty());
        let m = words.next()?;
        let month = MONTHS.iter().position(|full| full.starts_with(m.trim_end_matches('.')) && m.len() >= 3)?;
        let day: i8 = words.next()?.trim_end_matches(|c: char| c.is_alphabetic() || c == '.').parse().ok()?;
        let month = i8::try_from(month + 1).ok()?;
        let this = Date::new(today.year(), month, day).ok()?;
        if this >= today { this } else { Date::new(today.year() + 1, month, day).ok()? }
    };
    let what = if p.subject.is_empty() { "Payment due".to_owned() } else { p.subject.clone() };
    Some(Suggestion {
        kind: "due".into(),
        title: what,
        date: date.to_string(),
        start: None,
        end: None,
        location: String::new(),
        uid: String::new(),
        organizer: String::new(),
    })
}

/// The first thing in a message that belongs on the calendar or task list.
#[must_use]
pub fn suggest(p: &Parsed, tz: &TimeZone, today: Date) -> Option<Suggestion> {
    invite(p, tz).or_else(|| reservation(p, tz)).or_else(|| due(p, today))
}

/// An answer to an invitation (iTIP REPLY) for its organizer.
#[must_use]
pub fn invite_reply(s: &Suggestion, me: &str, answer: &str) -> String {
    let partstat = match answer {
        "yes" => "ACCEPTED",
        "maybe" => "TENTATIVE",
        _ => "DECLINED",
    };
    let stamp = jiff::Timestamp::now().strftime("%Y%m%dT%H%M%SZ").to_string();
    format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//TimeStack//TimeStack//EN\r\nMETHOD:REPLY\r\nBEGIN:VEVENT\r\nUID:{}\r\nDTSTAMP:{stamp}\r\nORGANIZER:mailto:{}\r\nATTENDEE;PARTSTAT={partstat}:mailto:{me}\r\nSUMMARY:{}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
        s.uid, s.organizer, s.title
    )
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn invitations_reservations_and_due_dates() {
        let tz = TimeZone::UTC;
        let today = date(2026, 11, 24);
        let inv = Parsed { calendar: Some("BEGIN:VCALENDAR\nMETHOD:REQUEST\nBEGIN:VEVENT\nUID:u1\nORGANIZER;CN=Kim:mailto:kim@x.com\nDTSTART:20261201T150000Z\nDTEND:20261201T160000Z\nSUMMARY:Roadmap review\nLOCATION:Room 2\nEND:VEVENT\nEND:VCALENDAR\n".into()), ..Parsed::default() };
        let s = suggest(&inv, &tz, today).unwrap();
        assert_eq!(
            (s.kind.as_str(), s.title.as_str(), s.date.as_str(), s.start, s.end),
            ("invite", "Roadmap review", "2026-12-01", Some(900), Some(960)),
            "invite"
        );
        assert_eq!(s.organizer, "kim@x.com", "organizer");
        assert!(invite_reply(&s, "ana@x.com", "yes").contains("PARTSTAT=ACCEPTED"), "reply");

        let flight = Parsed { html: r#"<script type="application/ld+json">{"@type":"FlightReservation","reservationFor":{"flightNumber":"123","airline":{"iataCode":"JL"},"departureTime":"2026-12-03T10:30:00Z","arrivalAirport":{"name":"Tokyo Haneda"},"departureAirport":{"name":"SFO"}}}</script>"#.into(), ..Parsed::default() };
        let s = suggest(&flight, &tz, today).unwrap();
        assert_eq!(
            (s.kind.as_str(), s.title.as_str(), s.date.as_str(), s.start),
            ("reservation", "Flight JL123 to Tokyo Haneda", "2026-12-03", Some(630)),
            "flight"
        );

        let bill = Parsed {
            subject: "Your electricity bill".into(),
            text: "Amount: $40. Payment is due on December 3.".into(),
            ..Parsed::default()
        };
        let s = suggest(&bill, &tz, today).unwrap();
        assert_eq!((s.kind.as_str(), s.date.as_str()), ("due", "2026-12-03"), "due date");
        assert!(suggest(&Parsed { text: "nothing here".into(), ..Parsed::default() }, &tz, today).is_none(), "nothing");
    }
}
