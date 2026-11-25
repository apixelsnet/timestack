//! Reminders, the morning digest and the tray agenda, checked every 20
//! seconds by the app. Reminded times are kept in the database for the day,
//! so a restart does not repeat them; times missed while the PC slept are
//! shown for 10 minutes after.
//!
//! Feature doc: docs/features/26-reminders.md

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::Duration;

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::{AppHandle, Manager};
use timestack_core::reminders::{self, Due};
use timestack_core::settings::AgentSettings;
use timestack_core::{Item, Space, now_ms};

use crate::app::AppState;
use crate::quick::hhmm;
use crate::sync::with_store;

/// Snoozed reminders: key → when to show again (Unix ms).
static SNOOZED: Mutex<Option<HashMap<String, i64>>> = Mutex::new(None);

/// Shows a reminder again in `minutes`.
pub fn snooze(key: &str, minutes: i64) {
    if let Ok(mut s) = SNOOZED.lock() {
        s.get_or_insert_with(HashMap::new).insert(key.to_owned(), now_ms() + minutes * 60_000);
    }
}

fn snoozed_due() -> Vec<String> {
    let Ok(mut s) = SNOOZED.lock() else { return vec![] };
    let map = s.get_or_insert_with(HashMap::new);
    let now = now_ms();
    let due: Vec<String> = map.iter().filter(|(_, at)| **at <= now).map(|(k, _)| k.clone()).collect();
    for k in &due {
        map.remove(k);
    }
    due
}

fn held(spaces: &[Space], item: &Item, weekday: usize, minute: u16) -> bool {
    item.space
        .as_ref()
        .and_then(|id| spaces.iter().find(|s| &s.id == id))
        .is_some_and(|s| s.hold && !s.schedule.is_active(weekday, minute))
}

/// Starts the loop.
pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            tick(&app);
            tokio::time::sleep(Duration::from_secs(20)).await;
        }
    });
}

pub(crate) fn show(app: &AppHandle, xml: String) {
    let _ = app.run_on_main_thread(move || {
        #[cfg(windows)]
        if let Err(e) = timestack_win::toast::show(&xml) {
            tracing::warn!("notification: {e}");
        }
        #[cfg(not(windows))]
        {
            // Elsewhere the "XML" is "title: line" (see `timestack_win_xml`).
            let (title, body) = xml.split_once(": ").unwrap_or((xml.as_str(), ""));
            #[cfg(target_os = "linux")]
            let shown = timestack_linux::notify(title, body);
            #[cfg(target_os = "macos")]
            let shown = timestack_mac::notify(title, body);
            #[cfg(not(any(target_os = "linux", target_os = "macos")))]
            let shown: Result<(), String> = Err(format!("{title}: {body}"));
            if let Err(e) = shown {
                tracing::warn!("notification: {e}");
            }
        }
    });
}

/// A toast for one item.
pub fn item_toast(item: &Item, minutes: i32, sound: bool) -> String {
    let key = reminders::key(item);
    let when = item.start.zip(item.end).map(|(s, e)| format!("{}–{}", hhmm(s), hhmm(e))).unwrap_or_default();
    let place = if item.location.is_empty() { String::new() } else { format!(" · {}", item.location) };
    let line = format!("{} · {when}{place}", reminders::when_words(minutes));
    let snooze = format!("timestack://snooze/{key}");
    let join = reminders::join_link(&format!("{} {}", item.location, item.notes));
    let mut actions: Vec<(&str, &str)> = Vec::new();
    if let Some(j) = &join {
        actions.push(("Join", j.as_str()));
    }
    actions.push(("Snooze 10 minutes", snooze.as_str()));
    let open = format!("timestack://open/{}", item.series.as_ref().unwrap_or(&item.id));
    timestack_win_xml(&item.title, &line, &open, &actions, !sound)
}

#[cfg(windows)]
pub(crate) fn timestack_win_xml(title: &str, line: &str, launch: &str, actions: &[(&str, &str)], silent: bool) -> String {
    timestack_win::toast::xml(title, line, launch, actions, silent)
}

#[cfg(not(windows))]
pub(crate) fn timestack_win_xml(title: &str, line: &str, _launch: &str, _actions: &[(&str, &str)], _silent: bool) -> String {
    format!("{title}: {line}")
}

/// Tells that a newer TimeStack is available (Updates: Ask before installing).
pub fn notify_update(app: &AppHandle, version: &str) {
    let xml = timestack_win_xml(
        &format!("TimeStack {version} is available"),
        "See what's new and install it from TimeStack.",
        "timestack://update",
        &[],
        false,
    );
    show(app, xml);
}

