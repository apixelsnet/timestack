//! Mail accounts in the app: IMAP sync of the standard folders, the
//! notifications for new mail, actions sent to the server, the
//! outbox (Undo send, Send later) and IDLE watchers.
//!
//! Feature doc: docs/features/14-mail-accounts-and-reading.md, 15-mail-writing.md,
//! 16-mail-organizing.md, 19-attachments.md

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Mutex;
use std::time::Duration;

use jiff::tz::TimeZone;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};
use timestack_calendar::map::item_id;
use timestack_core::mail::{Contact, Message};
use timestack_core::{Account, AccountKind, CalendarId, Id, SpaceId, now_ms};
use timestack_mail::compose::{self, Draft};
use timestack_mail::imap::{self, Conn};
use timestack_mail::parse::{self, Parsed};
use timestack_mail::{MailError, clean, extract, gmail, graph, rules, smtp, stacks};
use timestack_store::{Outgoing, Place, Store};

use crate::app::AppState;
use crate::folders::{self, OWN};
use crate::mark::{self, Copies, Mark};
use crate::missed::{self, Asked};
use crate::sync::with_store;

mod actions;
mod drafts;
mod import;
mod send;
mod sync;
mod web;

pub use actions::*;
pub use drafts::*;
pub use import::*;
pub use send::*;
pub use sync::*;
pub use web::*;

/// The folders TimeStack keeps.
const ROLES: [&str; 6] = ["inbox", "sent", "drafts", "archive", "trash", "spam"];

/// Emails asked for one at a time, per folder and sync, after the server
/// refused a batch of them.
const ONE_BY_ONE: usize = 40;
/// Failures in a row after which the rest wait for the next sync: the server
/// is too busy or cannot be reached.
const STOP_AFTER: u32 = 5;
const DAY_MS: i64 = 86_400_000;
/// The most days back that syncs read on their own. Email older than this is
/// downloaded only when asked for (see `older`): there can be very much of it.
const SYNC_DAYS: i64 = 90;
/// Emails of a folder whose flags every sync looks at: the newest. The others
/// are looked at once in [`OLD_FLAGS_MS`], because the server lists each one every time.
const NEW_FLAGS: usize = 2000;
const OLD_FLAGS_MS: i64 = 3_600_000;

fn settings(app: &AppHandle) -> serde_json::Value {
    with_store(app, |s| s.settings()).unwrap_or_default()
}

/// The name set for a mailbox in Settings › Mail › Your name; empty when none.
fn name_of(app: &AppHandle, account: &Id) -> String {
    settings(app)
        .get("senderNames")
        .and_then(|n| n.get(account.as_str()))
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// The mailbox password, wiped from memory when dropped.
fn password(app: &AppHandle, account: &Account) -> Result<zeroize::Zeroizing<String>, String> {
    crate::sync::password(app, account).map(zeroize::Zeroizing::new)
}

/// Removes the bodies of mail older than the offline period; returns how many.
pub fn free_space(app: &AppHandle) -> Result<usize, String> {
    let Period(Some(days)) = offline(app) else { return Ok(0) };
    with_store(app, |s| s.prune_mail(now_ms() - days * DAY_MS))
}

/// How far back mail goes, in days; `None` is all of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Period(Option<i64>);

impl Period {
    /// As Settings › Storage › Offline mail keeps it.
    pub(crate) fn named(name: Option<&str>) -> Self {
        Self(match name {
            Some("30") => Some(30),
            Some("365") => Some(365),
            Some("all") => None,
            _ => Some(90),
        })
    }

    /// The one that goes back less far.
    pub(crate) fn shorter(self, other: Self) -> Self {
        match (self.0, other.0) {
            (Some(a), Some(b)) => Self(Some(a.min(b))),
            (a, b) => Self(a.or(b)),
        }
    }

    /// What syncs read of it on their own.
    pub(crate) fn synced(self) -> Self {
        self.shorter(Self(Some(SYNC_DAYS)))
    }

    fn first_day(self) -> jiff::civil::Date {
        self.0.map_or(jiff::civil::date(1970, 1, 1), |days| {
            jiff::ZonedDateTime::now().date().saturating_sub(jiff::Span::new().days(days))
        })
    }

    /// Its first day as IMAP writes it, such as `01-Nov-2026`.
    pub(crate) fn imap(self) -> String {
        self.first_day().strftime("%d-%b-%Y").to_string()
    }

    /// Its Gmail search; empty for all mail.
    pub(crate) fn gmail(self) -> String {
        self.0.map_or_else(String::new, |days| format!("newer_than:{days}d"))
    }

    /// Its first moment as Outlook takes it.
    pub(crate) fn graph(self) -> String {
        format!("{}T00:00:00Z", self.first_day())
    }
}

/// The offline period set now.
pub(crate) fn offline(app: &AppHandle) -> Period {
    Period::named(settings(app).get("offlineMail").and_then(|v| v.as_str()))
}

/// A mailbox to add, as the Add a mailbox dialog sends it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewMailbox {
    /// Name shown in TimeStack; the address when empty.
    pub name: String,
    /// The email address: mail is sent from it.
    pub address: String,
    /// The sign-in name when it is not the address; empty otherwise.
    #[serde(default)]
    pub login: String,
    /// The password; kept only in the secret store.
    pub password: String,
    /// Incoming server, such as `imaps://imap.example.com:993`.
    pub imap: String,
    /// Outgoing server, such as `smtps://smtp.example.com:465`.
    pub smtp: String,
    /// The space its mail belongs to.
    pub space: Option<SpaceId>,
    /// Other addresses it sends from, as typed or pasted (one per line, or
    /// separated by commas).
    #[serde(default)]
    pub aliases: String,
}

