//! Turns quick add words into an item.
//!
//! Feature doc: docs/features/20-event-editing-and-quick-add.md

use timestack_core::quickadd::QuickAdd;
use timestack_core::{CalendarId, Icon, Id, Item, ItemKind, Space, SpaceId};

/// The item quick add makes in the local calendar. A `#name` is matched to a
/// space by ID or name; without one, `fallback` is used.
pub fn item_from(q: &QuickAdd, id: Id, spaces: &[Space], fallback: Option<&SpaceId>) -> Item {
    let named = q.space.as_deref().and_then(|tag| {
        spaces.iter().find(|s| s.id.as_str().eq_ignore_ascii_case(tag) || s.name.eq_ignore_ascii_case(tag)).map(|s| s.id.clone())
    });
    let mut title = q.title.clone();
    if named.is_none()
        && let Some(tag) = &q.space
    {
        // An unknown #word stays part of the title.
        title = format!("{title} #{tag}").trim().to_owned();
    }
    if title.is_empty() {
        title = "New event".to_owned();
    }
    Item {
        id,
        kind: if q.task { ItemKind::Task } else { ItemKind::Event },
        title,
        calendar: CalendarId::local(),
        space: named.or_else(|| fallback.cloned()),
        date: q.date,
        end_date: None,
        start: q.start,
        end: q.end(),
        icon: if q.task { Icon::Task } else { Icon::Meet },
        location: String::new(),
        notes: String::new(),
        tags: Vec::new(),
        done: false,
        estimate: if q.task && q.minutes > 0 { Some(q.minutes) } else { None },
        from_email: false,
        updated: 0,
    }
}

/// "Tue, Nov 24, 12:30–13:30" for messages.
pub fn describe(item: &Item) -> String {
    let day = item.date.strftime("%a, %b %-d").to_string();
    match (item.start, item.end) {
        (Some(s), Some(e)) => format!("{day}, {}–{}", hhmm(s), hhmm(e)),
        (Some(s), None) => format!("{day}, {}", hhmm(s)),
        _ if item.kind == ItemKind::Task => format!("{day}, any time"),
        _ => format!("{day}, all day"),
    }
}

/// Minutes from midnight as `HH:MM`.
pub fn hhmm(minutes: u16) -> String {
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}
