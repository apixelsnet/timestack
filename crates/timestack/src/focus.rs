//! The focus timer that is running: kept in the database with the time it
//! ends, so it goes on with the window closed, and ends on time however the
//! window's own clock is slowed while it is hidden. When it ends, its minutes
//! are recorded and the person is told. A break after it runs the same way
//! and is not recorded. Both show on the taskbar icon.
//!
//! Feature docs: docs/features/22-focus-timer.md, docs/features/28-taskbar-and-widgets.md

use std::sync::LazyLock;
use std::time::Duration;

use tauri::window::{ProgressBarState, ProgressBarStatus};
use tauri::{AppHandle, Emitter, Manager};
use timestack_core::sounds::Event;
use timestack_core::{FocusRun, FocusSession, Id, break_after, now_ms};
use timestack_store::Store;

use crate::lang;
use crate::notices::{self, Notice};
use crate::sync::with_store;

/// Where the run is kept in the database.
const KEY: &str = "focus-run";
/// A run that ended longer ago, while the PC slept, is recorded without a notification.
const TELL_WITHIN_MS: i64 = 10 * 60_000;

/// Wakes the loop when the run changed.
static CHANGED: LazyLock<tokio::sync::Notify> = LazyLock::new(tokio::sync::Notify::new);

/// The run now, if one is running or paused.
///
/// # Errors
/// When SQLite fails.
pub fn current(store: &Store) -> timestack_store::Result<Option<FocusRun>> {
    Ok(store.meta(KEY)?.and_then(|text| serde_json::from_str(&text).ok()))
}

/// Starts, changes or (with `None`) clears the run.
///
/// # Errors
/// When SQLite fails.
pub fn set(store: &mut Store, run: Option<&FocusRun>) -> timestack_store::Result<()> {
    let text = run.map(serde_json::to_string).transpose()?;
    store.set_meta(KEY, text.as_deref())?;
    CHANGED.notify_one();
    Ok(())
}

/// Starts a break of `minutes`, from the button of a notification, unless a
/// timer runs. The window is told.
pub fn start_break(app: &AppHandle, minutes: u16) {
    let now = jiff::ZonedDateTime::now();
    let minutes = minutes.clamp(1, 60);
    let started = Id::generate().map_err(|e| e.to_string()).and_then(|id| {
        let run = FocusRun {
            id,
            date: now.date(),
            start: None,
            total: u32::from(minutes) * 60,
            ends_at: now_ms() + i64::from(minutes) * 60_000,
            paused_left: None,
            label: String::new(),
            space: None,
            rest: true,
        };
        with_store(app, |s| {
            if current(s)?.is_some() {
                return Ok(None);
            }
            set(s, Some(&run))?;
            Ok(Some(run))
        })
    });
    match started {
        Ok(Some(run)) => {
            let _ = app.emit("focus-run", &run);
        }
        Ok(None) => {}
        Err(e) => tracing::warn!("break: {e}"),
    }
}

/// Shows how much of the run is over on the window's taskbar icon, when
/// Settings say so, and nothing without a run.
fn on_taskbar(app: &AppHandle, run: Option<&FocusRun>) {
    let Some(window) = app.get_webview_window(crate::app::MAIN) else { return };
    let run = run.filter(|_| app.state::<crate::app::AppState>().agent_settings().taskbar_focus);
    let state = match run {
        Some(run) => ProgressBarState {
            status: Some(if run.paused_left.is_some() { ProgressBarStatus::Paused } else { ProgressBarStatus::Normal }),
            progress: Some(u64::from(run.percent(now_ms()))),
        },
        None => ProgressBarState { status: Some(ProgressBarStatus::None), progress: None },
    };
    if let Err(e) = window.set_progress_bar(state) {
        tracing::debug!("taskbar progress: {e}");
    }
}

/// Looks at the run again: the window opened, or the setting changed.
pub fn refresh() {
    CHANGED.notify_one();
}

/// Pauses a running timer, as TimeStack quits: nobody would tell its end. A
/// break just ends.
pub fn pause(app: &AppHandle) {
    if app.try_state::<crate::app::AppState>().is_none() {
        return;
    }
    let paused = with_store(app, |s| match current(s)? {
        Some(run) if run.rest => set(s, None),
        Some(run) if run.paused_left.is_none() && !run.ended(now_ms()) => set(s, Some(&run.paused(now_ms()))),
        _ => Ok(()),
    });
    if let Err(e) = paused {
        tracing::warn!("focus timer: {e}");
    }
}

/// Starts the loop. It sleeps while no timer runs.
pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            let run = with_store(&app, |s| current(s)).ok().flatten();
            on_taskbar(&app, run.as_ref());
            match run.filter(|r| r.paused_left.is_none()) {
                None => CHANGED.notified().await,
                Some(run) if run.ended(now_ms()) => {
                    if let Err(e) = end(&app, &run) {
                        tracing::warn!("focus timer: {e}");
                        tokio::time::sleep(Duration::from_secs(20)).await;
                    }
                }
                Some(run) => {
                    // Not all at once: the PC can sleep, and its clock can be set.
                    let left = u64::try_from(run.ends_at - now_ms()).unwrap_or(0).min(20_000);
                    let _ = tokio::time::timeout(Duration::from_millis(left), CHANGED.notified()).await;
                }
            }
        }
    });
}

/// Records a run that reached its end, unless it was a break, and tells
/// about it.
fn end(app: &AppHandle, run: &FocusRun) -> Result<(), String> {
    let session: FocusSession = run.session();
    let ended = with_store(app, |s| {
        // Stopped or given more time in the meantime.
        if current(s)?.as_ref() != Some(run) {
            return Ok(false);
        }
        if !run.rest {
            s.put_focus(&session)?;
        }
        set(s, None)?;
        Ok(true)
    })?;
    if !ended {
        return Ok(());
    }
    tracing::info!(minutes = session.minutes, rest = run.rest, "focus timer ended");
    let _ = if run.rest { app.emit("break-done", ()) } else { app.emit("focus-done", &session) };
    let in_front = app.get_webview_window(crate::app::MAIN).is_some_and(|w| w.is_focused().unwrap_or(false));
    if in_front || now_ms() - run.ends_at > TELL_WITHIN_MS || notices::quiet(app) {
        return Ok(());
    }
    if run.rest {
        let (title, line, again) = (lang::t("Break over"), lang::t("Ready to focus again?"), lang::t("Start focus"));
        let actions = [(again.as_str(), "timestack://focus")];
        let notice = Notice { event: Event::Reminder, title: &title, line: &line, open: "timestack://today", actions: &actions };
        notices::show(app, &notice);
        return Ok(());
    }
    let title = if session.label.is_empty() { lang::t("Focus timer") } else { session.label.clone() };
    let line = lang::tn(
        i64::from(session.minutes),
        "Focus done: {n} minute. Take a short break.",
        "Focus done: {n} minutes. Take a short break.",
        &[],
    );
    let rest = break_after(session.minutes);
    let label = lang::tv("{n}-minute break", &[("n", &rest.to_string())]);
    let link = format!("timestack://break/{rest}");
    let actions = [(label.as_str(), link.as_str())];
    let notice = Notice { event: Event::Reminder, title: &title, line: &line, open: "timestack://today", actions: &actions };
    notices::show(app, &notice);
    Ok(())
}
