//! The focus timer that is running: kept in the database with the time it
//! ends, so it goes on with the window closed, and ends on time however the
//! window's own clock is slowed while it is hidden. When it ends, its minutes
//! are recorded and the person is told.
//!
//! Feature doc: docs/features/22-focus-timer.md

use std::sync::LazyLock;
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};
use timestack_core::sounds::Event;
use timestack_core::{FocusRun, FocusSession, now_ms};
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

/// Pauses a running timer, as TimeStack quits: nobody would tell its end.
pub fn pause(app: &AppHandle) {
    if app.try_state::<crate::app::AppState>().is_none() {
        return;
    }
    let paused = with_store(app, |s| {
        let Some(run) = current(s)?.filter(|r| r.paused_left.is_none() && !r.ended(now_ms())) else { return Ok(()) };
        set(s, Some(&run.paused(now_ms())))
    });
    if let Err(e) = paused {
        tracing::warn!("focus timer: {e}");
    }
}

/// Starts the loop. It sleeps while no timer runs.
pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            let run = with_store(&app, |s| current(s)).ok().flatten().filter(|r| r.paused_left.is_none());
            match run {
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

/// Records a run that reached its end and tells about it.
fn end(app: &AppHandle, run: &FocusRun) -> Result<(), String> {
    let session: FocusSession = run.session();
    let recorded = with_store(app, |s| {
        // Stopped or given more time in the meantime.
        if current(s)?.as_ref() != Some(run) {
            return Ok(false);
        }
        s.put_focus(&session)?;
        set(s, None)?;
        Ok(true)
    })?;
    if !recorded {
        return Ok(());
    }
    tracing::info!(minutes = session.minutes, "focus timer ended");
    let _ = app.emit("focus-done", &session);
    let in_front = app.get_webview_window(crate::app::MAIN).is_some_and(|w| w.is_focused().unwrap_or(false));
    if in_front || now_ms() - run.ends_at > TELL_WITHIN_MS || notices::quiet(app) {
        return Ok(());
    }
    let title = if session.label.is_empty() { lang::t("Focus timer") } else { session.label.clone() };
    let line = lang::tn(
        i64::from(session.minutes),
        "Focus done: {n} minute. Take a short break.",
        "Focus done: {n} minutes. Take a short break.",
        &[],
    );
    notices::show(app, &Notice { event: Event::Reminder, title: &title, line: &line, open: "timestack://today", actions: &[] });
    Ok(())
}
