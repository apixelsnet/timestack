//! Reminders, the morning digest and the tray agenda, checked every 20
//! seconds by the app. Reminded times are kept in the database for the day,
//! so a restart does not repeat them; times missed while the PC slept are
//! shown for 10 minutes after.
//!
//! Feature doc: docs/features/26-reminders.md

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Mutex;
use std::time::Duration;

use jiff::civil::Date;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::{AppHandle, Emitter, Manager};
use timestack_core::reminders::{self, Away};
use timestack_core::settings::AgentSettings;
use timestack_core::sounds::Event;
use timestack_core::{Habit, Id, Item, ItemKind, now_ms};

use crate::app::AppState;
use crate::lang;
use crate::notices::{self, Notice};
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

/// Starts the loop.
pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            tick(&app);
            tokio::time::sleep(Duration::from_secs(20)).await;
        }
    });
}

/// Shows the reminder of one item.
fn remind(app: &AppHandle, item: &Item, away: Away) {
    let key = reminders::key(item);
    let words = if reminders::by_day(item, away) {
        day_words(away.days)
    } else if item.travel_minutes() > 0 {
        leave_words(away.minutes)
    } else {
        when_words(away.minutes)
    };
    let when = item.start.zip(item.end).map(|(s, e)| format!("{}–{}", hhmm(s), hhmm(e)));
    let place = Some(item.location.clone()).filter(|l| !l.is_empty());
    let line = [Some(words), when, place].into_iter().flatten().collect::<Vec<_>>().join(" · ");
    let snooze = format!("timestack://snooze/{key}");
    let join = item.join_link();
    let (join_label, snooze_label) = (lang::t("Join"), lang::t("Snooze 10 minutes"));
    let mut actions: Vec<(&str, &str)> = Vec::new();
    if let Some(j) = &join {
        actions.push((join_label.as_str(), j.as_str()));
    }
    actions.push((snooze_label.as_str(), snooze.as_str()));
    let open = format!("timestack://open/{}", item.series.as_ref().unwrap_or(&item.id));
    notices::show(app, &Notice { event: Event::Reminder, title: &item.title, line: &line, open: &open, actions: &actions });
}

/// Asks whether a habit's session that has just ended was done.
fn ask_check_in(app: &AppHandle, item: &Item, habit: &Habit) {
    let ended = item.end.map(hhmm).unwrap_or_default();
    let line = lang::tv("The session ended at {time}. Did you do it?", &[("time", &ended)]);
    let done = format!("timestack://habit/{}/{}", habit.id, item.date);
    let done_label = lang::t("Done");
    let actions = [(done_label.as_str(), done.as_str())];
    notices::show(
        app,
        &Notice { event: Event::Reminder, title: &habit.title, line: &line, open: "timestack://today", actions: &actions },
    );
}

/// Logs a habit as done on a day, from the Done button of its question, and
/// ticks that day's sessions of it. `rest` is `<habit id>/<yyyy-mm-dd>`.
pub fn log_habit(app: &AppHandle, rest: &str) {
    let Some((id, day)) = rest.split_once('/') else { return };
    let Ok(day) = day.parse::<Date>() else { return };
    let id = Id::from_string(id);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let ticked = with_store(&app, |st| {
            let Some(mut habit) = st.habits()?.into_iter().find(|h| h.id == id) else { return Ok(Vec::new()) };
            if !habit.done.contains(&day) {
                habit.done.push(day);
                st.put_habit(&habit)?;
            }
            let mut saved = Vec::new();
            for mut it in st.items_between(day, day)? {
                if it.habit.as_ref() == Some(&id) && it.kind == ItemKind::Event && it.series.is_none() && !it.done {
                    it.done = true;
                    saved.push(st.put_item(&it)?);
                }
            }
            Ok(saved)
        });
        match ticked {
            Ok(items) => {
                for it in &items {
                    if let Err(e) = crate::sync::push_scoped(&app, it, timestack_core::Scope::One, Some(it)).await {
                        tracing::warn!("habit session: {e}");
                    }
                }
                tracing::info!("habit logged from a notification");
                let _ = app.emit("data-changed", ());
            }
            Err(e) => tracing::warn!("habit: {e}"),
        }
    });
}

