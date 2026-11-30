//! Marks emails read, unread, starred or not, here and on their servers.
//! The work runs in the background and in batches: many emails per request,
//! and the database held only for a moment at a time, so the window and the
//! lists stay quick. Only emails that are not marked so yet are touched, and
//! each is kept here once its server has taken the change.
//!
//! Feature doc: docs/features/16-mail-organizing.md

use std::collections::{BTreeMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use timestack_core::mail::Message;
use timestack_core::{Account, AccountKind, Id};
use timestack_mail::{gmail, graph, imap};
use timestack_store::MailQuery;

use crate::mail::{change_here, connect, select_known};
use crate::sync::with_store;

/// Emails looked up in the database at a time.
const LOOK_UP: usize = 100;
/// Emails written to the database at a time. Each write takes the whole
/// email again, its raw form included, so few go together.
const WRITE: usize = 10;
/// The pause after each, so whoever waits for the database gets it: its lock
/// does not go round in turns.
const PAUSE: Duration = Duration::from_millis(5);

/// A flag the mail server keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// Read.
    Read,
    /// Not read.
    Unread,
    /// Starred.
    Star,
    /// Not starred.
    Unstar,
}

impl Mark {
    /// The mark an action asks for; `None` for the other actions.
    pub fn named(act: &str) -> Option<Self> {
        match act {
            "read" => Some(Self::Read),
            "unread" => Some(Self::Unread),
            "star" => Some(Self::Star),
            "unstar" => Some(Self::Unstar),
            _ => None,
        }
    }

    /// Sets it on a message.
    pub const fn set(self, m: &mut Message) {
        match self {
            Self::Read => m.unread = false,
            Self::Unread => m.unread = true,
            Self::Star => m.starred = true,
            Self::Unstar => m.starred = false,
        }
    }

    /// Whether a message has it already.
    const fn is_set(self, m: &Message) -> bool {
        match self {
            Self::Read => !m.unread,
            Self::Unread => m.unread,
            Self::Star => m.starred,
            Self::Unstar => !m.starred,
        }
    }

    /// The IMAP flag, and whether it is added.
    const fn imap(self) -> (bool, &'static str) {
        match self {
            Self::Read => (true, "\\Seen"),
            Self::Unread => (false, "\\Seen"),
            Self::Star => (true, "\\Flagged"),
            Self::Unstar => (false, "\\Flagged"),
        }
    }

    /// The Gmail labels added and removed.
    const fn gmail(self) -> (&'static [&'static str], &'static [&'static str]) {
        match self {
            Self::Read => (&[], &["UNREAD"]),
            Self::Unread => (&["UNREAD"], &[]),
            Self::Star => (&["STARRED"], &[]),
            Self::Unstar => (&[], &["STARRED"]),
        }
    }

    /// The Graph properties.
    fn graph(self) -> serde_json::Value {
        match self {
            Self::Read => serde_json::json!({ "isRead": true }),
            Self::Unread => serde_json::json!({ "isRead": false }),
            Self::Star => serde_json::json!({ "flag": { "flagStatus": "flagged" } }),
            Self::Unstar => serde_json::json!({ "flag": { "flagStatus": "notFlagged" } }),
        }
    }
}

/// What marking emails did.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Marked {
    /// How many of the emails asked for were marked.
    pub emails: usize,
    /// Every email that changed, copies included: what Undo puts back.
    pub changed: Vec<Id>,
    /// How many emails, copies included, could not be marked.
    pub failed: usize,
    /// Why the first that failed did.
    pub error: Option<String>,
}

/// Whether the copies of an email delivered more than once are marked with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Copies {
    /// With it, as for what you do to an email.
    Along,
    /// Only the emails named, as for Undo.
    Left,
}

/// An email to mark: its ID and its place on the server.
#[derive(Clone, Debug)]
struct Target {
    id: Id,
    remote: String,
}

