//! Mail accounts in the app: IMAP sync of the standard folders, the
//! notifications for new mail, actions sent to the server, the
//! outbox (Undo send, Send later) and IDLE watchers.
//!
//! Feature doc: docs/features/14-mail-accounts-and-reading.md, 15-mail-writing.md,
//! 16-mail-organizing.md, 19-attachments.md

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
use timestack_mail::{clean, extract, gmail, graph, rules, smtp, stacks};
use timestack_store::{Outgoing, Place};

use crate::app::AppState;
use crate::mark::{self, Copies, Mark};
use crate::sync::with_store;

/// The folders TimeStack keeps.
const ROLES: [&str; 6] = ["inbox", "sent", "drafts", "archive", "trash", "spam"];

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
    let before = jiff::Timestamp::now().as_millisecond() - offline_days(app) * 86_400_000;
    with_store(app, |s| s.prune_mail(before))
}

fn offline_days(app: &AppHandle) -> i64 {
    match settings(app).get("offlineMail").and_then(|v| v.as_str()) {
        Some("30") => 30,
        Some("365") => 365,
        Some("all") => 3650,
        _ => 90,
    }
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
    let mut account =
        with_store(app, |s| s.accounts())?.into_iter().find(|a| &a.id == id).ok_or_else(|| "The account is gone.".to_owned())?;
    if account.kind != AccountKind::Imap {
        return Err("Other addresses are for mailboxes added with a password.".to_owned());
    }
    account.aliases = other_addresses(text, &account.user)?;
    with_store(app, |s| s.put_account(&account))?;
    Ok(account)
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
        id: Id::from_string(item_id(&CalendarId::new(account.id.as_str()), key)),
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

/// What a sync of an IMAP account has done so far, kept when it ends early.
#[derive(Default)]
struct Progress {
    /// Messages read, changed or removed.
    changed: usize,
    /// New messages in the inbox, for the notifications.
    fresh: Vec<Message>,
}

/// One sync of an IMAP account.
pub async fn sync_imap(app: &AppHandle, account: &Account) -> Result<usize, String> {
    let mut done = Progress::default();
    let ended = sync_folders(app, account, &mut done).await;
    // What was read before an error is not read again, so it is announced now.
    notify_new(app, account, &done.fresh);
    match ended {
        Ok(()) => {
            // After an error these wait for the account's next sync: they need the server too.
            run_pending(app, &account.id).await;
            ensure_watcher(app, account);
            Ok(done.changed)
        }
        Err(e) => {
            if done.changed > 0 {
                let _ = app.emit("data-changed", ());
            }
            Err(e)
        }
    }
}

/// Reads the standard folders. A dropped connection is opened again once,
/// and the folder goes on from where it stopped; a second drop, or a server
/// that stopped answering, ends the sync.
async fn sync_folders(app: &AppHandle, account: &Account, done: &mut Progress) -> Result<(), String> {
    let server = imap::Server::parse(&account.url).map_err(|e| e.to_string())?;
    let pw = password(app, account)?;
    let mut conn = imap::connect(&server, account.sign_in_name(), &pw).await.map_err(|e| e.to_string())?;
    let all = conn.folders().await.map_err(|e| e.to_string())?;
    let list: Vec<(String, String)> = all.iter().map(|f| (f.path.clone(), f.role.clone())).collect();
    with_store(app, |s| s.set_meta(&folder_key(account), Some(&serde_json::to_string(&list).unwrap_or_default())))?;
    let since = jiff::ZonedDateTime::now()
        .date()
        .saturating_sub(jiff::Span::new().days(offline_days(app)))
        .strftime("%d-%b-%Y")
        .to_string();
    let mut reconnected = false;
    let mut inbox = Ok(());
    for role in ROLES {
        let Some(f) = all.iter().find(|f| f.role == role) else { continue };
        let mut result = sync_folder(app, account, &mut conn, &f.path, role, &since, done).await;
        if let Err(e) = &result
            && conn.lost()
            && !conn.stalled()
            && !reconnected
        {
            tracing::info!(folder = %f.path, "mail sync: connecting again: {e}");
            reconnected = true;
            conn = imap::connect(&server, account.sign_in_name(), &pw).await.map_err(|e| e.to_string())?;
            result = sync_folder(app, account, &mut conn, &f.path, role, &since, done).await;
        }
        match result {
            Ok(()) => {}
            // The other folders would fail or wait too, so the sync ends here
            // and the account shows why.
            Err(e) if conn.lost() => return Err(e),
            Err(e) => {
                tracing::warn!(folder = %f.path, "mail sync: {e}");
                // Without its inbox the mailbox is not synced; the others are still read.
                if role == "inbox" {
                    inbox = Err(e);
                }
            }
        }
    }
    conn.logout().await;
    inbox
}

/// Rules and automatic replies for an incoming message: the message to
/// store, and the server actions its rules ask for.
fn intake(app: &AppHandle, account: &Account, mut m: Message, p: &Parsed, role: &str) -> (Box<Message>, Vec<String>) {
    let mut actions = Vec::new();
    // A public key the sender sent along (Autocrypt), kept for encrypting replies.
    if let Some(key) = &p.autocrypt
        && role != "sent"
        && !account.sends_from(&m.from.address)
    {
        crate::secure::remember_autocrypt(app, &m.from.address, key, m.date);
    }
    if role == "inbox" {
        auto_reply(app, account, &m, p);
        let rules: Vec<rules::Rule> =
            settings(app).get("mailRules").and_then(|r| serde_json::from_value(r.clone()).ok()).unwrap_or_default();
        let (acts, stack, mute) = rules::apply(&rules, &m);
        if let Some(st) = stack {
            m.stack = st;
        }
        m.muted |= mute;
        actions = acts;
    }
    (Box::new(m), actions)
}

/// What rules ask for, until the account's sync has read its mail: the
/// account, the message and the action. Accounts sync at the same time, and
/// each runs only its own.
static PENDING: Mutex<Vec<(Id, Id, String)>> = Mutex::new(Vec::new());

fn pending_actions(account: &Id, id: &Id, actions: Vec<String>) {
    if let Ok(mut p) = PENDING.lock() {
        p.extend(actions.into_iter().map(|a| (account.clone(), id.clone(), a)));
    }
}

async fn run_pending(app: &AppHandle, account: &Id) {
    let list: Vec<(Id, Id, String)> =
        PENDING.lock().map(|mut p| p.extract_if(.., |(of, _, _)| of == account).collect()).unwrap_or_default();
    for (_, id, act) in list {
        if let Err(e) = action(app, std::slice::from_ref(&id), &act).await {
            tracing::warn!("rule {act}: {e}");
        }
    }
}

/// While automatic replies are on for this IMAP mailbox, answers a person's
/// first email in the period (Gmail and Outlook answer on their servers).
fn auto_reply(app: &AppHandle, account: &Account, m: &Message, p: &Parsed) {
    if account.kind != AccountKind::Imap
        || p.list
        || account.sends_from(&m.from.address)
        || m.stack != timestack_core::mail::Stack::People
    {
        return;
    }
    let s = settings(app);
    let Some(ooo) = s.get("ooo").filter(|o| o.get("on").and_then(serde_json::Value::as_bool) == Some(true)) else { return };
    let today = jiff::ZonedDateTime::now().date().to_string();
    let field = |k: &str| ooo.get(k).and_then(|v| v.as_str()).unwrap_or_default().to_owned();
    let (from, to, text) = (field("from"), field("to"), field("msg"));
    if (!from.is_empty() && today < from) || (!to.is_empty() && today > to) {
        return;
    }
    if ooo.get("mbs").and_then(|b| b.get(account.id.as_str())).and_then(serde_json::Value::as_bool) == Some(false) {
        return;
    }
    let key = format!("ooo:{}:{}:{from}", account.id, m.from.address);
    if with_store(app, |st| st.meta(&key)).ok().flatten().is_some() {
        return;
    }
    let draft = DraftIn {
        account: account.id.clone(),
        from: my_address(account, m),
        from_name: name_of(app, &account.id),
        to: m.from.address.clone(),
        cc: String::new(),
        subject: format!("Automatic reply: {}", m.subject),
        html: format!("<p>{}</p>", text.replace('&', "&amp;").replace('<', "&lt;").replace('\n', "<br>")),
        in_reply_to: m.message_id.clone(),
        send_at: None,
        files: Vec::new(),
        calendar: None,
        encrypt: false,
        sign: false,
        follow_up: None,
    };
    if queue(app, &draft).is_ok() {
        let _ = with_store(app, |st| st.set_meta(&key, Some("1")));
    }
}

fn mail_since(app: &AppHandle) -> (i64, String) {
    let days = offline_days(app);
    let date = jiff::ZonedDateTime::now().date().saturating_sub(jiff::Span::new().days(days));
    (days, format!("{date}T00:00:00Z"))
}

/// One sync of a Gmail mailbox: everything from the offline period the first
/// time, then the changes since the last history ID.
pub async fn sync_gmail(app: &AppHandle, account: &Account) -> Result<usize, String> {
    let token = crate::providers::access_token(app, account).await?;
    let c = gmail::Client::with_http(crate::net::mail(app), &token, &crate::providers::mail_base(account.kind));
    let key = format!("gmail:{}", account.id);
    let stored = with_store(app, |s| s.meta(&key))?;
    let changes = match &stored {
        Some(h) => c.history(h).await.map_err(|e| e.to_string())?,
        None => None,
    };
    let (ids, deleted, relabeled, next, first) = match changes {
        Some(ch) => (ch.added, ch.deleted, ch.relabeled, ch.history_id, false),
        None => {
            let (_, hid) = c.profile().await.map_err(|e| e.to_string())?;
            let (days, _) = mail_since(app);
            (
                c.list(&format!("newer_than:{days}d"), 2000).await.map_err(|e| e.to_string())?,
                Vec::new(),
                Vec::new(),
                hid,
                stored.is_none(),
            )
        }
    };
    let local = |gid: &str| Id::from_string(item_id(&CalendarId::new(account.id.as_str()), gid));
    let mut fresh = Vec::new();
    for gid in &ids {
        let Ok((g, raw)) = c.get_raw(gid).await else { continue };
        let Some(p) = parse::parse(&raw) else { continue };
        let role = g.folder();
        let (m, html) = message_from(account, role, gid, gid.clone(), &p, !g.unread(), g.starred());
        let (m, actions) = intake(app, account, m, &p, role);
        let saved = with_store(app, |s| s.put_message(&m, &html, &p.text, Some(&raw)))?;
        if role == "inbox" && !first {
            fresh.push(saved);
        }
        pending_actions(&account.id, &m.id, actions);
    }
    for gid in &deleted {
        with_store(app, |s| s.delete_message(&local(gid)))?;
    }
    for gid in &relabeled {
        let (id, read_at) = (local(gid), now_ms());
        let Ok(g) = c.labels(gid).await else { continue };
        with_store(app, |s| {
            // Changed here while its labels were on their way: that change comes with the next sync.
            if touched_since(&id, read_at) {
                return Ok(0);
            }
            s.change_messages(std::slice::from_ref(&id), |m| {
                g.folder().clone_into(&mut m.folder);
                m.unread = g.unread();
                m.starred = g.starred();
            })
        })?;
    }
    if !next.is_empty() {
        with_store(app, |s| s.set_meta(&key, Some(&next)))?;
    }
    notify_new(app, account, &fresh);
    run_pending(app, &account.id).await;
    Ok(ids.len() + deleted.len() + relabeled.len())
}

/// One sync of an Outlook mailbox: each well-known folder through its delta link.
pub async fn sync_graph(app: &AppHandle, account: &Account) -> Result<usize, String> {
    let token = crate::providers::access_token(app, account).await?;
    let c = graph::Client::with_http(crate::net::mail(app), &token, &crate::providers::mail_base(account.kind));
    let (_, since) = mail_since(app);
    let local = |oid: &str| Id::from_string(item_id(&CalendarId::new(account.id.as_str()), oid));
    let mut total = 0;
    let mut fresh = Vec::new();
    for (wk, role) in graph::FOLDERS {
        let key = format!("graphmail:{}:{wk}", account.id);
        let link = with_store(app, |s| s.meta(&key))?;
        let first = link.is_none();
        // Changes read from here on are older than what you change meanwhile. Those are left
        // alone, and the same changes are read again next time, so none is missed.
        let (read_at, mut again) = (now_ms(), false);
        let delta = match c.delta(wk, &since, link.as_deref()).await {
            Ok(d) => d,
            Err(e) if e.to_string() == "410" => c.delta(wk, &since, None).await.map_err(|e| e.to_string())?,
            Err(e) => {
                tracing::warn!(folder = wk, "outlook mail: {e}");
                continue;
            }
        };
        total += delta.changed.len() + delta.removed.len();
        for oid in &delta.removed {
            with_store(app, |s| s.delete_message(&local(oid)))?;
        }
        for ms in &delta.changed {
            let id = local(&ms.id);
            let known = with_store(app, |s| {
                if s.message(&id)?.is_none() {
                    return Ok(false);
                }
                if touched_since(&id, read_at) {
                    again = true;
                    return Ok(true);
                }
                s.change_messages(std::slice::from_ref(&id), |m| {
                    m.unread = !ms.is_read;
                    m.starred = ms.flagged();
                    role.clone_into(&mut m.folder);
                })?;
                Ok(true)
            })?;
            if known {
                continue;
            }
            let Ok(raw) = c.mime(&ms.id).await else { continue };
            let Some(p) = parse::parse(&raw) else { continue };
            let (m, html) = message_from(account, role, &ms.id, ms.id.clone(), &p, ms.is_read, ms.flagged());
            let (m, actions) = intake(app, account, m, &p, role);
            let saved = with_store(app, |s| s.put_message(&m, &html, &p.text, Some(&raw)))?;
            if role == "inbox" && !first {
                fresh.push(saved);
            }
            pending_actions(&account.id, &m.id, actions);
        }
        if !again {
            with_store(app, |s| s.set_meta(&key, Some(&delta.link)))?;
        }
    }
    notify_new(app, account, &fresh);
    run_pending(app, &account.id).await;
    Ok(total)
}

/// When the read and star flags of each message were last changed here
/// (`touch`), so a sync that read the server's flags before that does not put
/// the old ones back. Kept in memory for ten minutes.
#[derive(Default)]
struct Touched(HashMap<String, i64>);

impl Touched {
    const KEEP_MS: i64 = 10 * 60_000;

    fn touch<'a>(&mut self, ids: impl IntoIterator<Item = &'a str>, at: i64) {
        self.0.retain(|_, t| at - *t < Self::KEEP_MS);
        self.0.extend(ids.into_iter().map(|id| (id.to_owned(), at)));
    }

    /// Whether the message was changed here at or after `at`.
    fn since(&self, id: &str, at: i64) -> bool {
        self.0.get(id).is_some_and(|t| *t >= at)
    }
}