/// Tells that a newer TimeStack is available (Updates: Ask before installing).
pub fn notify_update(app: &AppHandle, version: &str) {
    let notice = Notice {
        event: Event::Update,
        title: &lang::tv("TimeStack {version} is available", &[("version", version)]),
        line: &lang::t("See what's new and install it from TimeStack."),
        open: "timestack://update",
        actions: &[],
    };
    notices::show(app, &notice);
}

/// Shows a sample reminder.
pub fn test(app: &AppHandle) {
    let line = format!("{} · 14:00–15:00 · Room 4", when_words(10));
    let snooze = lang::t("Snooze 10 minutes");
    let notice = Notice {
        event: Event::Reminder,
        title: &lang::t("Design review"),
        line: &line,
        open: "timestack://open/",
        actions: &[(snooze.as_str(), "timestack://snooze/test")],
    };
    notices::show(app, &notice);
}

fn tick(app: &AppHandle) {
    let s: AgentSettings = app.state::<AppState>().agent_settings();
    let now = jiff::ZonedDateTime::now();
    let today = now.date();
    let minute = u16::try_from(i32::from(now.hour()) * 60 + i32::from(now.minute())).unwrap_or(0);
    let last = today.saturating_add(jiff::Span::new().days(i64::from(reminders::AHEAD_DAYS)));
    // What was reminded about is kept under the day it is on, which can be a later one.
    let Ok((items, ahead, mut fired)) = with_store(app, |st| {
        let ahead = st.items_between(today, last)?;
        let mut fired: BTreeMap<Date, HashSet<String>> = BTreeMap::new();
        for day in std::iter::once(today).chain(ahead.iter().map(|i| i.date).filter(|d| *d > today)) {
            if let Entry::Vacant(slot) = fired.entry(day) {
                let kept = st.meta(&reminded_key(day))?;
                slot.insert(kept.map(|v| v.split('\n').map(str::to_owned).collect()).unwrap_or_default());
            }
        }
        Ok((st.items_between(today, today)?, ahead, fired))
    }) else {
        return;
    };
    update_tray(app, &items, minute);
    crate::widget::update(&items, today, minute);
    let quiet = s.quiet && reminders::in_quiet(minute, s.quiet_from, s.quiet_to);
    crate::people::check(app, quiet);
    let mut newly: Vec<(Date, String)> = Vec::new();
    let was = |day: Date, key: &str| fired.get(&day).is_some_and(|keys| keys.contains(key));
    for d in reminders::due(&ahead, today, minute, s.remind.then_some(s.lead), |it| was(it.date, &reminders::key(it))) {
        let it = &ahead[d.index];
        let is_call = it.join_link().is_some();
        // In quiet hours only a call that is starting comes through.
        if quiet && !(is_call && d.away.minutes <= 1) {
            continue;
        }
        remind(app, it, d.away);
        newly.push((it.date, reminders::key(it)));
    }
    if s.remind && !quiet {
        let habits = with_store(app, |st| st.habits()).unwrap_or_default();
        for c in reminders::check_ins(&items, &habits, today, minute, |k| was(today, k)) {
            ask_check_in(app, &items[c.item], &habits[c.habit]);
            newly.push((today, reminders::check_in_key(&items[c.item])));
        }
    }
    for key in snoozed_due() {
        if let Some(it) = ahead.iter().find(|i| reminders::key(i) == key) {
            remind(app, it, reminders::away(it, today, minute));
        }
    }
    let digest_key = format!("digest:{today}");
    if s.digest && minute >= s.digest_at && minute < s.digest_at + 60 && !quiet {
        let sent = with_store(app, |st| st.meta(&digest_key)).ok().flatten().is_some();
        if !sent {
            if let Some((title, line)) = digest_words(&items, today) {
                let open = "timestack://today";
                notices::show(app, &Notice { event: Event::Digest, title: &title, line: &line, open, actions: &[] });
            }
            let _ = with_store(app, |st| st.set_meta(&digest_key, Some("1")));
        }
    }
    if !newly.is_empty() {
        tracing::info!(count = newly.len(), "reminders shown");
        let days: HashSet<Date> = newly.iter().map(|(day, _)| *day).collect();
        for (day, key) in newly {
            fired.entry(day).or_default().insert(key);
        }
        let _ = with_store(app, |st| {
            for (day, keys) in fired.iter().filter(|(day, _)| days.contains(day)) {
                let all: Vec<&str> = keys.iter().map(String::as_str).collect();
                st.set_meta(&reminded_key(*day), Some(&all.join("\n")))?;
            }
            Ok(())
        });
    }
}

