//! Mail accounts in the app: IMAP sync of the standard folders, the
//! screener, notifications for new mail, actions sent to the server, the
//! outbox (Undo send, Send later) and IDLE watchers.
//!
//! Feature doc: docs/features/14-mail-accounts-and-reading.md, 15-mail-writing.md,
//! 16-mail-organizing.md, 18-screener.md, 19-attachments.md

use std::collections::{HashMap, HashSet};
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
use timestack_mail::{clean, extract, smtp, stacks};
use timestack_store::Outgoing;

use crate::app::AppState;
use crate::sync::with_store;

/// The folders TimeStack keeps.
const ROLES: [&str; 6] = ["inbox", "sent", "drafts", "archive", "trash", "spam"];

fn settings(app: &AppHandle) -> serde_json::Value {
    with_store(app, |s| s.settings()).unwrap_or_default()
}

fn password(app: &AppHandle, account: &Account) -> Result<String, String> {
    let state = app.state::<AppState>();
    state
        .secrets
        .get(&account.secret_key())
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "The password is missing; remove the account and add it again.".to_owned())
}

fn offline_days(app: &AppHandle) -> i64 {
    match settings(app).get("offlineMail").and_then(|v| v.as_str()) {
        Some("30") => 30,
        Some("365") => 365,
        Some("all") => 3650,
        _ => 90,
    }
}

