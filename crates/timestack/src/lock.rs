//! The app lock, off by default (Settings › Privacy and security). When it
//! is on, the window asks for Windows Hello (PIN, fingerprint or face) when
//! it opens, after it was hidden or closed to the tray, after a time without
//! input, and on Lock now.
//!
//! The lock is kept here, in the app, not in the page: while locked, every
//! command except the few below is refused, so a page that is locked cannot
//! read anything even if its lock screen were removed. Unlocking reloads the
//! page, so nothing read before the lock stays in its memory.
//!
//! Feature doc: docs/features/36-app-lock.md

use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::app::AppState;

/// Commands the page may call while locked.
pub const OPEN: [&str; 4] = ["lock_status", "lock_now", "unlock", "ready"];

/// Whether the window is locked.
#[derive(Default)]
pub struct Lock(AtomicBool);

impl Lock {
    /// Locked from the start when the lock is on and Windows Hello can open it.
    pub fn new(on: bool) -> Self {
        Self(AtomicBool::new(on && timestack_win::hello_available()))
    }

    /// Whether commands are refused now.
    pub fn is_locked(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }

    fn set(&self, locked: bool) {
        self.0.store(locked, Ordering::SeqCst);
    }
}

/// Locks, when the lock is on and Windows Hello is there to open it again.
/// Returns whether it is locked.
pub fn lock_if_on(app: &AppHandle) -> bool {
    let state = app.state::<AppState>();
    if !state.agent_settings().app_lock {
        return false;
    }
    if !timestack_win::hello_available() {
        tracing::warn!("app lock is on, but Windows Hello is not set up; the window stays open");
        return false;
    }
    if !state.lock.is_locked() {
        state.lock.set(true);
        let _ = app.emit("locked", ());
    }
    true
}

/// What the lock screen needs.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LockStatus {
    /// Commands are refused until unlocked.
    locked: bool,
    /// Windows Hello is set up, so the lock can be turned on.
    available: bool,
}

#[tauri::command]
pub fn lock_status(state: tauri::State<'_, AppState>) -> LockStatus {
    LockStatus { locked: state.lock.is_locked(), available: timestack_win::hello_available() }
}

/// Lock now (Settings, the command palette, or the page after a time without input).
/// Off the window's thread: it reads the settings from the database.
#[tauri::command]
pub async fn lock_now(app: AppHandle) -> bool {
    tauri::async_runtime::spawn_blocking(move || lock_if_on(&app)).await.unwrap_or(false)
}

/// Asks Windows Hello over `window`; true when the person was confirmed.
async fn verify(window: &tauri::WebviewWindow, message: &'static str) -> Result<bool, String> {
    #[cfg(windows)]
    let hwnd = window.hwnd().map(|h| h.0 as isize).map_err(|e| e.to_string())?;
    #[cfg(not(windows))]
    let hwnd = {
        let _ = window;
        0
    };
    tauri::async_runtime::spawn_blocking(move || timestack_win::hello_verify(hwnd, message))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("Windows Hello: {e}"))
}

/// Unlocks after Windows Hello confirms the person at the PC.
#[tauri::command]
pub async fn unlock(window: tauri::WebviewWindow, app: AppHandle) -> Result<bool, String> {
    if !app.state::<AppState>().lock.is_locked() {
        return Ok(true);
    }
    let ok = verify(&window, "Unlock TimeStack").await?;
    if ok {
        app.state::<AppState>().lock.set(false);
        tracing::info!("unlocked");
    }
    Ok(ok)
}

/// Confirms with Windows Hello before the lock is turned on, so it is known
/// to open again.
#[tauri::command]
pub async fn lock_verify(window: tauri::WebviewWindow) -> Result<bool, String> {
    if !timestack_win::hello_available() {
        return Err("Set up Windows Hello first: Windows Settings › Accounts › Sign-in options.".to_owned());
    }
    verify(&window, "Turn on the TimeStack lock").await
}