/// What came of one account's emails.
#[derive(Default)]
struct Outcome {
    changed: Vec<Id>,
    failed: usize,
    error: Option<String>,
}

impl Outcome {
    fn fail(&mut self, emails: usize, why: impl FnOnce() -> String) {
        if emails > 0 {
            self.failed += emails;
            self.error.get_or_insert_with(why);
        }
    }
}

/// Runs database work on a thread for such work, not on one that serves the
/// network or the window.
pub(crate) async fn in_background<T: Send + 'static>(
    app: &AppHandle,
    work: impl FnOnce(&AppHandle) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || work(&app)).await.map_err(|e| e.to_string())?
}

/// One Mark all as read runs at a time.
static ALL_RUNNING: AtomicBool = AtomicBool::new(false);

/// Set while one runs; cleared when dropped.
struct Running;

impl Running {
    fn start() -> Option<Self> {
        (!ALL_RUNNING.swap(true, Ordering::AcqRel)).then_some(Self)
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        ALL_RUNNING.store(false, Ordering::Release);
    }
}

/// Marks every unread email of a list read: exactly the emails the list
/// holds, with all its filters, also beyond the pages shown.
///
/// # Errors
/// When one is already running, or the database cannot be read.
pub async fn read_all(app: &AppHandle, query: MailQuery) -> Result<Marked, String> {
    // To the store, no accounts means all of them; here it means a space without mailboxes.
    if query.accounts.is_empty() {
        return Ok(Marked::default());
    }
    let running = Running::start().ok_or_else(|| "Emails are still being marked as read.".to_owned())?;
    let app = app.clone();
    // A task of its own: it goes on when the window is closed or reloaded.
    tauri::async_runtime::spawn(async move {
        let _running = running;
        let q = MailQuery { unread: true, limit: u32::MAX, offset: 0, ..query };
        let ids = in_background(&app, move |app| with_store(app, |s| s.message_ids(&q))).await?;
        mark(&app, &ids, Mark::Read, Copies::Along).await
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Marks emails. Accounts go at the same time, and one that fails does not
/// stop the others: the outcome says what changed and what did not. Tells the
/// window how far it is (`mail-marking`: done, total).
///
/// # Errors
/// When the database cannot be read; then nothing was changed.
pub async fn mark(app: &AppHandle, ids: &[Id], mark: Mark, copies: Copies) -> Result<Marked, String> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut by_account: BTreeMap<String, Vec<Target>> = BTreeMap::new();
    for (i, batch) in ids.chunks(LOOK_UP).enumerate() {
        if i > 0 {
            tokio::time::sleep(PAUSE).await;
        }
        let batch = batch.to_vec();
        let found = in_background(app, move |app| {
            with_store(app, |s| {
                let all = match copies {
                    Copies::Along => s.with_copies(&batch)?,
                    Copies::Left => batch,
                };
                let mut found = Vec::new();
                for id in &all {
                    if let Some(m) = s.message(id)?.filter(|m| !mark.is_set(m)) {
                        found.push((m.account.to_string(), Target { id: m.id, remote: m.remote }));
                    }
                }
                Ok(found)
            })
        })
        .await?;
        for (account, target) in found {
            if seen.insert(target.id.to_string()) {
                by_account.entry(account).or_default().push(target);
            }
        }
    }
    let accounts = in_background(app, |app| with_store(app, |s| s.accounts())).await?;
    let job = Job { app, mark, total: seen.len(), done: AtomicUsize::new(0) };
    let (job, accounts) = (&job, &accounts);
    let parts = by_account.into_iter().map(|(id, targets)| async move {
        match accounts.iter().find(|a| a.id.as_str() == id) {
            Some(account) => job.account(account, targets).await,
            None => {
                let mut out = Outcome::default();
                out.fail(targets.len(), || "The account is gone.".to_owned());
                out
            }
        }
    });
    let mut out = Marked::default();
    for part in futures_util::future::join_all(parts).await {
        out.changed.extend(part.changed);
        out.failed += part.failed;
        out.error = out.error.or(part.error);
    }
    let changed: HashSet<&str> = out.changed.iter().map(Id::as_str).collect();
    out.emails = ids.iter().filter(|id| changed.contains(id.as_str())).count();
    Ok(out)
}

/// One call of [`mark`]: what it sets, and how far it is.
struct Job<'a> {
    app: &'a AppHandle,
    mark: Mark,
    total: usize,
    done: AtomicUsize,
}

impl Job<'_> {
    /// Marks one account's emails.
    async fn account(&self, account: &Account, targets: Vec<Target>) -> Outcome {
        let mut out = Outcome::default();
        let all = targets.len();
        // Drafts and imported mail are only on this PC.
        let (here, there): (Vec<Target>, Vec<Target>) = targets.into_iter().partition(|t| t.remote.is_empty());
        let result = match self.keep(here, &mut out).await {
            Ok(()) if there.is_empty() => Ok(()),
            Ok(()) => match account.kind {
                AccountKind::Google => self.gmail(account, &there, &mut out).await,
                AccountKind::Microsoft => self.graph(account, &there, &mut out).await,
                _ => self.imap(account, &there, &mut out).await,
            },
            Err(e) => Err(e),
        };
        if let Err(e) = result {
            let left = all.saturating_sub(out.changed.len() + out.failed);
            out.fail(left, || e);
        }
        if let Some(e) = &out.error {
            tracing::warn!(account = %account.name, failed = out.failed, "marking mail: {e}");
            out.error = Some(format!("{}: {e}", account.name));
        }
        out
    }

    /// Keeps here what the server has taken, a batch at a time.
    async fn keep(&self, taken: Vec<Target>, out: &mut Outcome) -> Result<(), String> {
        let mark = self.mark;
        for (i, batch) in taken.chunks(WRITE).enumerate() {
            if i > 0 {
                tokio::time::sleep(PAUSE).await;
            }
            let ids: Vec<Id> = batch.iter().map(|t| t.id.clone()).collect();
            let kept = ids.clone();
            in_background(self.app, move |app| change_here(app, &ids, |m| mark.set(m))).await?;
            let n = kept.len();
            out.changed.extend(kept);
            let done = self.done.fetch_add(n, Ordering::Relaxed) + n;
            let _ = self.app.emit("mail-marking", (done, self.total));
        }
        Ok(())
    }

    async fn gmail(&self, account: &Account, targets: &[Target], out: &mut Outcome) -> Result<(), String> {
        let token = crate::providers::access_token(self.app, account).await?;
        let base = crate::providers::mail_base(account.kind);
        let c = gmail::Client::with_http(crate::net::mail(self.app), &token, &base);
        let (add, remove) = self.mark.gmail();
        for chunk in targets.chunks(gmail::BATCH) {
            let ids: Vec<&str> = chunk.iter().map(|t| t.remote.as_str()).collect();
            c.batch_modify(&ids, add, remove).await.map_err(|e| e.to_string())?;
            self.keep(chunk.to_vec(), out).await?;
        }
        Ok(())
    }

    async fn graph(&self, account: &Account, targets: &[Target], out: &mut Outcome) -> Result<(), String> {
        let token = crate::providers::access_token(self.app, account).await?;
        let base = crate::providers::mail_base(account.kind);
        let c = graph::Client::with_http(crate::net::mail(self.app), &token, &base);
        let body = self.mark.graph();
        for chunk in targets.chunks(graph::BATCH) {
            let ids: Vec<&str> = chunk.iter().map(|t| t.remote.as_str()).collect();
            let states = c.patch_batch(&ids, &body).await.map_err(|e| e.to_string())?;
            let mut taken = Vec::new();
            for (target, state) in chunk.iter().zip(states) {
                match state {
                    None => taken.push(target.clone()),
                    Some(0) => out.fail(1, || "the server did not answer for every email".to_owned()),
                    Some(status) => out.fail(1, || format!("the server answered {status}")),
                }
            }
            self.keep(taken, out).await?;
        }
        Ok(())
    }

    async fn imap(&self, account: &Account, targets: &[Target], out: &mut Outcome) -> Result<(), String> {
        let mut folders: BTreeMap<&str, Vec<(u32, &Target)>> = BTreeMap::new();
        for target in targets {
            match imap_place(&target.remote) {
                Some((path, uid)) => folders.entry(path).or_default().push((uid, target)),
                None => out.fail(1, || "an email has no place on the server".to_owned()),
            }
        }
        let mut conn = connect(self.app, account).await?;
        let (add, flag) = self.mark.imap();
        for (path, list) in folders {
            if let Err(e) = select_known(self.app, account, &mut conn, path).await {
                if conn.lost() {
                    return Err(e);
                }
                out.fail(list.len(), || e);
                continue;
            }
            let mut left = list.len();
            for chunk in list.chunks(imap::BATCH) {
                let uids: Vec<u32> = chunk.iter().map(|(uid, _)| *uid).collect();
                match conn.set_flags(&uids, add, flag).await {
                    Ok(()) => {
                        self.keep(chunk.iter().map(|(_, t)| (*t).clone()).collect(), out).await?;
                        left -= chunk.len();
                    }
                    Err(e) if conn.lost() => return Err(e.to_string()),
                    Err(e) => {
                        out.fail(left, || e.to_string());
                        break;
                    }
                }
            }
        }
        conn.logout().await;
        Ok(())
    }
}