/// The other addresses of a mailbox from a typed or pasted list, without
/// its own address.
///
/// # Errors
/// Names every entry that is not an email address.
pub fn other_addresses(text: &str, own: &str) -> Result<Vec<String>, String> {
    let all = timestack_core::account::parse_addresses(text).map_err(|e| format!("Check the other addresses: {e}."))?;
    Ok(all.into_iter().filter(|a| !a.eq_ignore_ascii_case(own)).collect())
}

/// Sets the other addresses a mailbox sends from.
pub fn set_aliases(app: &AppHandle, id: &Id, text: &str) -> Result<Account, String> {
    let gone = || "The account is gone.".to_owned();
    let account = with_store(app, |s| s.accounts())?.into_iter().find(|a| &a.id == id).ok_or_else(gone)?;
    if account.kind != AccountKind::Imap {
        return Err("Other addresses are for mailboxes added with a password.".to_owned());
    }
    let aliases = other_addresses(text, &account.user)?;
    // On the account as it is now: one removed meanwhile does not come back.
    with_store(app, |s| {
        let Some(now) = s.accounts()?.into_iter().find(|a| &a.id == id) else { return Ok(None) };
        let account = Account { aliases, ..now };
        s.put_account(&account)?;
        Ok(Some(account))
    })?
    .ok_or_else(gone)
}

/// The address of this mailbox a message was sent to, to answer from: the
/// first of its addresses in To or Cc, else its own.
fn my_address(account: &Account, m: &Message) -> String {
    m.to.iter()
        .chain(&m.cc)
        .map(|c| c.address.as_str())
        .find(|a| account.sends_from(a))
        .map_or_else(|| account.user.clone(), str::to_lowercase)
}

/// Adds an IMAP mailbox after checking that it signs in.
pub async fn add_imap(app: &AppHandle, mut m: NewMailbox) -> Result<Account, String> {
    let pw = zeroize::Zeroizing::new(std::mem::take(&mut m.password));
    let address = m.address.trim().to_lowercase();
    let login = m.login.trim();
    // The address is the sign-in name unless another one is given.
    let login = if login.eq_ignore_ascii_case(&address) { String::new() } else { login.to_owned() };
    let aliases = other_addresses(&m.aliases, &address)?;
    let server = imap::Server::parse(m.imap.trim()).map_err(|e| e.to_string())?;
    smtp::Server::parse(m.smtp.trim()).map_err(|e| e.to_string())?;
    let sign_in = if login.is_empty() { address.as_str() } else { login.as_str() };
    let mut conn = imap::connect(&server, sign_in, &pw).await.map_err(|e| e.to_string())?;
    conn.logout().await;
    let account = Account {
        id: Id::generate().map_err(|e| e.to_string())?,
        kind: AccountKind::Imap,
        name: if m.name.trim().is_empty() { address.clone() } else { m.name.trim().to_owned() },
        url: m.imap.trim().to_owned(),
        user: address,
        space: m.space,
        synced: 0,
        error: None,
        mail: true,
        smtp: m.smtp.trim().to_owned(),
        login,
        aliases,
        manual: false,
    };
    app.state::<AppState>().secrets.set(&account.secret_key(), &pw).map_err(|e| e.to_string())?;
    with_store(app, |s| s.put_account(&account))?;
    Ok(account)
}