static TOUCHED: std::sync::LazyLock<Mutex<Touched>> = std::sync::LazyLock::new(|| Mutex::new(Touched::default()));

fn touch(ids: &[Id]) {
    if let Ok(mut t) = TOUCHED.lock() {
        t.touch(ids.iter().map(Id::as_str), now_ms());
    }
}

fn touched_since(id: &Id, at: i64) -> bool {
    TOUCHED.lock().is_ok_and(|t| t.since(id.as_str(), at))
}

/// Reads what is new, changed and gone in a folder. Its place is kept after
/// each batch, so a sync that ends early goes on from there.
async fn sync_folder(
    app: &AppHandle,
    account: &Account,
    conn: &mut Conn,
    path: &str,
    role: &str,
    since: &str,
    done: &mut Progress,
) -> Result<(), String> {
    let key = place_key(account, path);
    // Set from the start of a folder's first read (or its read after it was
    // rebuilt) until all of it is read: its mail is not new, so it is not
    // announced, and only mail of the offline period is asked for.
    let filling_key = format!("imap-first:{}:{path}", account.id);
    let validity = conn.select(path).await.map_err(|e| e.to_string())?;
    let (stored, unfinished) = with_store(app, |s| Ok((s.meta(&key)?, s.meta(&filling_key)?.is_some())))?;
    let rebuilt = !same_uids(stored.as_deref(), validity);
    let stored = stored.as_deref().and_then(place_of);
    let filling = unfinished || rebuilt || stored.is_none();
    if filling && !unfinished {
        with_store(app, |s| s.set_meta(&filling_key, Some("1")))?;
    }
    if rebuilt {
        // The folder was rebuilt on the server: read it again.
        done.changed += with_store(app, |s| {
            // Mail kept only on this PC (imports, drafts) has no place on the server and stays.
            let places: Vec<_> = s.message_places(&account.id, role)?.into_iter().filter(|p| !p.remote.is_empty()).collect();
            for p in &places {
                s.delete_message(&p.id)?;
            }
            Ok(places.len())
        })?;
    }
    let mut last = stored.filter(|_| !rebuilt).map_or(0, |(_, l)| l);
    let uids = conn.new_uids(last, since, filling).await.map_err(|e| e.to_string())?;
    for chunk in uids.chunks(20) {
        for f in conn.fetch(chunk, true).await.map_err(|e| e.to_string())? {
            last = last.max(f.uid);
            let Some(raw) = f.raw.as_deref() else { continue };
            let Some(p) = parse::parse(raw) else { continue };
            let (m, html) =
                message_from(account, role, &format!("{path}/{}", f.uid), format!("{path}\n{}", f.uid), &p, f.seen, f.flagged);
            let (m, actions) = intake(app, account, m, &p, role);
            let saved = with_store(app, |s| s.put_message(&m, &html, &p.text, Some(raw)))?;
            if role == "inbox" && !filling {
                done.fresh.push(saved);
            }
            pending_actions(&account.id, &m.id, actions);
        }
        with_store(app, |s| s.set_meta(&key, Some(&format!("{validity}|{last}"))))?;
        done.changed += chunk.len();
    }
    with_store(app, |s| {
        if uids.is_empty() && stored != Some((validity, last)) {
            s.set_meta(&key, Some(&format!("{validity}|{last}")))?;
        }
        if filling { s.set_meta(&filling_key, None) } else { Ok(()) }
    })?;
    // Flags and removals for what is kept here.
    let places = with_store(app, |s| s.message_places(&account.id, role))?;
    let mine: Vec<(Place, u32, bool)> = places
        .into_iter()
        .filter_map(|p| {
            let (folder, uid) = p.remote.split_once('\n')?;
            let (uid, here) = (uid.parse().ok()?, folder == path);
            Some((p, uid, here))
        })
        .collect();
    // Flag changes and removals count as changes too, so the window
    // refreshes when mail is read or moved on another device.
    if let Some(min) = mine.iter().filter(|(_, _, here)| *here).map(|(_, u, _)| *u).min() {
        // Flags read now are older than a star or read mark you set from here on.
        let read_at = now_ms();
        let now: HashMap<u32, imap::Fetched> =
            conn.flags_from(min).await.map_err(|e| e.to_string())?.into_iter().map(|f| (f.uid, f)).collect();
        done.changed += with_store(app, |s| {
            let mut n = 0;
            for (p, uid, here) in &mine {
                match (here, now.get(uid)) {
                    (false, _) | (true, None) => {
                        s.delete_message(&p.id)?;
                        n += 1;
                    }
                    // The flags are the server's: nothing to read or write, as for nearly all mail.
                    (true, Some(f)) if p.unread != f.seen && p.starred == f.flagged => {}
                    // Changed here while these flags were on their way: the server has the new ones already.
                    (true, Some(_)) if touched_since(&p.id, read_at) => {}
                    (true, Some(f)) => {
                        n += s.change_messages(std::slice::from_ref(&p.id), |m| {
                            m.unread = !f.seen;
                            m.starred = f.flagged;
                        })?;
                    }
                }
            }
            Ok(n)
        })?;
    }
    Ok(())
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
    for m in fresh.iter().filter(|m| m.unread && !m.muted).take(3) {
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

/// Why each message still in the outbox failed the last time it was tried,
/// for the window's Outbox. Kept in memory: after a restart the next try
/// (within a minute) fills it again.
static SEND_ERRORS: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

fn set_send_error(id: &str, error: Option<&str>) {
    if let Ok(mut m) = SEND_ERRORS.lock() {
        let m = m.get_or_insert_with(HashMap::new);
        match error {
            Some(e) => m.insert(id.to_owned(), e.to_owned()),
            None => m.remove(id),
        };
    }
}

/// The last error of a message in the outbox, when its last try failed.
pub fn send_error(id: &str) -> Option<String> {
    SEND_ERRORS.lock().ok().and_then(|m| m.as_ref().and_then(|m| m.get(id).cloned()))
}

/// Forgets the error of a message taken out of the outbox.
pub fn forget_send_error(id: &str) {
    set_send_error(id, None);
}

/// Sends a message in the outbox at the worker's next turn (within two
/// seconds) instead of at its time. Returns whether it was still there.
pub fn send_now(app: &AppHandle, id: &str) -> Result<bool, String> {
    with_store(app, |s| {
        let Some(o) = s.unqueue_mail(id)? else { return Ok(false) };
        s.queue_mail(&Outgoing { send_at: now_ms(), ..o })?;
        Ok(true)
    })
    .inspect(|_| WAKE.notify_one())
}

async fn send_due(app: &AppHandle) {
    let Ok(due) = with_store(app, |s| s.due_mail(now_ms())) else { return };
    for o in due {
        let account = with_store(app, |s| s.accounts())
            .unwrap_or_default()
            .into_iter()
            .find(|a| a.id.as_str() == o.account)
            .ok_or_else(|| "The account is gone.".to_owned());
        let result = match &account {
            Ok(account) => send_one(app, account, &o).await,
            Err(e) => Err(e.clone()),
        };
        match result {
            Ok(()) => {
                let _ = with_store(app, |s| s.unqueue_mail(&o.id));
                set_send_error(&o.id, None);
                let _ = app.emit("mail-sent", &o.id);
                // After "sent" is shown: keep a copy in Sent and sync, so it is
                // there now rather than at the next sync.
                if let Ok(account) = account {
                    let app = app.clone();
                    tauri::async_runtime::spawn(async move {
                        keep_sent_copy(&app, &account, &o).await;
                        if crate::sync::sync_account(&app, account).await.is_ok() {
                            let _ = app.emit("data-changed", ());
                        }
                    });
                }
            }
            Err(e) => {
                tracing::warn!("sending failed: {e}");
                // Try again in a minute; the window's Outbox shows the problem.
                set_send_error(&o.id, Some(&e));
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

/// Puts a copy of a message sent by SMTP in the mailbox's Sent folder, except
/// on servers that keep one themselves (Gmail, Outlook). The message is
/// already sent, so a copy that cannot be kept is only logged.
async fn keep_sent_copy(app: &AppHandle, account: &Account, o: &Outgoing) {
    if account.kind != AccountKind::Imap {
        return;
    }
    let host = account.smtp.to_lowercase();
    if host.contains("gmail") || host.contains("office365") || host.contains("outlook") {
        return;
    }
    let Some(sent) = path_of(app, account, "sent") else {
        tracing::warn!("sent copy: the mailbox has no Sent folder yet");
        return;
    };
    let copy = async {
        let pw = password(app, account)?;
        let server = imap::Server::parse(&account.url).map_err(|e| e.to_string())?;
        let mut conn = imap::connect(&server, account.sign_in_name(), &pw).await.map_err(|e| e.to_string())?;
        let result = conn.append(&sent, &o.raw, true).await.map_err(|e| e.to_string());
        conn.logout().await;
        result
    };
    if let Err(e) = copy.await {
        tracing::warn!("sent copy: {e}");
    }
}

async fn send_one(app: &AppHandle, account: &Account, o: &Outgoing) -> Result<(), String> {
    match account.kind {
        AccountKind::Imap => {
            let pw = password(app, account)?;
            let server = smtp::Server::parse(&account.smtp).map_err(|e| e.to_string())?;
            smtp::send(&server, account.sign_in_name(), &pw, &o.sender, &o.recipients, &o.raw).await.map_err(|e| e.to_string())
        }
        AccountKind::Google => {
            let token = crate::providers::access_token(app, account).await?;
            gmail::Client::with_http(crate::net::mail(app), &token, &crate::providers::mail_base(account.kind))
                .send(&o.raw)
                .await
                .map_err(|e| e.to_string())
        }
        AccountKind::Microsoft => {
            let token = crate::providers::access_token(app, account).await?;
            graph::Client::with_http(crate::net::mail(app), &token, &crate::providers::mail_base(account.kind))
                .send_mime(&o.raw)
                .await
                .map_err(|e| e.to_string())
        }
        _ => Err("This account does not send mail.".to_owned()),
    }
}

/// A draft from the window.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftIn {
    /// The account to send from.
    pub account: Id,
    /// The address to send from: one of the account's; empty for its own.
    #[serde(default)]
    pub from: String,
    /// The name shown with it (Settings › Mail › Your name); empty for none.
    #[serde(default)]
    pub from_name: String,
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
    /// Encrypt with OpenPGP (docs/features/43-encrypted-email.md).
    #[serde(default)]
    pub encrypt: bool,
    /// Sign with your OpenPGP key.
    #[serde(default)]
    pub sign: bool,
    /// Remind after this many days if no reply came; `None` or 0 for no
    /// reminder (docs/features/39-follow-ups.md).
    #[serde(default)]
    pub follow_up: Option<u16>,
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

/// A sender name as it may go in the From header: one line, at most 80 characters.
fn sender_name(name: &str) -> String {
    name.chars().filter(|c| !c.is_control()).collect::<String>().trim().chars().take(80).collect()
}

/// Puts a draft in the outbox; it is sent after the Undo time or at
/// `send_at`. Returns the outbox ID.
pub fn queue(app: &AppHandle, d: &DraftIn) -> Result<String, String> {
    let account = with_store(app, |s| s.accounts())?
        .into_iter()
        .find(|a| a.id == d.account)
        .ok_or_else(|| "Pick the account to send from.".to_owned())?;
    let sender = match d.from.trim() {
        "" => account.user.clone(),
        f if account.sends_from(f) => f.to_lowercase(),
        f => {
            return Err(format!(
                "{} does not send from {f}; add it to the mailbox's addresses in Settings › Accounts.",
                account.name
            ));
        }
    };
    let draft = Draft {
        from: Contact { name: sender_name(&d.from_name), address: sender.clone() },
        to: compose::contacts(&d.to),
        cc: compose::contacts(&d.cc),
        subject: d.subject.clone(),
        html: d.html.clone(),
        in_reply_to: d.in_reply_to.clone(),
        attachments: d.files.iter().map(|f| (f.name.clone(), f.mime.clone(), f.data.clone())).collect(),
        calendar: d.calendar.clone(),
    };
    let id = Id::generate().map_err(|e| e.to_string())?.to_string();
    let domain = sender.split('@').nth(1).unwrap_or("timestack.local");
    let message_id = format!("{}@{domain}", id.to_lowercase());
    let raw = compose::build(&draft, &message_id).map_err(|e| e.to_string())?;
    let recipients = compose::recipients(&draft);
    // Your public key goes along (Autocrypt) inside an encrypted email too, so replies can be encrypted.
    let raw = crate::secure::with_autocrypt(app, &sender, raw);
    let raw = if d.encrypt || d.sign { crate::secure::protect(app, &sender, &recipients, &raw, d.encrypt, d.sign)? } else { raw };
    let undo = settings(app).get("undoSecs").and_then(serde_json::Value::as_i64).unwrap_or(10);
    let send_at = d.send_at.unwrap_or(0).max(now_ms() + undo * 1000);
    let mut stored = d.clone();
    stored.files.clear();
    let o = Outgoing {
        id: id.clone(),
        account: account.id.to_string(),
        send_at,
        sender,
        recipients: recipients.clone(),
        draft: serde_json::to_string(&stored).map_err(|e| e.to_string())?,
        raw,
    };
    with_store(app, |s| s.queue_mail(&o))?;
    if let Some(f) =
        crate::people::follow_up_for(&id, &account.id, &message_id, &d.subject, &recipients, d.follow_up.unwrap_or(0))
    {
        crate::people::follow(app, &f)?;
    }
    WAKE.notify_one();
    Ok(id)
}

/// Where a draft kept on this PC holds what the composer needs to open it again.
fn draft_key(id: &Id) -> String {
    format!("draft:{id}")
}

/// Keeps an email being written in Drafts, on this PC only: a new draft, or
/// `id` again. Attachments and a send time are not kept. Returns its ID.
pub fn save_draft(app: &AppHandle, id: Option<&Id>, d: &DraftIn) -> Result<Id, String> {
    let account = with_store(app, |s| s.accounts())?
        .into_iter()
        .find(|a| a.id == d.account)
        .ok_or_else(|| "Pick the account to send from.".to_owned())?;
    let sender = match d.from.trim() {
        "" => account.user.clone(),
        f => f.to_lowercase(),
    };
    let draft = Draft {
        from: Contact { name: sender_name(&d.from_name), address: sender.clone() },
        to: compose::contacts(&d.to),
        cc: compose::contacts(&d.cc),
        subject: d.subject.clone(),
        html: d.html.clone(),
        in_reply_to: d.in_reply_to.clone(),
        attachments: Vec::new(),
        calendar: None,
    };
    let key = match id {
        Some(id) => id.to_string(),
        None => Id::generate().map_err(|e| e.to_string())?.to_string(),
    };
    let domain = sender.split('@').nth(1).unwrap_or("timestack.local");
    let raw = compose::build(&draft, &format!("{}@{domain}", key.to_lowercase())).map_err(|e| e.to_string())?;
    let p = parse::parse(&raw).ok_or_else(|| "The draft could not be saved.".to_owned())?;
    // An empty remote place keeps it on this PC: syncs and server actions leave it alone.
    let (mut m, html) = message_from(&account, "drafts", &key, String::new(), &p, true, false);
    if let Some(id) = id {
        m.id = id.clone();
    }
    m.date = now_ms();
    m.suggestion = None;
    let mut stored = d.clone();
    stored.files.clear();
    stored.send_at = None;
    let json = serde_json::to_string(&stored).map_err(|e| e.to_string())?;
    with_store(app, |s| {
        s.put_message(&m, &html, &p.text, None)?;
        s.set_meta(&draft_key(&m.id), Some(&json))
    })?;
    Ok(m.id)
}

/// The composer's copy of a draft kept on this PC; `None` for any other email.
pub fn open_draft(app: &AppHandle, id: &Id) -> Result<Option<String>, String> {
    with_store(app, |s| s.meta(&draft_key(id)))
}

/// Removes a draft kept on this PC (sent or discarded).
pub fn delete_draft(app: &AppHandle, id: &Id) -> Result<(), String> {
    with_store(app, |s| {
        if s.meta(&draft_key(id))?.is_some() {
            s.delete_message(id)?;
            s.set_meta(&draft_key(id), None)?;
        }
        Ok(())
    })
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

/// Changes emails here, each as it is now: what changed on it while its
/// server was asked stays. Marked as touched first, so a sync that read the
/// server before this cannot put the old state back in between.
pub(crate) fn change_here(app: &AppHandle, ids: &[Id], change: impl Fn(&mut Message)) -> Result<(), String> {
    touch(ids);
    with_store(app, |s| s.change_messages(ids, change)).map(|_| ())
}

/// What an action changes on a message.
fn apply(m: &mut Message, act: &str) {
    if let Some(mark) = Mark::named(act) {
        mark.set(m);
        return;
    }
    match act {
        "archive" | "trash" | "spam" | "inbox" => act.clone_into(&mut m.folder),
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
}

/// Applies an action to messages, here and on the server: `read`, `unread`,
/// `star`, `unstar`, `archive`, `trash`, `spam`, `inbox`, and the ones kept
/// in TimeStack: `pin`, `unpin`, `mute`, `unmute`, `snooze:<ms>`, `unsnooze`.
pub async fn action(app: &AppHandle, ids: &[Id], act: &str) -> Result<(), String> {
    if let Some(mark) = Mark::named(act) {
        return mark::mark(app, ids, mark, Copies::Along).await?.error.map_or(Ok(()), Err);
    }
    // The copies of an email delivered more than once follow the one shown.
    let ids = with_store(app, |s| s.with_copies(ids))?;
    let moves = matches!(act, "archive" | "trash" | "spam" | "inbox");
    if !moves {
        return change_here(app, &ids, |m| apply(m, act));
    }
    let mut by_account: HashMap<String, Vec<Message>> = HashMap::new();
    for id in &ids {
        if let Some(m) = with_store(app, |s| s.message(id))? {
            by_account.entry(m.account.to_string()).or_default().push(m);
        }
    }
    let accounts = with_store(app, |s| s.accounts())?;
    for (acct, msgs) in by_account {
        let Some(account) = accounts.iter().find(|a| a.id.as_str() == acct) else { continue };
        // Imported mail lives only on this PC.
        let (local, msgs): (Vec<Message>, Vec<Message>) = msgs.into_iter().partition(|m| m.remote.is_empty());
        for m in &local {
            apply_local(app, m, act)?;
        }
        if msgs.is_empty() {
            continue;
        }
        if matches!(account.kind, AccountKind::Google | AccountKind::Microsoft) {
            web_action(app, account, &msgs, act).await?;
            continue;
        }
        let target = path_of(app, account, act).ok_or_else(|| format!("{} has no {act} folder.", account.name))?;
        let mut conn = connect(app, account).await?;
        for m in &msgs {
            let (path, uid) = mark::imap_place(&m.remote).ok_or_else(|| "An email has no place on the server.".to_owned())?;
            select_known(app, account, &mut conn, path).await?;
            conn.move_to(uid, &target).await.map_err(|e| e.to_string())?;
            change_here(app, std::slice::from_ref(&m.id), |m| apply(m, act))?;
        }
        conn.logout().await;
    }
    Ok(())
}

/// Folder changes for Gmail and Outlook mail.
async fn web_action(app: &AppHandle, account: &Account, msgs: &[Message], act: &str) -> Result<(), String> {
    let token = crate::providers::access_token(app, account).await?;
    let base = crate::providers::mail_base(account.kind);
    for m in msgs {
        let id = m.remote.as_str();
        let result = if account.kind == AccountKind::Google {
            let c = gmail::Client::with_http(crate::net::mail(app), &token, &base);
            match act {
                "archive" => c.modify(id, &[], &["INBOX"]).await,
                "trash" => c.trash(id).await,
                "spam" => c.modify(id, &["SPAM"], &["INBOX"]).await,
                _ => c.modify(id, &["INBOX"], &["TRASH", "SPAM"]).await,
            }
        } else {
            let c = graph::Client::with_http(crate::net::mail(app), &token, &base);
            match act {
                "archive" => c.move_to(id, "archive").await,
                "trash" => c.move_to(id, "deleteditems").await,
                "spam" => c.move_to(id, "junkemail").await,
                _ => c.move_to(id, "inbox").await,
            }
        };
        result.map_err(|e| e.to_string())?;
        apply_local(app, m, act)?;
    }
    Ok(())
}

/// Folder changes on this PC only.
fn apply_local(app: &AppHandle, m: &Message, act: &str) -> Result<(), String> {
    // A draft kept on this PC is removed, not moved to Trash.
    if act == "trash" && m.remote.is_empty() && open_draft(app, &m.id)?.is_some() {
        return delete_draft(app, &m.id);
    }
    change_here(app, std::slice::from_ref(&m.id), |m| apply(m, act))
}

/// Answers an invitation by email and, for yes or maybe, adds it to the calendar.
pub fn answer_invite(app: &AppHandle, id: &Id, answer: &str) -> Result<Option<timestack_core::Item>, String> {
    let m = with_store(app, |s| s.message(id))?.ok_or_else(|| "That email is gone.".to_owned())?;
    let s = m.suggestion.clone().filter(|s| s.kind == "invite").ok_or_else(|| "That email is not an invitation.".to_owned())?;
    let account = with_store(app, |st| st.accounts())?
        .into_iter()
        .find(|a| a.id == m.account)
        .ok_or_else(|| "The account is gone.".to_owned())?;
    let word = match answer {
        "yes" => "Accepted",
        "maybe" => "Tentative",
        _ => "Declined",
    };
    let me = my_address(&account, &m);
    let draft = DraftIn {
        account: account.id.clone(),
        from: me.clone(),
        from_name: name_of(app, &account.id),
        to: s.organizer.clone(),
        cc: String::new(),
        subject: format!("{word}: {}", s.title),
        html: format!("<p>{word}: {}</p>", s.title.replace('&', "&amp;").replace('<', "&lt;")),
        in_reply_to: m.message_id.clone(),
        send_at: None,
        files: Vec::new(),
        calendar: Some(extract::invite_reply(&s, &me, answer)),
        encrypt: false,
        sign: false,
        follow_up: None,
    };
    queue(app, &draft)?;
    if answer == "no" {
        return Ok(None);
    }
    let date = s.date.parse::<jiff::civil::Date>().map_err(|e| e.to_string())?;
    let mut it =
        timestack_core::Item::new(Id::generate().map_err(|e| e.to_string())?, s.title.clone(), CalendarId::local(), date);
    it.start = s.start;
    it.end = s.end;
    it.location = s.location.clone();
    it.space = account.space.clone();
    it.from_email = true;
    it.remote = Some(timestack_core::Remote { uid: s.uid.clone(), href: String::new(), etag: String::new(), recurring: false });
    let it = with_store(app, |st| st.put_item(&it))?;
    Ok(Some(it))
}

/// Unsubscribes from a list: one-click (RFC 8058) for web addresses, else
/// the page opens; an email for mailto addresses. Then archives the email.
pub async fn unsubscribe(app: &AppHandle, id: &Id) -> Result<String, String> {
    let m = with_store(app, |s| s.message(id))?.ok_or_else(|| "That email is gone.".to_owned())?;
    let target = m.unsubscribe.clone().ok_or_else(|| "This email has no unsubscribe address.".to_owned())?;
    // The address comes from the sender: one plain address or web page, nothing hidden in it.
    if target.chars().any(char::is_control) {
        return Err("This unsubscribe address is not a web or mail address.".to_owned());
    }
    let said = if let Some(mail) = target.strip_prefix("mailto:") {
        let (addr, query) = mail.split_once('?').unwrap_or((mail, ""));
        if addr.is_empty() || addr.contains(|c: char| c.is_whitespace() || ",;<>\"'%".contains(c)) {
            return Err("This unsubscribe address is not one email address.".to_owned());
        }
        let subject = query.split('&').find_map(|kv| kv.strip_prefix("subject=")).unwrap_or("unsubscribe").replace("%20", " ");
        queue(
            app,
            &DraftIn {
                account: m.account.clone(),
                from: String::new(),
                from_name: name_of(app, &m.account),
                to: addr.to_owned(),
                cc: String::new(),
                subject,
                html: "<p>unsubscribe</p>".into(),
                in_reply_to: String::new(),
                send_at: None,
                files: Vec::new(),
                calendar: None,
                encrypt: false,
                sign: false,
                follow_up: None,
            },
        )?;
        "Sent the unsubscribe email.".to_owned()
    } else if target.starts_with("https://") {
        // One-click goes only to a server on the internet: a sender cannot make the click reach
        // this PC or a device on the home network; those pages open in the browser instead.
        let host = url::Url::parse(&target).ok().and_then(|u| u.host_str().map(str::to_owned));
        let public = host.as_deref().is_some_and(|h| !h.is_empty() && !timestack_core::net::is_private(h));
        let http = reqwest::Client::builder().timeout(Duration::from_secs(20)).build().map_err(|e| e.to_string())?;
        let ok = if public {
            http.post(&target)
                .header(reqwest::header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body("List-Unsubscribe=One-Click")
                .send()
                .await
                .is_ok_and(|r| r.status().is_success())
        } else {
            false
        };
        if ok {
            "Unsubscribed.".to_owned()
        } else {
            tauri_plugin_opener::open_url(&target, None::<&str>).map_err(|e| e.to_string())?;
            "The sender's unsubscribe page is open in your browser.".to_owned()
        }
    } else {
        return Err("This unsubscribe address is not a web or mail address.".to_owned());
    };
    let _ = action(app, std::slice::from_ref(id), "archive").await;
    Ok(said)
}

/// Turns automatic replies on or off on Gmail and Outlook mailboxes (IMAP
/// mailboxes are answered by TimeStack while it runs). Returns the problems.
pub async fn set_auto_reply(app: &AppHandle, on: bool, from: &str, to: &str, text: &str, only: &[String]) -> Vec<String> {
    let mut problems = Vec::new();
    let tz = TimeZone::system();
    let ms = |d: &str, end: bool| -> i64 {
        d.parse::<jiff::civil::Date>()
            .ok()
            .map(|d| if end { d.saturating_add(jiff::Span::new().days(1)) } else { d })
            .and_then(|d| tz.to_timestamp(d.at(0, 0, 0, 0)).ok())
            .map_or(0, |t| t.as_millisecond())
    };
    let (start, end) = (ms(from, false), ms(to, true));
    let iso =
        |t: i64| jiff::Timestamp::from_millisecond(t).map(|t| t.strftime("%Y-%m-%dT%H:%M:%S").to_string()).unwrap_or_default();
    for account in with_store(app, |s| s.accounts())
        .unwrap_or_default()
        .into_iter()
        .filter(|a| a.mail && matches!(a.kind, AccountKind::Google | AccountKind::Microsoft))
    {
        if !only.is_empty() && !only.iter().any(|o| o == account.id.as_str()) {
            continue;
        }
        let result = async {
            let token = crate::providers::access_token(app, &account).await?;
            let base = crate::providers::mail_base(account.kind);
            let html = format!("<p>{}</p>", text.replace('&', "&amp;").replace('<', "&lt;").replace('\n', "<br>"));
            if account.kind == AccountKind::Google {
                gmail::Client::with_http(crate::net::mail(app), &token, &base)
                    .vacation(on, "Away", &html, start, end)
                    .await
                    .map_err(|e| e.to_string())
            } else {
                graph::Client::with_http(crate::net::mail(app), &token, &base)
                    .auto_reply(on, &html, &iso(start), &iso(end))
                    .await
                    .map_err(|e| e.to_string())
            }
        }
        .await;
        if let Err(e) = result {
            problems.push(format!("{}: {e}", account.name));
        }
    }
    problems
}

// ------------------------------------------------------------ import (29)

fn fnv(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3))
}

/// Adds raw messages (from .eml or mbox files) to a mailbox's Archive, on
/// this PC only. Returns how many were added and how many were there already.
pub fn import_raw(app: &AppHandle, account: &Id, raws: Vec<Vec<u8>>) -> Result<(usize, usize), String> {
    let account = with_store(app, |s| s.accounts())?
        .into_iter()
        .find(|a| &a.id == account)
        .ok_or_else(|| "Choose a mailbox to import into.".to_owned())?;
    let (mut added, mut skipped) = (0, 0);
    for raw in raws {
        let Some(p) = parse::parse(&raw) else { continue };
        let key =
            format!("import/{}", if p.message_id.is_empty() { format!("{:016x}", fnv(&raw)) } else { p.message_id.clone() });
        let id = Id::from_string(item_id(&CalendarId::new(account.id.as_str()), &key));
        if with_store(app, |s| s.message(&id))?.is_some() {
            skipped += 1;
            continue;
        }
        let (m, html) = message_from(&account, "archive", &key, String::new(), &p, true, false);
        with_store(app, |s| s.put_message(&m, &html, &p.text, Some(&raw)))?;
        added += 1;
    }
    Ok((added, skipped))
}

/// Splits an .eml (one message) or mbox file (many) into messages.
pub fn messages_in(name: &str, data: Vec<u8>) -> Vec<Vec<u8>> {
    if name.to_ascii_lowercase().ends_with(".eml") || !data.starts_with(b"From ") {
        vec![data]
    } else {
        timestack_mail::import::split_mbox(&data)
    }
}

/// A Thunderbird profile: its IMAP accounts and Local Folders.
#[derive(Clone, Debug, Serialize)]
pub struct TbProfile {
    /// The profile folder's name.
    pub name: String,
    /// IMAP accounts to add.
    pub accounts: Vec<timestack_mail::import::TbAccount>,
    /// Local Folders mbox files: name, path, size.
    pub folders: Vec<(String, String, u64)>,
}

/// Thunderbird profiles on this PC (`%APPDATA%\Thunderbird\Profiles`).
pub fn thunderbird() -> Vec<TbProfile> {
    let root = std::env::var_os("TIMESTACK_THUNDERBIRD_DIR")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("APPDATA").map(|a| std::path::PathBuf::from(a).join("Thunderbird").join("Profiles")));
    let Some(root) = root else { return Vec::new() };
    let mut out = Vec::new();
    for dir in std::fs::read_dir(&root).into_iter().flatten().flatten().filter(|e| e.path().is_dir()) {
        let prefs = std::fs::read_to_string(dir.path().join("prefs.js")).unwrap_or_default();
        let local = dir.path().join("Mail").join("Local Folders");
        let folders = std::fs::read_dir(&local)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().is_file() && e.path().extension().is_none())
            .filter_map(|e| {
                let len = e.metadata().ok()?.len();
                (len > 0).then(|| (e.file_name().to_string_lossy().into_owned(), e.path().display().to_string(), len))
            })
            .collect();
        out.push(TbProfile {
            name: dir.file_name().to_string_lossy().into_owned(),
            accounts: timestack_mail::import::thunderbird_accounts(&prefs),
            folders,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{Touched, same_uids};

    #[test]
    fn uids_of_a_rebuilt_folder_are_not_used() {
        assert!(same_uids(Some("7|120"), 7), "the folder as it was read");
        assert!(!same_uids(Some("7|120"), 8), "rebuilt: its UIDs name other emails");
        assert!(same_uids(None, 8), "its first read has not been kept yet");
    }

    #[test]
    fn a_change_here_wins_over_older_server_flags() {
        let mut t = Touched::default();
        t.touch(["m1", "m4"], 1_000);
        assert!(t.since("m4", 1_000), "each email of a batch");
        assert!(t.since("m1", 900), "flags read before the change are older");
        assert!(t.since("m1", 1_000), "read at the same moment");
        assert!(!t.since("m1", 1_001), "flags read after the change are current");
        assert!(!t.since("m2", 0), "another message");
        t.touch(["m3"], 1_000 + Touched::KEEP_MS);
        assert!(!t.since("m1", 0), "forgotten after ten minutes");
    }
}