/// Adds an IMAP mailbox after checking that it signs in.
pub async fn add_imap(
    app: &AppHandle,
    name: String,
    address: String,
    pw: String,
    imap_url: String,
    smtp_url: String,
    space: Option<SpaceId>,
) -> Result<Account, String> {
    let server = imap::Server::parse(imap_url.trim()).map_err(|e| e.to_string())?;
    smtp::Server::parse(smtp_url.trim()).map_err(|e| e.to_string())?;
    let mut conn = imap::connect(&server, address.trim(), &pw).await.map_err(|e| e.to_string())?;
    conn.logout().await;
    let account = Account {
        id: Id::generate().map_err(|e| e.to_string())?,
        kind: AccountKind::Imap,
        name: if name.trim().is_empty() { address.trim().to_owned() } else { name.trim().to_owned() },
        url: imap_url.trim().to_owned(),
        user: address.trim().to_lowercase(),
        space,
        synced: 0,
        error: None,
        mail: true,
        smtp: smtp_url.trim().to_owned(),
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

fn path_of(app: &AppHandle, account: &Account, role: &str) -> Option<String> {
    folders(app, account).into_iter().find(|(_, r)| r == role).map(|(p, _)| p)
}

fn message_from(account: &Account, role: &str, path: &str, uid: u32, p: &Parsed, seen: bool, flagged: bool) -> (Message, String) {
    let tz = TimeZone::system();
    let today = jiff::ZonedDateTime::now().date();
    let stack = stacks::classify(p);
    let html = if p.html.is_empty() { clean::text_to_html(&p.text) } else { clean::clean(&p.html) };
    let m = Message {
        id: Id::from_string(item_id(&CalendarId::new(account.id.as_str()), &format!("{path}/{uid}"))),
        account: account.id.clone(),
        folder: role.to_owned(),
        remote: format!("{path}\n{uid}"),
        thread: if p.thread.is_empty() { format!("{path}/{uid}") } else { p.thread.clone() },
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
        screened: false,
        snoozed: None,
        tasked: false,
        attachments: p.attachments.clone(),
        unsubscribe: p.unsubscribe.clone(),
        images: clean::has_remote_images(&html),
        suggestion: extract::suggest(p, &tz, today),
        needs_reply: role == "inbox" && stacks::needs_reply(p, stack, std::slice::from_ref(&account.user)),
        in_reply_to: p.in_reply_to.clone(),
    };
    (m, html)
}

/// One sync of an IMAP account.
pub async fn sync_imap(app: &AppHandle, account: &Account) -> Result<usize, String> {
    let server = imap::Server::parse(&account.url).map_err(|e| e.to_string())?;
    let mut conn = imap::connect(&server, &account.user, &password(app, account)?).await.map_err(|e| e.to_string())?;
    let all = conn.folders().await.map_err(|e| e.to_string())?;
    let list: Vec<(String, String)> = all.iter().map(|f| (f.path.clone(), f.role.clone())).collect();
    with_store(app, |s| s.set_meta(&folder_key(account), Some(&serde_json::to_string(&list).unwrap_or_default())))?;
    let since = jiff::ZonedDateTime::now()
        .date()
        .saturating_sub(jiff::Span::new().days(offline_days(app)))
        .strftime("%d-%b-%Y")
        .to_string();
    let screener_on = settings(app).get("screener").and_then(|v| v.as_bool()).unwrap_or(true);
    let mut total = 0;
    let mut fresh_inbox: Vec<Message> = Vec::new();
    for role in ROLES {
        let Some(f) = all.iter().find(|f| f.role == role) else { continue };
        let result = sync_folder(app, account, &mut conn, &f.path, role, &since, screener_on).await;
        match result {
            Ok((n, fresh)) => {
                total += n;
                if role == "inbox" {
                    fresh_inbox = fresh;
                }
            }
            Err(e) => tracing::warn!(folder = %f.path, "mail sync: {e}"),
        }
    }
    conn.logout().await;
    notify_new(app, account, &fresh_inbox);
    ensure_watcher(app, account);
    Ok(total)
}

async fn sync_folder(
    app: &AppHandle,
    account: &Account,
    conn: &mut Conn,
    path: &str,
    role: &str,
    since: &str,
    screener_on: bool,
) -> Result<(usize, Vec<Message>), String> {
    let key = format!("imap:{}:{path}", account.id);
    let validity = conn.select(path).await.map_err(|e| e.to_string())?;
    let stored: Option<(u32, u32)> = with_store(app, |s| s.meta(&key))?
        .and_then(|v| v.split_once('|').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))));
    let first = stored.is_none();
    let mut last = match stored {
        Some((v, l)) if v == validity => l,
        Some(_) => {
            // The folder was rebuilt on the server: read it again.
            with_store(app, |s| {
                for (id, _) in s.message_places(&account.id, role)? {
                    s.delete_message(&id)?;
                }
                Ok(())
            })?;
            0
        }
        None => 0,
    };
    let uids = conn.new_uids(last, since).await.map_err(|e| e.to_string())?;
    let mut fresh = Vec::new();
    for chunk in uids.chunks(20) {
        for f in conn.fetch(chunk, true).await.map_err(|e| e.to_string())? {
            last = last.max(f.uid);
            let Some(raw) = f.raw.as_deref() else { continue };
            let Some(p) = parse::parse(raw) else { continue };
            let (mut m, html) = message_from(account, role, path, f.uid, &p, f.seen, f.flagged);
            match role {
                "sent" => {
                    with_store(app, |s| {
                        for c in m.to.iter().chain(&m.cc) {
                            s.allow_if_new(&c.address)?;
                        }
                        Ok(())
                    })?;
                }
                "inbox" if first => with_store(app, |s| s.allow_if_new(&m.from.address))?,
                "inbox" => {
                    let verdict = with_store(app, |s| s.sender_verdict(&m.from.address))?;
                    if verdict.as_deref() == Some("block") {
                        if let Some(trash) = path_of(app, account, "trash") {
                            let _ = conn.move_to(f.uid, &trash).await;
                            conn.select(path).await.map_err(|e| e.to_string())?;
                        }
                        continue;
                    }
                    m.screened = screener_on && verdict.is_none() && m.from.address != account.user;
                }
                _ => {}
            }
            let saved = with_store(app, |s| s.put_message(&m, &html, &p.text, Some(raw)))?;
            if role == "inbox" && !first {
                fresh.push(saved);
            }
        }
    }
    with_store(app, |s| s.set_meta(&key, Some(&format!("{validity}|{last}"))))?;
    // Flags and removals for what is kept here.
    let places = with_store(app, |s| s.message_places(&account.id, role))?;
    let mine: Vec<(Id, u32, bool)> = places
        .iter()
        .filter_map(|(id, remote)| {
            let (p, u) = remote.split_once('\n')?;
            Some((id.clone(), u.parse().ok()?, p == path))
        })
        .collect();
    if let Some(min) = mine.iter().filter(|(_, _, here)| *here).map(|(_, u, _)| *u).min() {
        let now: HashMap<u32, imap::Fetched> =
            conn.flags_from(min).await.map_err(|e| e.to_string())?.into_iter().map(|f| (f.uid, f)).collect();
        with_store(app, |s| {
            for (id, uid, here) in &mine {
                match (here, now.get(uid)) {
                    (false, _) | (true, None) => s.delete_message(id)?,
                    (true, Some(f)) => {
                        if let Some(mut m) = s.message(id)?
                            && (m.unread == f.seen || m.starred != f.flagged)
                        {
                            m.unread = !f.seen;
                            m.starred = f.flagged;
                            s.update_message(&m)?;
                        }
                    }
                }
            }
            Ok(())
        })?;
    }
    Ok((uids.len(), fresh))
}