fn folder_key(account: &Account) -> String {
    format!("folders:{}", account.id)
}

/// The account's folders: path and role.
pub fn folders(app: &AppHandle, account: &Account) -> Vec<(String, String)> {
    with_store(app, |s| s.meta(&folder_key(account)))
        .ok()
        .flatten()
        .and_then(|v| serde_json::from_str(&v).ok())
        .unwrap_or_default()
}

/// Keeps an IMAP account's folder list: the standard folders and those of your own.
pub(crate) fn keep_folder_list(app: &AppHandle, account: &Account, all: &[imap::Folder]) -> Result<(), String> {
    let list: Vec<(String, String)> = all.iter().map(|f| (f.path.clone(), f.role.clone())).collect();
    with_store(app, |s| s.set_meta(&folder_key(account), Some(&serde_json::to_string(&list).unwrap_or_default())))?;
    folders::keep_imap(app, account, all, &ROLES)
}

fn path_of(app: &AppHandle, account: &Account, role: &str) -> Option<String> {
    folders(app, account).into_iter().find(|(_, r)| r == role).map(|(p, _)| p)
}

/// The ID of an email here, from its key on the server: the same email at
/// the same place always gets the same one.
pub(crate) fn local_id(account: &Account, key: &str) -> Id {
    Id::from_string(item_id(&CalendarId::new(account.id.as_str()), key))
}

fn message_from(
    account: &Account,
    role: &str,
    key: &str,
    remote: String,
    p: &Parsed,
    seen: bool,
    flagged: bool,
) -> (Message, String) {
    let tz = TimeZone::system();
    let today = jiff::ZonedDateTime::now().date();
    let stack = stacks::classify(p);
    let html = if p.html.is_empty() { clean::text_to_html(&p.text) } else { clean::clean(&p.html) };
    let m = Message {
        id: local_id(account, key),
        account: account.id.clone(),
        folder: role.to_owned(),
        remote,
        thread: if p.thread.is_empty() { key.to_owned() } else { p.thread.clone() },
        message_id: p.message_id.clone(),
        from: p.from.clone(),
        to: p.to.clone(),
        cc: p.cc.clone(),
        subject: p.subject.clone(),
        snippet: p.snippet.clone(),
        date: p.date,
        unread: !seen,
        starred: flagged,
        pinned: false,
        muted: false,
        stack,
        snoozed: None,
        tasked: false,
        attachments: p.attachments.clone(),
        unsubscribe: p.unsubscribe.clone(),
        images: clean::has_remote_images(&html),
        suggestion: extract::suggest(p, &tz, today),
        needs_reply: role == "inbox"
            && stacks::needs_reply(p, stack, &account.addresses().map(str::to_owned).collect::<Vec<_>>()),
        in_reply_to: p.in_reply_to.clone(),
        protection: p.protection,
    };
    (m, html)
}

/// Announces new email, as chosen for the space of its mailbox.
fn notify_new(app: &AppHandle, account: &Account, fresh: &[Message]) {
    if fresh.is_empty() {
        return;
    }
    let s = settings(app);
    let space = account.space.as_ref().map_or("", SpaceId::as_str);
    let rule = s.get("mailNotify").and_then(|m| m.get(space)).and_then(|v| v.as_str()).unwrap_or("All email");
    if rule == "Off" || crate::notices::quiet(app) {
        return;
    }
    let people = rule == "Important people only";
    let mail = fresh
        .iter()
        .filter(|m| m.unread && !m.muted && (!people || m.stack == timestack_core::mail::Stack::People))
        .map(|m| timestack_core::mailnotify::NewMail {
            id: m.id.clone(),
            from: m.from.label().to_owned(),
            subject: m.subject.clone(),
            date: m.date,
        })
        .collect();
    crate::notices::new_mail(mail);
}

static WATCHING: Mutex<Option<HashSet<String>>> = Mutex::new(None);

