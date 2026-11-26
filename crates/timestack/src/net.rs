//! The HTTP clients the app shares. A client keeps its connections and TLS
//! sessions, so a sync every two minutes reuses them instead of opening
//! new ones each time.
//!
//! None of these clients holds a credential, a cookie store or default
//! headers: tokens and keys go on each request, so one client serves every
//! account. Three clients are kept apart, rather than one, only for their
//! timeouts. Some requests keep a client of their own on purpose: CalDAV
//! (one per account, with a redirect rule that keeps the password on the
//! server it was given for), the updater (rare, long downloads) and
//! one-click unsubscribe (addresses chosen by whoever sent the email).
//!
//! The clients are used only on the app's own async runtime: a pooled
//! connection belongs to the runtime that opened it.
//!
//! Feature doc: docs/features/01-foundation.md

use std::time::Duration;

use tauri::{AppHandle, Manager};

use crate::app::AppState;

/// The shared clients, by how long one request may take.
pub struct Http {
    /// Calendar, task and sign-in APIs, and calendar links.
    api: reqwest::Client,
    /// Gmail and Outlook mail, whose messages can be large.
    mail: reqwest::Client,
    /// AI providers, whose answers can be slow.
    ai: reqwest::Client,
}

impl Http {
    /// Makes the clients.
    ///
    /// # Errors
    /// When the TLS library cannot start.
    pub fn new() -> reqwest::Result<Self> {
        // Idle connections are kept a little longer than the 2 minutes
        // between syncs (reqwest's default is 90 seconds), so the next sync
        // finds them open; a server may still close them sooner.
        let client = |secs, idle| {
            reqwest::Client::builder().timeout(Duration::from_secs(secs)).pool_idle_timeout(Duration::from_secs(idle)).build()
        };
        Ok(Self { api: client(30, 150)?, mail: client(60, 150)?, ai: client(180, 90)? })
    }
}

/// The client for calendar, task and sign-in APIs and calendar links.
pub fn api(app: &AppHandle) -> reqwest::Client {
    app.state::<AppState>().http.api.clone()
}

/// The client for Gmail and Outlook mail.
pub fn mail(app: &AppHandle) -> reqwest::Client {
    app.state::<AppState>().http.mail.clone()
}

/// The client for AI providers.
pub fn ai(app: &AppHandle) -> reqwest::Client {
    app.state::<AppState>().http.ai.clone()
}