fn notify_new(app: &AppHandle, account: &Account, fresh: &[Message]) {
    let s = settings(app);
    let agent = app.state::<AppState>().agent_settings();
    let space = account.space.as_ref().map_or("", SpaceId::as_str);
    let rule = s.get("mailNotify").and_then(|m| m.get(space)).and_then(|v| v.as_str()).unwrap_or("All email").to_owned();
    if rule == "Off" {
        return;
    }
    let now = jiff::ZonedDateTime::now();
    let minute = u16::try_from(i32::from(now.hour()) * 60 + i32::from(now.minute())).unwrap_or(0);
    if agent.quiet && timestack_core::reminders::in_quiet(minute, agent.quiet_from, agent.quiet_to) {
        return;
    }
    for m in fresh.iter().filter(|m| m.unread && !m.screened && !m.muted).take(3) {
        if rule == "Important people only" && m.stack != timestack_core::mail::Stack::People {
            continue;
        }
        let xml = crate::reminders::timestack_win_xml(
            m.from.label(),
            &m.subject,
            &format!("timestack://mail/{}", m.id),
            &[],
            !agent.sound,
        );
        crate::reminders::show(app, xml);
    }
}

static WATCHING: Mutex<Option<HashSet<String>>> = Mutex::new(None);

/// Keeps one IDLE connection per IMAP account, syncing when mail arrives.
fn ensure_watcher(app: &AppHandle, account: &Account) {
    let Ok(mut w) = WATCHING.lock() else { return };
    if !w.get_or_insert_with(HashSet::new).insert(account.id.to_string()) {
        return;
    }
    let app = app.clone();
    let id = account.id.clone();
    tauri::async_runtime::spawn(async move {
        while let Some(account) = with_store(&app, |s| s.accounts()).ok().and_then(|a| a.into_iter().find(|a| a.id == id)) {
            let Ok(pw) = password(&app, &account) else { break };
            let Ok(server) = imap::Server::parse(&account.url) else { break };
            match imap::wait_for_mail(&server, &account.user, &pw, Duration::from_secs(25 * 60)).await {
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

/// Starts the outbox worker.
pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            send_due(&app).await;
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
    });
}

async fn send_due(app: &AppHandle) {
    let Ok(due) = with_store(app, |s| s.due_mail(now_ms())) else { return };
    for o in due {
        let result = send_one(app, &o).await;
        match result {
            Ok(()) => {
                let _ = with_store(app, |s| s.unqueue_mail(&o.id));
                let _ = app.emit("mail-sent", &o.id);
            }
            Err(e) => {
                tracing::warn!("sending failed: {e}");
                // Try again in a minute; the window shows the problem.
                let _ = with_store(app, |s| {
                    s.unqueue_mail(&o.id)?;
                    s.queue_mail(&Outgoing { send_at: now_ms() + 60_000, ..o.clone() })
                });
                let _ = app.emit("mail-error", e.clone());
            }
        }
        let _ = app.emit("data-changed", ());
    }
}

async fn send_one(app: &AppHandle, o: &Outgoing) -> Result<(), String> {
    let account = with_store(app, |s| s.accounts())?
        .into_iter()
        .find(|a| a.id.as_str() == o.account)
        .ok_or_else(|| "The account is gone.".to_owned())?;
    match account.kind {
        AccountKind::Imap => {
            let pw = password(app, &account)?;
            let server = smtp::Server::parse(&account.smtp).map_err(|e| e.to_string())?;
            smtp::send(&server, &account.user, &pw, &o.sender, &o.recipients, &o.raw).await.map_err(|e| e.to_string())?;
            let host = server.host.to_lowercase();
            if !(host.contains("gmail") || host.contains("office365") || host.contains("outlook"))
                && let Some(sent) = path_of(app, &account, "sent")
            {
                let imap_server = imap::Server::parse(&account.url).map_err(|e| e.to_string())?;
                if let Ok(mut conn) = imap::connect(&imap_server, &account.user, &pw).await {
                    let _ = conn.append(&sent, &o.raw, true).await;
                    conn.logout().await;
                }
            }
            Ok(())
        }
        _ => Err("Sending from this account arrives with Gmail and Outlook mail.".to_owned()),
    }
}

/// A draft from the window.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftIn {
    /// The account to send from.
    pub account: Id,
    /// Recipients, as typed.
    pub to: String,
    /// Copied, as typed.
    #[serde(default)]
    pub cc: String,
    /// Subject.
    pub subject: String,
    /// HTML body.
    pub html: String,
    /// The message this answers.
    #[serde(default)]
    pub in_reply_to: String,
    /// Send at this time (Unix ms) instead of now.
    #[serde(default)]
    pub send_at: Option<i64>,
    /// Files.
    #[serde(default)]
    pub files: Vec<FileIn>,
    /// An invitation answer to attach.
    #[serde(default)]
    pub calendar: Option<String>,
}

/// A file attached in the window.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct FileIn {
    /// File name.
    pub name: String,
    /// Media type.
    pub mime: String,
    /// Bytes.
    pub data: Vec<u8>,
}

