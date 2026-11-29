//! Opening the data after the tray icon and the window are up. The database
//! opens on a thread of its own, so a long schema upgrade (the mail table's
//! rebuild on a large mailbox, a first encryption) never holds the window's
//! thread: the window shows what is being done until the data is ready, and
//! every other command waits for it (`app::guarded`).
//!
//! Feature doc: docs/features/03-window-shell.md

use std::sync::Mutex;

use serde::Serialize;
use timestack_store::Upgrade;

/// Commands the page may call before the data is ready.
pub const OPEN: [&str; 2] = ["startup_status", "ready"];

/// What the start is doing, for the page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Status {
    /// Opening the database.
    Opening,
    /// Rearranging the stored emails: `done` of `total`.
    Upgrading {
        /// Emails rearranged so far.
        done: u64,
        /// Emails to rearrange.
        total: u64,
    },
    /// Building the indexes for lists and search, after the emails.
    Indexing,
    /// Compacting the file after the upgrade.
    Compacting,
    /// The data is open; every command works.
    Ready,
    /// The data could not be opened.
    Failed {
        /// Why, for the person.
        message: String,
    },
}

impl From<Upgrade> for Status {
    fn from(u: Upgrade) -> Self {
        match u {
            Upgrade::Mail { done, total } => Self::Upgrading { done, total },
            Upgrade::Indexing => Self::Indexing,
            Upgrade::Compacting => Self::Compacting,
        }
    }
}

impl Status {
    /// The tray icon's tooltip while the data is not ready.
    pub fn tooltip(&self) -> String {
        match self {
            Self::Upgrading { done, total } if *total > 0 => {
                format!("TimeStack: getting your mail ready ({}%)", done.saturating_mul(100) / total)
            }
            Self::Upgrading { .. } | Self::Indexing => "TimeStack: getting your mail ready".to_owned(),
            Self::Compacting => "TimeStack: freeing disk space".to_owned(),
            Self::Opening => "TimeStack: opening your data".to_owned(),
            Self::Ready | Self::Failed { .. } => "TimeStack".to_owned(),
        }
    }
}

/// The start's status, managed from the first moment.
#[derive(Default)]
pub struct Startup(Mutex<Option<Status>>);

impl Startup {
    /// The status now.
    pub fn get(&self) -> Status {
        self.0.lock().ok().and_then(|s| s.clone()).unwrap_or(Status::Opening)
    }

    /// Sets the status; returns whether it changed.
    pub fn set(&self, status: Status) -> bool {
        let Ok(mut s) = self.0.lock() else { return false };
        if s.as_ref() == Some(&status) {
            return false;
        }
        *s = Some(status);
        true
    }
}

/// What the start is doing; the page shows it until the data is ready.
#[tauri::command]
pub fn startup_status(startup: tauri::State<'_, Startup>) -> Status {
    startup.get()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_status_reads_as_the_page_expects() {
        let up = serde_json::to_value(Status::from(Upgrade::Mail { done: 3, total: 8 })).unwrap();
        assert_eq!(up, serde_json::json!({ "state": "upgrading", "done": 3, "total": 8 }));
        assert_eq!(serde_json::to_value(Status::Ready).unwrap(), serde_json::json!({ "state": "ready" }));
        assert_eq!(Status::Upgrading { done: 1, total: 4 }.tooltip(), "TimeStack: getting your mail ready (25%)");
        let s = Startup::default();
        assert_eq!(s.get(), Status::Opening);
        assert!(s.set(Status::Compacting));
        assert!(!s.set(Status::Compacting), "the same status again is no change");
    }
}
