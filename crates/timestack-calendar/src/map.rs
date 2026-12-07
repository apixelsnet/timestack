//! Events from files and servers as TimeStack items.

use std::collections::HashMap;

use jiff::civil::Date;
use jiff::tz::TimeZone;
use timestack_core::recur::Rule;
use timestack_core::{CalendarId, Icon, Id, Item, Remote};

use crate::ics::{VEvent, When};

/// Where one event came from on a server.
#[derive(Clone, Debug, Default)]
pub struct Origin {
    /// Its address on the server.
    pub href: String,
    /// Its version on the server.
    pub etag: String,
}

fn guess_icon(title: &str) -> Icon {
    let t = title.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| t.contains(w));
    if has(&["flight", "trip", "travel", "hotel", "airport"]) {
        Icon::Travel
    } else if has(&["lunch", "dinner", "breakfast", "coffee", "brunch"]) {
        Icon::Food
    } else if has(&["gym", "run", "yoga", "workout", "swim", "tennis"]) {
        Icon::Fit
    } else if has(&["call", "zoom", "teams", "meet.google"]) {
        Icon::Call
    } else if has(&["doctor", "dentist", "clinic", "therapy"]) {
        Icon::Health
    } else if has(&["birthday", "anniversary", "holiday"]) {
        Icon::Star
    } else {
        Icon::Meet
    }
}

fn base_item(ev: &VEvent, id: String, cal: &CalendarId, tz: &TimeZone) -> Option<Item> {
    let start = ev.start.as_ref()?;
    let (date, start_min) = start.local(tz);
    let mut it =
        Item::new(Id::from_string(id), if ev.summary.is_empty() { "(No title)" } else { ev.summary.as_str() }, cal.clone(), date);
    it.icon = guess_icon(&ev.summary);
    it.location.clone_from(&ev.location);
    it.notes = ev.description.chars().take(4000).collect();
    it.meeting = timestack_core::meeting::checked(&ev.url).unwrap_or_default();
    it.guests = ev.attendees.iter().filter(|g| g.address != ev.organizer).cloned().collect();
    it.organizer.clone_from(&ev.organizer);
    match start_min {
        Some(s) => {
            let minutes = match (&ev.end, ev.duration) {
                (Some(end), _) => {
                    let (ed, em) = end.local(tz);
                    let days = (ed - date).get_days();
                    i64::from(days) * 1440 + i64::from(em.unwrap_or(0)) - i64::from(s)
                }
                (None, Some(d)) => d,
                (None, None) => 0,
            };
            let end = (i64::from(s) + minutes.max(0)).min(1440);
            it.start = Some(s);
            it.end = Some(u16::try_from(end).unwrap_or(1440).max(s));
        }
        None => {
            let last = match (&ev.end, ev.duration) {
                (Some(When::Date(e)), _) => e.saturating_sub(jiff::Span::new().days(1)),
                (None, Some(d)) if d > 1440 => date.saturating_add(jiff::Span::new().days(d / 1440 - 1)),
                _ => date,
            };
            if last > date {
                it.end_date = Some(last);
            }
        }
    }
    Some(it)
}

/// A short, stable ID for an event of a calendar.
#[must_use]
pub fn item_id(cal: &CalendarId, uid: &str) -> String {
    // FNV-1a, so the ID stays short whatever the UID looks like.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in uid.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{}~{h:016x}", cal.as_str())
}

/// The items for events of one calendar between two days: repeating events
/// become one item per time, changed times replace theirs, cancelled events
/// and removed times are left out. `origins` gives each UID's server place.
#[must_use]
pub fn to_items(
    events: &[VEvent],
    cal: &CalendarId,
    tz: &TimeZone,
    from: Date,
    to: Date,
    origins: &HashMap<String, Origin>,
) -> Vec<Item> {
    let mut changed: HashMap<(String, Date), &VEvent> = HashMap::new();
    for ev in events.iter().filter(|e| e.recurrence_id.is_some()) {
        if let Some(rid) = &ev.recurrence_id {
            changed.insert((ev.uid.clone(), rid.local(tz).0), ev);
        }
    }
    let mut out = Vec::new();
    for ev in events.iter().filter(|e| e.recurrence_id.is_none() && !e.cancelled) {
        let origin = origins.get(&ev.uid).cloned().unwrap_or_default();
        let remote = |recurring: bool| Remote {
            uid: ev.uid.clone(),
            href: origin.href.clone(),
            etag: origin.etag.clone(),
            recurring,
            series: String::new(),
        };
        let id = item_id(cal, &ev.uid);
        let Some(rule) = ev.rrule.as_deref().and_then(|r| Rule::parse(r).ok()) else {
            if let Some(mut it) = base_item(ev, id, cal, tz)
                && it.date <= to
                && it.end_date.unwrap_or(it.date) >= from
            {
                it.remote = Some(remote(false));
                out.push(it);
            }
            continue;
        };
        let Some(first) = base_item(ev, id.clone(), cal, tz) else { continue };
        let skip: Vec<Date> = ev.exdates.iter().map(|x| x.local(tz).0).collect();
        for day in rule.days(first.date, from, to, &skip, 2000) {
            let instance_id = format!("{id}@{day}");
            let it = match changed.get(&(ev.uid.clone(), day)) {
                Some(c) if c.cancelled => continue,
                Some(c) => base_item(c, instance_id, cal, tz),
                None => {
                    let mut it = first.clone();
                    it.id = Id::from_string(instance_id);
                    let len = it.end_date.map(|e| (e - it.date).get_days());
                    it.date = day;
                    it.end_date = len.map(|n| day.saturating_add(jiff::Span::new().days(i64::from(n))));
                    Some(it)
                }
            };
            if let Some(mut it) = it {
                it.remote = Some(remote(true));
                out.push(it);
            }
        }
    }
    out
}

