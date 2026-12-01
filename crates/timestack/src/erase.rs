//! Deletes the email of removed accounts from this PC, in the background. The
//! database is held only for a moment at a time, and the disk is waited for on
//! another connection ([`LogCopier`]), so the window, the lists and the syncs
//! stay quick. What is left is kept in the database, so it goes on after a
//! restart.
//!
//! Feature doc: docs/features/14-mail-accounts-and-reading.md

use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager};
use timestack_core::Id;
use timestack_store::{LogCopier, RemovedMail};
use tokio::sync::Notify;

use crate::app::AppState;
use crate::mark::in_background;
use crate::sync::with_store;

/// How long email is deleted at a time, with the database held.
const TURN: Duration = Duration::from_millis(15);
/// The pause after each, longer than that, so whoever waits for the database
/// gets it: its lock does not go round in turns.
const PAUSE: Duration = Duration::from_millis(35);
/// Turns between two copies of the write-ahead log.
const COPY_EVERY: usize = 5;
/// The pages (4 KB) after which the log has to start over: about 64 MB.
const LOG_MOST: i64 = 16_000;
/// The same before the database copies its log itself again. It does so from
/// 1,000 on, and the next write would wait for the disk.
const LOG_SMALL: i64 = 500;
/// The wait before the next try to have it start over.
const LOG_WAIT: Duration = Duration::from_millis(250);
/// How often the window hears how many are left.
const TELL: Duration = Duration::from_secs(1);
/// The wait before what is left from the last run, so the window opens first.
const START: Duration = Duration::from_secs(3);
/// The wait after a problem.
const RETRY: Duration = Duration::from_secs(60);

/// There is email to delete.
static WAKE: Notify = Notify::const_new();

/// Goes on with what is left, and then waits for more.
pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(START).await;
        loop {
            match in_background(&app, all).await {
                Ok(()) => WAKE.notified().await,
                Err(e) => {
                    tracing::warn!("deleting the email of removed accounts: {e}");
                    tokio::time::sleep(RETRY).await;
                }
            }
        }
    });
}

/// Deletes what was ordered since: an account was removed.
pub fn wake(app: &AppHandle) {
    WAKE.notify_one();
    tell(app);
}

/// Deletes the email of accounts removed before, which no one was asked about then.
pub fn removed(app: &AppHandle, accounts: &[Id]) -> Result<(), String> {
    with_store(app, |s| s.erase_removed(accounts))?;
    wake(app);
    Ok(())
}

/// The removed accounts with email on this PC.
pub fn status(app: &AppHandle) -> Result<Vec<RemovedMail>, String> {
    with_store(app, |s| s.removed_mail())
}

fn tell(app: &AppHandle) {
    let _ = app.emit("removed-mail", ());
}

fn all(app: &AppHandle) -> Result<(), String> {
    if !with_store(app, |s| s.has_ordered())? {
        return Ok(());
    }
    let state = app.state::<AppState>();
    let log =
        crate::db::log_copier(&crate::paths::database(&state.data_dir), state.secrets.as_ref()).map_err(|e| format!("{e:#}"))?;
    with_store(app, |s| s.copy_log_itself(false))?;
    let ended = turns(app, &log);
    tell(app);
    let over = settle(app, &log, LOG_SMALL);
    // The database copies its log itself again, whatever happened.
    with_store(app, |s| s.copy_log_itself(true))?;
    ended?;
    over?;
    tracing::info!("the email of removed accounts is deleted");
    Ok(())
}

/// Copies the log, and waits until it has at most `most` pages. The database
/// is only held for a small write, which starts the log over unless others
/// wrote during the copy. Then the next try can. No one else waits.
fn settle(app: &AppHandle, log: &LogCopier, most: i64) -> Result<(), String> {
    while log.copy().map_err(|e| e.to_string())?.pages > most {
        with_store(app, timestack_store::Store::touch_log)?;
        std::thread::sleep(LOG_WAIT);
    }
    Ok(())
}

/// Deletes a little at a time until nothing is left.
fn turns(app: &AppHandle, log: &LogCopier) -> Result<(), String> {
    let mut told = Instant::now();
    let mut turn = 0_usize;
    while with_store(app, |s| s.erase_some(TURN))? {
        turn += 1;
        if turn.is_multiple_of(COPY_EVERY) {
            settle(app, log, LOG_MOST)?;
        }
        if told.elapsed() >= TELL {
            tell(app);
            told = Instant::now();
        }
        std::thread::sleep(PAUSE);
    }
    Ok(())
}