/// Shows a sample reminder.
pub fn test(app: &AppHandle) {
    let s = app.state::<AppState>().agent_settings();
    let xml = timestack_win_xml(
        "Design review",
        "In 10 minutes · 14:00–15:00 · Room 4",
        "timestack://open/",
        &[("Snooze 10 minutes", "timestack://snooze/test")],
        !s.sound,
    );
    show(app, xml);
}

fn tick(app: &AppHandle) {
    let s: AgentSettings = app.state::<AppState>().agent_settings();
    let now = jiff::ZonedDateTime::now();
    let today = now.date();
    let minute = u16::try_from(i32::from(now.hour()) * 60 + i32::from(now.minute())).unwrap_or(0);
    let weekday = usize::try_from(today.weekday().to_sunday_zero_offset()).unwrap_or(0);
    let Ok((items, spaces, fired)) = with_store(app, |st| {
        let items = st.items_between(today, today)?;
        let spaces = st.spaces()?;
        let fired: HashSet<String> =
            st.meta(&format!("reminded:{today}"))?.map(|v| v.split('\n').map(str::to_owned).collect()).unwrap_or_default();
        Ok((items, spaces, fired))
    }) else {
        return;
    };
    update_tray(app, &items, minute);
    let quiet = s.quiet && reminders::in_quiet(minute, s.quiet_from, s.quiet_to);
    let mut newly: Vec<String> = Vec::new();
    if s.remind {
        let due: Vec<Due> =
            reminders::due(&items, today, minute, s.lead, |k| fired.contains(k), |it| held(&spaces, it, weekday, minute));
        for d in due {
            let it = &items[d.index];
            let is_call = reminders::join_link(&format!("{} {}", it.location, it.notes)).is_some();
            // In quiet hours only a call that is starting comes through.
            if quiet && !(is_call && d.minutes <= 1) {
                continue;
            }
            show(app, item_toast(it, d.minutes, s.sound));
            newly.push(reminders::key(it));
        }
    }
    for key in snoozed_due() {
        if let Some(it) = items.iter().find(|i| reminders::key(i) == key) {
            let minutes = i32::from(it.start.unwrap_or(minute)) - i32::from(minute);
            show(app, item_toast(it, minutes, s.sound));
        }
    }
    let digest_key = format!("digest:{today}");
    if s.digest && minute >= s.digest_at && minute < s.digest_at + 60 && !quiet {
        let sent = with_store(app, |st| st.meta(&digest_key)).ok().flatten().is_some();
        if !sent {
            if let Some((title, line)) = reminders::digest(&items, today, hhmm) {
                show(app, timestack_win_xml(&title, &line, "timestack://today", &[], !s.sound));
            }
            let _ = with_store(app, |st| st.set_meta(&digest_key, Some("1")));
        }
    }
    if !newly.is_empty() {
        tracing::info!(count = newly.len(), "reminders shown");
        let mut all: Vec<String> = fired.into_iter().collect();
        all.extend(newly);
        let _ = with_store(app, |st| st.set_meta(&format!("reminded:{today}"), Some(&all.join("\n"))));
    }
}

/// Shows the next three items of the day at the top of the tray menu.
fn update_tray(app: &AppHandle, items: &[Item], minute: u16) {
    let next: Vec<String> = items
        .iter()
        .filter(|i| i.start.zip(i.end).is_some_and(|(_, e)| e > minute) && !i.done)
        .take(3)
        .map(|i| format!("{}  {}", hhmm(i.start.unwrap_or(0)), i.title))
        .collect();
    let Some(tray) = app.tray_by_id("main") else { return };
    let build = || -> tauri::Result<Menu<tauri::Wry>> {
        let menu = Menu::new(app)?;
        if next.is_empty() {
            menu.append(&MenuItem::with_id(app, "agenda-none", "Nothing more today", false, None::<&str>)?)?;
        }
        for (i, line) in next.iter().enumerate() {
            menu.append(&MenuItem::with_id(app, format!("agenda-{i}"), line, false, None::<&str>)?)?;
        }
        menu.append(&PredefinedMenuItem::separator(app)?)?;
        menu.append(&MenuItem::with_id(app, "open", "Open TimeStack", true, None::<&str>)?)?;
        menu.append(&MenuItem::with_id(app, "today", "Today", true, None::<&str>)?)?;
        menu.append(&MenuItem::with_id(app, "new", "New event…", true, None::<&str>)?)?;
        menu.append(&PredefinedMenuItem::separator(app)?)?;
        menu.append(&MenuItem::with_id(app, "quit", "Quit TimeStack", true, None::<&str>)?)?;
        Ok(menu)
    };
    if let Ok(menu) = build() {
        let _ = tray.set_menu(Some(menu));
        let tip = next.first().map_or_else(|| "TimeStack".to_owned(), |n| format!("TimeStack · next: {n}"));
        let _ = tray.set_tooltip(Some(tip));
    }
}
