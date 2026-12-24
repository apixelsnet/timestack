//! Turns quick add words into an item.
//!
//! Feature doc: docs/features/20-event-editing-and-quick-add.md

use timestack_core::quickadd::{Context, QuickAdd};
use timestack_core::settings::AgentSettings;
use timestack_core::{CalendarId, Icon, Id, Item, ItemKind, Space, SpaceId};

/// What quick add words are read against: today, and the settings for a new
/// event's length and the order of dates, in the language `lang`.
pub fn context(settings: &AgentSettings, lang: &str) -> Context {
    Context { today: jiff::ZonedDateTime::now().date(), minutes: settings.ev_len, day_first: settings.date_order.day_first(lang) }
}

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
    let mut item = Item::new(id, title, CalendarId::local(), q.date);
    item.kind = if q.task { ItemKind::Task } else { ItemKind::Event };
    item.space = named.or_else(|| fallback.cloned());
    item.start = q.start;
    item.end = q.end();
    item.icon = if q.task { Icon::Task } else { Icon::Meet };
    item.estimate = if q.task && q.minutes > 0 { Some(q.minutes) } else { None };
    item.repeat.clone_from(&q.repeat);
    item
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