/// Keeps one IDLE connection per IMAP account, syncing when mail arrives;
/// none for an account synced only when asked.
fn ensure_watcher(app: &AppHandle, account: &Account) {
    if account.manual {
        return;
    }
    let Ok(mut w) = WATCHING.lock() else { return };
    if !w.get_or_insert_with(HashSet::new).insert(account.id.to_string()) {
        return;
    }
    let app = app.clone();
    let id = account.id.clone();
    tauri::async_runtime::spawn(async move {
        while let Some(account) =
            with_store(&app, |s| s.accounts()).ok().and_then(|a| a.into_iter().find(|a| a.id == id && !a.manual))
        {
            let Ok(pw) = password(&app, &account) else { break };
            let Ok(server) = imap::Server::parse(&account.url) else { break };
            match imap::wait_for_mail(&server, account.sign_in_name(), &pw, Duration::from_secs(25 * 60)).await {
                Ok(true) => {
                    let _ = crate::sync::sync_account(&app, account).await;
                }
                Ok(false) => {}
                Err(e) => {
                    tracing::debug!("idle: {e}");
                    tokio::time::sleep(Duration::from_secs(120)).await;
                }
            }
        }
        if let Ok(mut w) = WATCHING.lock() {
            w.get_or_insert_with(HashSet::new).remove(id.as_str());
        }
    });
}

/// Wakes the outbox worker before its next turn.
static WAKE: std::sync::LazyLock<tokio::sync::Notify> = std::sync::LazyLock::new(tokio::sync::Notify::new);

/// Starts the outbox worker: it looks every 2 seconds, and at once when a
/// message is queued with no Undo time or sent now.
pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            send_due(&app).await;
            let _ = tokio::time::timeout(Duration::from_secs(2), WAKE.notified()).await;
        }
    });
}

/// Connects to an IMAP account and signs in.
pub(crate) async fn connect(app: &AppHandle, account: &Account) -> Result<Conn, String> {
    let server = imap::Server::parse(&account.url).map_err(|e| e.to_string())?;
    imap::connect(&server, account.sign_in_name(), &password(app, account)?).await.map_err(|e| e.to_string())
}

/// Where a folder's sync place is kept: `<UIDVALIDITY>|<last UID>`.
fn place_key(account: &Account, path: &str) -> String {
    format!("imap:{}:{path}", account.id)
}

/// Reads a folder's sync place.
fn place_of(stored: &str) -> Option<(u32, u32)> {
    let (validity, last) = stored.split_once('|')?;
    Some((validity.parse().ok()?, last.parse().ok()?))
}

/// Whether the UIDs kept here are still the folder's: a new UIDVALIDITY
/// gives them to other emails.
fn same_uids(stored: Option<&str>, validity: u32) -> bool {
    stored.and_then(place_of).is_none_or(|(known, _)| known == validity)
}

/// Selects a folder to change emails in it, once sure that their UIDs still
/// name the same emails.
pub(crate) async fn select_known(app: &AppHandle, account: &Account, conn: &mut Conn, path: &str) -> Result<(), String> {
    let validity = conn.select(path).await.map_err(|e| e.to_string())?;
    let stored = with_store(app, |s| s.meta(&place_key(account, path)))?;
    if same_uids(stored.as_deref(), validity) {
        return Ok(());
    }
    Err(format!("{path} was rebuilt on the mail server, so nothing was changed there. Use Refresh in Mail, then try again."))
}

#[cfg(test)]
mod tests {
    use super::{Period, same_uids};

    #[test]
    fn syncs_read_at_most_90_days_and_all_mail_has_no_first_day() {
        let of = |name| Period::named(Some(name));
        assert_eq!(Period::named(None), of("90"), "90 days unless set");
        assert_eq!(["30", "90", "365", "all"].map(|n| of(n).synced().0), [30, 90, 90, 90].map(Some), "on their own");
        assert_eq!((of("all").imap().as_str(), of("all").gmail().as_str()), ("01-Jan-1970", ""), "all of it");
        assert_eq!(of("all").graph(), "1970-01-01T00:00:00Z", "Outlook");
        assert_eq!(of("365").gmail(), "newer_than:365d", "a year");
        assert_eq!((of("365").shorter(of("90")), of("all").shorter(of("365"))), (of("90"), of("365")), "the shorter one");
        assert_eq!(of("all").shorter(of("all")), of("all"), "all of both");
    }

    #[test]
    fn uids_of_a_rebuilt_folder_are_not_used() {
        assert!(same_uids(Some("7|120"), 7), "the folder as it was read");
        assert!(!same_uids(Some("7|120"), 8), "rebuilt: its UIDs name other emails");
        assert!(same_uids(None, 8), "its first read has not been kept yet");
    }
}
