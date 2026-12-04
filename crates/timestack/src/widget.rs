//! The Windows Widgets card of the Microsoft Store copy: what is next today,
//! as the tray menu shows it, with Today and New event buttons. The card is
//! served by `timestack_win::widgets`; a copy from GitHub has none.
//!
//! Feature doc: docs/features/28-taskbar-and-widgets.md

#[cfg(windows)]
use std::sync::{Arc, Mutex};

use tauri::AppHandle;
use timestack_core::Item;

/// What the card shows: the day and the items still to come today.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Card {
    day: String,
    next: Vec<(String, String)>,
}

#[cfg(windows)]
static CARD: Mutex<Option<Card>> = Mutex::new(None);

/// The Adaptive Card the board fills in with [`data`].
#[cfg(windows)]
const TEMPLATE: &str = r#"{
  "type": "AdaptiveCard",
  "$schema": "http://adaptivecards.io/schemas/adaptive-card.json",
  "version": "1.5",
  "body": [
    { "type": "TextBlock", "text": "${day}", "weight": "Bolder", "size": "Medium", "wrap": true },
    { "type": "TextBlock", "text": "${summary}", "isSubtle": true, "spacing": "None", "wrap": true },
    {
      "type": "ColumnSet",
      "$data": "${items}",
      "spacing": "Small",
      "columns": [
        { "type": "Column", "width": "auto", "items": [{ "type": "TextBlock", "text": "${time}", "isSubtle": true }] },
        { "type": "Column", "width": "stretch", "items": [{ "type": "TextBlock", "text": "${title}", "maxLines": 1 }] }
      ]
    }
  ],
  "actions": [
    { "type": "Action.Execute", "title": "Today", "verb": "today" },
    { "type": "Action.Execute", "title": "New event", "verb": "new" }
  ]
}"#;

/// How many items a card of each size lists.
#[cfg(windows)]
const fn shown(size: timestack_win::widgets::Size) -> usize {
    match size {
        timestack_win::widgets::Size::Small => 2,
        timestack_win::widgets::Size::Medium => 4,
        timestack_win::widgets::Size::Large => 8,
    }
}

#[cfg(any(windows, test))]
fn data(card: &Card, count: usize) -> String {
    let summary = match card.next.len() {
        0 => "Nothing more today".to_owned(),
        1 => "1 left today".to_owned(),
        n => format!("{n} left today"),
    };
    let items: Vec<serde_json::Value> =
        card.next.iter().take(count).map(|(time, title)| serde_json::json!({ "time": time, "title": title })).collect();
    serde_json::json!({ "day": card.day, "summary": summary, "items": items }).to_string()
}

#[cfg(windows)]
struct Today(AppHandle);

#[cfg(windows)]
impl timestack_win::widgets::Source for Today {
    fn template(&self) -> String {
        TEMPLATE.to_owned()
    }

    fn data(&self, size: timestack_win::widgets::Size) -> String {
        let card = CARD.lock().ok().and_then(|c| c.clone()).unwrap_or_default();
        data(&card, shown(size))
    }

    fn action(&self, verb: &str) {
        let command = match verb {
            "today" => "today",
            "new" => "quick",
            _ => return,
        };
        let app = self.0.clone();
        let _ = self.0.run_on_main_thread(move || crate::app::show_window(&app, Some(command)));
    }
}

/// Serves the card when TimeStack runs from its package.
pub fn start(app: &AppHandle) {
    #[cfg(windows)]
    if let Err(e) = timestack_win::widgets::serve(Arc::new(Today(app.clone()))) {
        tracing::warn!("widgets: {e}");
    }
    #[cfg(not(windows))]
    let _ = app;
}

/// Brings the card up to date with today's items at `minute` (from the
/// reminder loop); the board is told only when what it shows changed.
pub fn update(items: &[Item], day: jiff::civil::Date, minute: u16) {
    let next = items
        .iter()
        .filter(|i| i.start.zip(i.end).is_some_and(|(_, e)| e > minute) && !i.done)
        .take(8)
        .map(|i| (crate::quick::hhmm(i.start.unwrap_or(0)), i.title.clone()))
        .collect();
    let card = Card { day: day.strftime("%A, %B %-d").to_string(), next };
    #[cfg(windows)]
    {
        let Ok(mut now) = CARD.lock() else { return };
        if now.as_ref() == Some(&card) {
            return;
        }
        *now = Some(card);
        drop(now);
        timestack_win::widgets::refresh();
    }
    #[cfg(not(windows))]
    let _ = card;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_lists_what_fits_and_counts_all() {
        let card = Card {
            day: "Friday, December 4".into(),
            next: vec![("14:00".into(), "Design review".into()), ("16:00".into(), "Sprint planning".into())],
        };
        let v: serde_json::Value = serde_json::from_str(&data(&card, 1)).unwrap();
        assert_eq!(v["summary"], "2 left today", "every item counts");
        assert_eq!(v["items"].as_array().map(Vec::len), Some(1), "as many as the size lists");
        assert_eq!(v["items"][0]["title"], "Design review", "the first one");
        let empty: serde_json::Value = serde_json::from_str(&data(&Card::default(), 4)).unwrap();
        assert_eq!(empty["summary"], "Nothing more today", "an empty day");
    }
}