/// Puts a draft in the outbox; it is sent after the Undo time or at
/// `send_at`. Returns the outbox ID.
pub fn queue(app: &AppHandle, d: &DraftIn) -> Result<String, String> {
    let account = with_store(app, |s| s.accounts())?
        .into_iter()
        .find(|a| a.id == d.account)
        .ok_or_else(|| "Pick the account to send from.".to_owned())?;
    let draft = Draft {
        from: Contact { name: String::new(), address: account.user.clone() },
        to: compose::contacts(&d.to),
        cc: compose::contacts(&d.cc),
        subject: d.subject.clone(),
        html: d.html.clone(),
        in_reply_to: d.in_reply_to.clone(),
        attachments: d.files.iter().map(|f| (f.name.clone(), f.mime.clone(), f.data.clone())).collect(),
        calendar: d.calendar.clone(),
    };
    let id = Id::generate().map_err(|e| e.to_string())?.to_string();
    let domain = account.user.split('@').nth(1).unwrap_or("timestack.local");
    let raw = compose::build(&draft, &format!("{}@{domain}", id.to_lowercase())).map_err(|e| e.to_string())?;
    let undo = settings(app).get("undoSecs").and_then(serde_json::Value::as_i64).unwrap_or(10);
    let send_at = d.send_at.unwrap_or(0).max(now_ms() + undo * 1000);
    let mut stored = d.clone();
    stored.files.clear();
    let o = Outgoing {
        id: id.clone(),
        account: account.id.to_string(),
        send_at,
        sender: account.user.clone(),
        recipients: compose::recipients(&draft),
        draft: serde_json::to_string(&stored).map_err(|e| e.to_string())?,
        raw,
    };
    with_store(app, |s| s.queue_mail(&o))?;
    Ok(id)
}