/// Where the items of a day that were reminded about are kept.
fn reminded_key(day: Date) -> String {
    format!("reminded:{day}")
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
            menu.append(&MenuItem::with_id(app, "agenda-none", lang::t("Nothing more today"), false, None::<&str>)?)?;
        }
        for (i, line) in next.iter().enumerate() {
            menu.append(&MenuItem::with_id(app, format!("agenda-{i}"), line, false, None::<&str>)?)?;
        }
        menu.append(&PredefinedMenuItem::separator(app)?)?;
        menu.append(&MenuItem::with_id(app, "open", lang::t("Open TimeStack"), true, None::<&str>)?)?;
        menu.append(&MenuItem::with_id(app, "today", lang::t("Today"), true, None::<&str>)?)?;
        menu.append(&MenuItem::with_id(app, "new", lang::t("New event…"), true, None::<&str>)?)?;
        menu.append(&PredefinedMenuItem::separator(app)?)?;
        menu.append(&MenuItem::with_id(app, "quit", lang::t("Quit TimeStack"), true, None::<&str>)?)?;
        Ok(menu)
    };
    if let Ok(menu) = build() {
        let _ = tray.set_menu(Some(menu));
        let tip = next.first().map_or_else(|| "TimeStack".to_owned(), |n| lang::tv("TimeStack · next: {event}", &[("event", n)]));
        let _ = tray.set_tooltip(Some(tip));
    }
}

/// "Today", "Tomorrow", "In 3 days", in the language shown.
fn day_words(days: i32) -> String {
    match days {
        ..=0 => lang::t("Today"),
        1 => lang::t("Tomorrow"),
        n => lang::tn(i64::from(n), "In {n} day", "In {n} days", &[]),
    }
}

/// The whole hours of a longer time, to say those: from an hour and a half.
const fn hours(minutes: i32) -> Option<i32> {
    if minutes == 60 || minutes > 90 { Some((minutes + 30) / 60) } else { None }
}

/// "In 10 minutes", "In 2 hours", "Now", "Started 4 minutes ago", in the language shown.
fn when_words(minutes: i32) -> String {
    if let Some(h) = hours(minutes) {
        return lang::tn(i64::from(h), "In {n} hour", "In {n} hours", &[]);
    }
    match minutes {
        0 => lang::t("Now"),
        m if m > 0 => lang::tn(i64::from(m), "In {n} minute", "In {n} minutes", &[]),
        m => lang::tn(-i64::from(m), "Started {n} minute ago", "Started {n} minutes ago", &[]),
    }
}

/// "Leave in 10 minutes", "Leave now", "Time to leave: 4 minutes ago", in the language shown.
fn leave_words(minutes: i32) -> String {
    if let Some(h) = hours(minutes) {
        return lang::tn(i64::from(h), "Leave in {n} hour", "Leave in {n} hours", &[]);
    }
    match minutes {
        0 => lang::t("Leave now"),
        m if m > 0 => lang::tn(i64::from(m), "Leave in {n} minute", "Leave in {n} minutes", &[]),
        m => lang::tn(-i64::from(m), "Time to leave: {n} minute ago", "Time to leave: {n} minutes ago", &[]),
    }
}

/// The morning digest's title and line, in the language shown.
fn digest_words(items: &[Item], today: Date) -> Option<(String, String)> {
    let d = reminders::day_digest(items, today)?;
    let events = if d.events == 0 {
        lang::t("No events")
    } else {
        lang::tn(i64::try_from(d.events).unwrap_or(i64::MAX), "{n} event", "{n} events", &[])
    };
    let title = if d.tasks == 0 {
        lang::tv("Today: {events}", &[("events", &events)])
    } else {
        let tasks = lang::tn(i64::try_from(d.tasks).unwrap_or(i64::MAX), "{n} task", "{n} tasks", &[]);
        lang::tv("Today: {events}, {tasks}", &[("events", &events), ("tasks", &tasks)])
    };
    let line =
        d.first.map(|(at, name)| lang::tv("First: {time} {title}", &[("time", &hhmm(at)), ("title", &name)])).unwrap_or_default();
    Some((title, line))
}