/// The folder and UID of an IMAP email's place.
pub fn imap_place(remote: &str) -> Option<(&str, u32)> {
    let (path, uid) = remote.split_once('\n')?;
    Some((path, uid.parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_server_gets_the_same_mark() {
        for (name, mark) in [("read", Mark::Read), ("unread", Mark::Unread), ("star", Mark::Star), ("unstar", Mark::Unstar)] {
            assert_eq!(Mark::named(name), Some(mark), "{name}");
        }
        assert_eq!(Mark::named("archive"), None, "moving is not a mark");
        assert_eq!(Mark::Read.imap(), (true, "\\Seen"), "IMAP adds Seen");
        assert_eq!(Mark::Read.gmail(), (&[][..], &["UNREAD"][..]), "Gmail removes UNREAD");
        assert_eq!(Mark::Read.graph(), serde_json::json!({ "isRead": true }), "Graph sets isRead");
        assert_eq!(Mark::Unread.imap(), (false, "\\Seen"), "and the other way round");
        assert_eq!(Mark::Unread.gmail(), (&["UNREAD"][..], &[][..]), "in Gmail too");
        assert_eq!(Mark::Unread.graph(), serde_json::json!({ "isRead": false }), "and Graph");
    }

    #[test]
    fn an_imap_place_needs_its_folder_and_uid() {
        assert_eq!(imap_place("[Gmail]/All Mail\n42"), Some(("[Gmail]/All Mail", 42)), "folder and UID");
        for bad in ["", "INBOX", "INBOX\n", "INBOX\nx"] {
            assert_eq!(imap_place(bad), None, "{bad:?} is refused, not taken for UID 0");
        }
    }

    #[test]
    fn the_first_reason_is_kept_and_no_failure_has_none() {
        let mut out = Outcome::default();
        out.fail(0, || "nothing failed".to_owned());
        assert_eq!((out.failed, out.error.clone()), (0, None), "no emails, no reason");
        out.fail(2, || "first".to_owned());
        out.fail(3, || "second".to_owned());
        assert_eq!((out.failed, out.error.as_deref()), (5, Some("first")), "all counted, the first reason kept");
    }

    #[test]
    fn only_one_mark_all_runs_at_a_time() {
        let first = Running::start();
        assert!(first.is_some(), "the first starts");
        assert!(Running::start().is_none(), "a second waits for it");
        drop(first);
        assert!(Running::start().is_some(), "and can start after it, however it ended");
    }
}