/// Events of an imported file as items of the local calendar: repeating
/// events stay one repeating item. IDs come from the UID, so importing the
/// same file again changes the items instead of adding copies.
#[must_use]
pub fn to_local_items(events: &[VEvent], cal: &CalendarId, tz: &TimeZone) -> Vec<Item> {
    events
        .iter()
        .filter(|e| e.recurrence_id.is_none() && !e.cancelled)
        .filter_map(|ev| {
            let mut it = base_item(ev, item_id(cal, &ev.uid), cal, tz)?;
            if let Some(r) = ev.rrule.as_deref().filter(|r| Rule::parse(r).is_ok()) {
                it.repeat = Some(r.trim_start_matches("RRULE:").to_owned());
                it.skip = ev.exdates.iter().map(|x| x.local(tz).0).collect();
            }
            it.remote = Some(Remote {
                uid: ev.uid.clone(),
                href: String::new(),
                etag: String::new(),
                recurring: false,
                series: String::new(),
            });
            Some(it)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;
    use crate::ics::parse;

    const FILE: &str = "BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:w\nDTSTART:20261123T090000\nDTEND:20261123T093000\nRRULE:FREQ=DAILY;COUNT=5\nEXDATE:20261125T090000\nSUMMARY:Standup\nEND:VEVENT\nBEGIN:VEVENT\nUID:w\nRECURRENCE-ID:20261126T090000\nDTSTART:20261126T100000\nDTEND:20261126T103000\nSUMMARY:Standup (late)\nEND:VEVENT\nBEGIN:VEVENT\nUID:trip\nDTSTART;VALUE=DATE:20261203\nDTEND;VALUE=DATE:20261210\nSUMMARY:Tokyo flight\nEND:VEVENT\nBEGIN:VEVENT\nUID:gone\nDTSTART:20261124T120000\nSTATUS:CANCELLED\nSUMMARY:Lunch\nEND:VEVENT\nEND:VCALENDAR\n";

    #[test]
    fn repeating_changed_cancelled_and_multi_day() {
        let cal = CalendarId::new("acct:main");
        let items = to_items(&parse(FILE), &cal, &TimeZone::UTC, date(2026, 11, 1), date(2026, 12, 31), &HashMap::new());
        let standups: Vec<(Date, Option<u16>, &str)> =
            items.iter().filter(|i| i.title.starts_with("Standup")).map(|i| (i.date, i.start, i.title.as_str())).collect();
        assert_eq!(
            standups,
            [
                (date(2026, 11, 23), Some(540), "Standup"),
                (date(2026, 11, 24), Some(540), "Standup"),
                (date(2026, 11, 26), Some(600), "Standup (late)"),
                (date(2026, 11, 27), Some(540), "Standup"),
            ],
            "five times, one removed, one moved"
        );
        let trip = items.iter().find(|i| i.title == "Tokyo flight").unwrap();
        assert_eq!(
            (trip.date, trip.end_date, trip.icon),
            (date(2026, 12, 3), Some(date(2026, 12, 9)), Icon::Travel),
            "a week, travel icon"
        );
        assert!(!items.iter().any(|i| i.title == "Lunch"), "cancelled left out");
        assert!(items.iter().all(|i| i.remote.is_some()), "remote kept");
    }

    #[test]
    fn imports_keep_repeat_and_stable_ids() {
        let cal = CalendarId::local();
        let a = to_local_items(&parse(FILE), &cal, &TimeZone::UTC);
        let b = to_local_items(&parse(FILE), &cal, &TimeZone::UTC);
        assert_eq!(a.len(), 2, "series and trip");
        assert_eq!(a[0].repeat.as_deref(), Some("FREQ=DAILY;COUNT=5"), "repeat kept");
        assert_eq!(a[0].skip, [date(2026, 11, 25)], "removed day kept");
        assert_eq!(a[0].id, b[0].id, "same ID each import");
    }
}