/// Applies an action to messages, here and on the server: `read`, `unread`,
/// `star`, `unstar`, `archive`, `trash`, `spam`, `inbox`, and the ones kept
/// in TimeStack: `pin`, `unpin`, `mute`, `unmute`, `snooze:<ms>`, `unsnooze`.
pub async fn action(app: &AppHandle, ids: &[Id], act: &str) -> Result<(), String> {
    let mut by_account: HashMap<String, Vec<Message>> = HashMap::new();
    for id in ids {
        if let Some(m) = with_store(app, |s| s.message(id))? {
            by_account.entry(m.account.to_string()).or_default().push(m);
        }
    }
    let accounts = with_store(app, |s| s.accounts())?;
    for (acct, msgs) in by_account {
        let Some(account) = accounts.iter().find(|a| a.id.as_str() == acct) else { continue };
        let server_side = matches!(act, "read" | "unread" | "star" | "unstar" | "archive" | "trash" | "spam" | "inbox");
        let mut conn = if server_side && account.kind == AccountKind::Imap {
            let server = imap::Server::parse(&account.url).map_err(|e| e.to_string())?;
            Some(imap::connect(&server, &account.user, &password(app, account)?).await.map_err(|e| e.to_string())?)
        } else {
            None
        };
        for mut m in msgs {
            let (path, uid) =
                m.remote.split_once('\n').map(|(p, u)| (p.to_owned(), u.parse::<u32>().unwrap_or(0))).unwrap_or_default();
            let target = match act {
                "archive" | "trash" | "spam" | "inbox" => {
                    Some(path_of(app, account, act).ok_or_else(|| format!("{} has no {act} folder.", account.name))?)
                }
                _ => None,
            };
            if let Some(c) = conn.as_mut() {
                c.select(&path).await.map_err(|e| e.to_string())?;
                match act {
                    "read" => c.set_flag(uid, true, "\\Seen").await,
                    "unread" => c.set_flag(uid, false, "\\Seen").await,
                    "star" => c.set_flag(uid, true, "\\Flagged").await,
                    "unstar" => c.set_flag(uid, false, "\\Flagged").await,
                    _ => match &target {
                        Some(t) => c.move_to(uid, t).await,
                        None => Ok(()),
                    },
                }
                .map_err(|e| e.to_string())?;
            }
            match act {
                "read" => m.unread = false,
                "unread" => m.unread = true,
                "star" => m.starred = true,
                "unstar" => m.starred = false,
                "archive" | "trash" | "spam" | "inbox" => {
                    m.folder = act.to_owned();
                    m.screened = false;
                }
                "pin" => m.pinned = true,
                "unpin" => m.pinned = false,
                "mute" => m.muted = true,
                "unmute" => m.muted = false,
                "unsnooze" => m.snoozed = None,
                other => {
                    if let Some(ms) = other.strip_prefix("snooze:").and_then(|v| v.parse::<i64>().ok()) {
                        m.snoozed = Some(ms);
                    }
                }
            }
            with_store(app, |s| s.update_message(&m))?;
        }
        if let Some(mut c) = conn {
            c.logout().await;
        }
    }
    Ok(())
}

/// Allows or blocks the sender of a screened message.
pub async fn screen(app: &AppHandle, id: &Id, verdict: &str) -> Result<(), String> {
    let m = with_store(app, |s| s.message(id))?.ok_or_else(|| "That email is gone.".to_owned())?;
    with_store(app, |s| s.set_sender(&m.from.address, if verdict == "allow" { "allow" } else { "block" }))?;
    let same: Vec<Message> = with_store(app, |s| {
        s.messages(&timestack_store::MailQuery { folder: "screener".into(), limit: 1000, ..Default::default() })
    })?
    .into_iter()
    .filter(|x| x.from.address == m.from.address)
    .collect();
    if verdict == "allow" {
        with_store(app, |s| {
            for mut x in same.clone() {
                x.screened = false;
                s.update_message(&x)?;
            }
            Ok(())
        })?;
        Ok(())
    } else {
        let ids: Vec<Id> = same.into_iter().map(|x| x.id).collect();
        action(app, &ids, "trash").await
    }
}
