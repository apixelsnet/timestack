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

/// Reads the standard folders, then those of your own. A dropped connection is opened again once,
/// and the folder goes on from where it stopped; a second drop, or a server
/// that stopped answering, ends the sync.
async fn sync_folders(app: &AppHandle, account: &Account, done: &mut Progress) -> Result<(), String> {
    let server = imap::Server::parse(&account.url).map_err(|e| e.to_string())?;
    let pw = password(app, account)?;
    let mut conn = imap::connect(&server, account.sign_in_name(), &pw).await.map_err(|e| e.to_string())?;
    let all = conn.folders().await.map_err(|e| e.to_string())?;
    keep_folder_list(app, account, &all)?;
    let since = offline(app).synced().imap();
    let mut reconnected = false;
    let mut inbox = Ok(());
    let standard =
        ROLES.iter().filter_map(|&role| all.iter().find(|f| f.role == role).map(|f| (f.path.clone(), role.to_owned())));
    let own = all.iter().filter(|f| !ROLES.contains(&f.role.as_str())).map(|f| (f.path.clone(), format!("{OWN}{}", f.path)));
    let places: Vec<(String, String)> = standard.chain(own).collect();
    for (path, role) in &places {
        let mut result = sync_folder(app, account, &mut conn, path, role, &since, done).await;
        if let Err(e) = &result
            && conn.lost()
            && !conn.stalled()
            && !reconnected
        {
            tracing::info!(folder = %path, "mail sync: connecting again: {e}");
            reconnected = true;
            conn = imap::connect(&server, account.sign_in_name(), &pw).await.map_err(|e| e.to_string())?;
            result = sync_folder(app, account, &mut conn, path, role, &since, done).await;
        }
        match result {
            Ok(()) => {}
            // The other folders would fail or wait too, so the sync ends here
            // and the account shows why.
            Err(e) if conn.lost() => return Err(e),
            Err(e) => {
                tracing::warn!(folder = %path, "mail sync: {e}");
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

/// When a sync reads an email.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Read {
    /// With all the mail that was there before: not announced.
    First,
    /// As it arrives.
    New,
    /// After an earlier sync did not get it (see `missed`).
    Late,
    /// Asked for as older email (see `older`). Rules only sort and mute it: what
    /// they do to new email, such as delete it, is not meant for years of mail.
    Older,
}

impl Read {
    /// Whether an email of `date` is still news. One read late can be weeks
    /// old: too late to answer automatically or to announce.
    const fn is_news(self, date: i64, now: i64) -> bool {
        match self {
            Self::First | Self::New => true,
            Self::Late => date > now - DAY_MS,
            Self::Older => false,
        }
    }
}

/// An email as its server sent it.
pub(crate) struct Sent<'a> {
    /// What its ID here is made from.
    pub(crate) key: &'a str,
    /// Where it is on the server.
    pub(crate) remote: String,
    pub(crate) raw: &'a [u8],
    pub(crate) seen: bool,
    pub(crate) flagged: bool,
}

/// Keeps an email downloaded as older email.
pub(crate) fn keep_older(app: &AppHandle, account: &Account, role: &str, sent: Sent<'_>) -> Result<(), String> {
    keep(app, account, role, sent, Read::Older).map(|_| ())
}

/// Keeps an email a sync read. Returns it when it is to be announced.
fn keep(app: &AppHandle, account: &Account, role: &str, sent: Sent<'_>, read: Read) -> Result<Option<Message>, String> {
    let Some(p) = parse::parse(sent.raw) else {
        // It would be the same the next time, so it is not asked for again.
        tracing::warn!(account = %account.id, "an email that is not in the email format was left out");
        return Ok(None);
    };
    let (m, html) = message_from(account, role, sent.key, sent.remote, &p, sent.seen, sent.flagged);
    let news = read.is_news(m.date, now_ms());
    let (m, actions) = intake(app, account, m, &p, role, news);
    let saved = with_store(app, |s| s.put_message(&m, &html, &p.text, Some(sent.raw)))?;
    // A rule is about to take it out of the inbox, or to mark it as read.
    let handled = actions.iter().any(|a| matches!(a.as_str(), "archive" | "read" | "trash"));
    if read != Read::Older {
        pending_actions(&account.id, &m.id, actions);
    }
    Ok((role == "inbox" && news && !handled && read != Read::First).then_some(saved))
}

/// Rules and automatic replies for an incoming message: the message to
/// store, and the server actions its rules ask for. Only `news` is answered.
fn intake(app: &AppHandle, account: &Account, mut m: Message, p: &Parsed, role: &str, news: bool) -> (Box<Message>, Vec<String>) {
    let mut actions = Vec::new();
    // A public key the sender sent along (Autocrypt), kept for encrypting replies.
    if let Some(key) = &p.autocrypt
        && role != "sent"
        && !account.sends_from(&m.from.address)
    {
        crate::secure::remember_autocrypt(app, &m.from.address, key, m.date);
    }
    if role == "inbox" {
        if news {
            auto_reply(app, account, &m, p);
        }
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
    // A move gives an email another ID, which the rest of its actions need.
    let mut now: HashMap<Id, Id> = HashMap::new();
    for (_, id, act) in list {
        let id = now.get(&id).unwrap_or(&id).clone();
        match action(app, std::slice::from_ref(&id), &act).await {
            Ok(moved) => {
                for m in moved {
                    for id in now.values_mut().filter(|id| **id == m.was) {
                        id.clone_from(&m.id);
                    }
                    now.insert(m.was, m.id);
                }
            }
            Err(e) => tracing::warn!("rule {act}: {e}"),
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

/// How a web request for an email went, and how many have failed in a row.
fn answered<T>(result: &Result<T, MailError>, failed: &mut u32) -> Asked {
    match result {
        Ok(_) | Err(MailError::Gone) => {
            *failed = 0;
            Asked::Done
        }
        Err(e) => {
            *failed += 1;
            tracing::warn!("mail sync: an email was not sent: {e}");
            Asked::Failed
        }
    }
}

/// Which of these server IDs are not kept here.
pub(crate) fn not_here(s: &Store, account: &Account, ids: &[String]) -> timestack_store::Result<Vec<String>> {
    let mut out = Vec::new();
    for id in ids {
        if s.message(&local_id(account, id))?.is_none() {
            out.push(id.clone());
        }
    }
    Ok(out)
}

/// Reads an email's labels again and keeps what they say.
async fn relabel(app: &AppHandle, account: &Account, c: &gmail::Client, gid: &str) -> Result<Result<(), MailError>, String> {
    let (id, read_at) = (local_id(account, gid), now_ms());
    let g = match c.labels(gid).await {
        Ok(g) => g,
        Err(e) => return Ok(Err(e)),
    };
    with_store(app, |s| {
        // Changed here while its labels were on their way: that change comes with the next sync.
        if touched_since(&id, read_at) {
            return Ok(0);
        }
        s.change_messages(std::slice::from_ref(&id), |m| {
            m.folder = g.folder();
            m.unread = g.unread();
            m.starred = g.starred();
        })
    })?;
    Ok(Ok(()))
}

/// One sync of a Gmail mailbox: everything from the offline period the first
/// time, then the changes since the last history ID, and the emails that
/// earlier syncs did not get.
pub async fn sync_gmail(app: &AppHandle, account: &Account) -> Result<usize, String> {
    let token = crate::providers::access_token(app, account).await?;
    let c = gmail::Client::with_http(crate::net::mail(app), &token, &crate::providers::mail_base(account.kind));
    if let Err(e) = folders::keep_gmail(app, account, &c).await {
        tracing::warn!(account = %account.id, "mail sync: listing labels: {e}");
    }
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
            (
                c.list(&offline(app).synced().gmail(), 2000).await.map_err(|e| e.to_string())?,
                Vec::new(),
                Vec::new(),
                hid,
                stored.is_none(),
            )
        }
    };
    let missed_key = format!("gmail-missed:{}", account.id);
    let mut late = missed::due(app, &missed_key)?;
    // Once: versions before 1.1.0-beta.9 went past emails Gmail did not send.
    let checked_key = format!("gmail-checked:{}", account.id);
    if with_store(app, |s| s.meta(&checked_key))?.is_none() {
        let all = if first { Ok(Vec::new()) } else { c.list(&offline(app).synced().gmail(), 2000).await };
        match all {
            Ok(all) => {
                let skipped = with_store(app, |s| not_here(s, account, &all))?;
                missed::keep(app, &missed_key, skipped.iter().map(|id| (id.as_str(), Asked::NotYet)))?;
                with_store(app, |s| s.set_meta(&checked_key, Some("1")))?;
                late.extend(skipped);
            }
            Err(e) => tracing::warn!(account = %account.id, "mail sync: looking for skipped emails: {e}"),
        }
    }
    let mut seen: HashSet<&str> = HashSet::new();
    let mut asked: Vec<(&str, Asked)> = Vec::new();
    let (mut fresh, mut failed, mut read_late) = (Vec::new(), 0, 0);
    let when = if first { Read::First } else { Read::New };
    for (gid, read) in ids.iter().map(|id| (id, when)).chain(late.iter().map(|id| (id, Read::Late))) {
        if !seen.insert(gid) {
            continue;
        }
        if failed >= STOP_AFTER {
            asked.push((gid, Asked::NotYet));
            continue;
        }
        // Kept here already: its labels are what was not read.
        if read == Read::Late && with_store(app, |s| s.message(&local_id(account, gid)))?.is_some() {
            asked.push((gid, answered(&relabel(app, account, &c, gid).await?, &mut failed)));
            continue;
        }
        let got = c.get_raw(gid).await;
        asked.push((gid, answered(&got, &mut failed)));
        if let Ok((g, raw)) = got {
            let sent = Sent { key: gid, remote: gid.clone(), raw: &raw, seen: !g.unread(), flagged: g.starred() };
            fresh.extend(keep(app, account, &g.folder(), sent, read)?);
            read_late += usize::from(read == Read::Late);
        }
    }
    for gid in &deleted {
        with_store(app, |s| s.delete_message(&local_id(account, gid)))?;
    }
    for gid in &relabeled {
        let how =
            if failed >= STOP_AFTER { Asked::NotYet } else { answered(&relabel(app, account, &c, gid).await?, &mut failed) };
        // Done says nothing about the email itself, which can still be missing.
        if how != Asked::Done {
            asked.push((gid, how));
        }
    }
    missed::keep(app, &missed_key, asked)?;
    if !next.is_empty() {
        with_store(app, |s| s.set_meta(&key, Some(&next)))?;
    }
    notify_new(app, account, &fresh);
    run_pending(app, &account.id).await;
    Ok(ids.len() + deleted.len() + relabeled.len() + read_late)
}

/// One sync of an Outlook mailbox: each well-known folder through its delta
/// link, and the emails that earlier syncs did not get.
pub async fn sync_graph(app: &AppHandle, account: &Account) -> Result<usize, String> {
    let token = crate::providers::access_token(app, account).await?;
    let c = graph::Client::with_http(crate::net::mail(app), &token, &crate::providers::mail_base(account.kind));
    // What syncs read on their own (90 days), or the older email downloaded. The
    // link for the next sync tells only of changes to what the first round took in.
    let since = graph_since(app, account)?;
    let mut total = 0;
    let mut fresh = Vec::new();
    let own = folders::keep_graph(app, account, &c).await.unwrap_or_else(|e| {
        tracing::warn!(account = %account.id, "outlook mail: listing folders: {e}");
        Vec::new()
    });
    let standard = graph::FOLDERS.iter().map(|&(wk, role)| (wk.to_owned(), role.to_owned()));
    let places: Vec<(String, String)> = standard.chain(own.into_iter().map(|id| (id.clone(), format!("{OWN}{id}")))).collect();
    for (wk, role) in &places {
        let (wk, role) = (wk.as_str(), role.as_str());
        let key = format!("graphmail:{}:{wk}", account.id);
        // A download of older email leaves a link that also covers what it got (`older`).
        let next = graph_next_key(account, wk);
        let link = with_store(app, |s| {
            let adopted = s.meta(&next)?;
            if adopted.is_some() {
                s.set_meta(&next, None)?;
            }
            Ok(adopted.or(s.meta(&key)?))
        })?;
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
        let missed_key = format!("graphmail-missed:{}:{wk}", account.id);
        let mut late = missed::due(app, &missed_key)?;
        for oid in &delta.removed {
            let id = local_id(account, oid);
            with_store(app, |s| {
                // Being moved here: it gets its new ID as soon as Outlook has said it.
                if moving(&id) {
                    again = true;
                    return Ok(());
                }
                s.delete_message(&id)
            })?;
        }
        // Once: versions before 1.1.0-beta.9 went past emails Outlook did not send. The
        // link for the next sync stays the one above: only that one tells what was removed.
        let checked_key = format!("graphmail-checked:{}:{wk}", account.id);
        if with_store(app, |s| s.meta(&checked_key))?.is_none() {
            let all = if first { Ok(graph::Delta::default()) } else { c.delta(wk, &since, None).await };
            match all {
                Ok(all) => {
                    let all: Vec<String> = all.changed.into_iter().map(|m| m.id).collect();
                    let skipped = with_store(app, |s| not_here(s, account, &all))?;
                    missed::keep(app, &missed_key, skipped.iter().map(|id| (id.as_str(), Asked::NotYet)))?;
                    with_store(app, |s| s.set_meta(&checked_key, Some("1")))?;
                    late.extend(skipped);
                }
                Err(e) => tracing::warn!(folder = wk, "outlook mail: looking for skipped emails: {e}"),
            }
        }
        let mut seen: HashSet<&str> = HashSet::new();
        let mut asked: Vec<(&str, Asked)> = delta.removed.iter().map(|oid| (oid.as_str(), Asked::Done)).collect();
        let mut failed = 0;
        let when = if first { Read::First } else { Read::New };
        for ms in &delta.changed {
            seen.insert(&ms.id);
            let id = local_id(account, &ms.id);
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
                asked.push((&ms.id, Asked::Done));
                continue;
            }
            if failed >= STOP_AFTER {
                asked.push((&ms.id, Asked::NotYet));
                continue;
            }
            let got = c.mime(&ms.id).await;
            asked.push((&ms.id, answered(&got, &mut failed)));
            if let Ok(raw) = got {
                let sent = Sent { key: &ms.id, remote: ms.id.clone(), raw: &raw, seen: ms.is_read, flagged: ms.flagged() };
                fresh.extend(keep(app, account, role, sent, when)?);
            }
        }
        for oid in &late {
            if failed >= STOP_AFTER {
                break;
            }
            if !seen.insert(oid) {
                continue;
            }
            if with_store(app, |s| s.message(&local_id(account, oid)))?.is_some() {
                asked.push((oid, Asked::Done));
                continue;
            }
            // Its flags can have changed since the sync that did not get it.
            let got = match c.state(oid).await {
                Ok(state) => c.mime(oid).await.map(|raw| (state, raw)),
                Err(e) => Err(e),
            };
            asked.push((oid, answered(&got, &mut failed)));
            if let Ok((state, raw)) = got {
                let sent = Sent { key: oid, remote: oid.clone(), raw: &raw, seen: state.is_read, flagged: state.flagged() };
                fresh.extend(keep(app, account, role, sent, Read::Late)?);
                total += 1;
            }
        }
        missed::keep(app, &missed_key, asked)?;
        if !again {
            with_store(app, |s| s.set_meta(&key, Some(&delta.link)))?;
        }
    }
    notify_new(app, account, &fresh);
    run_pending(app, &account.id).await;
    Ok(total)
}

/// Where a download of older email leaves the link the next sync of an
/// Outlook folder goes on from: it also covers the older email.
pub(crate) fn graph_next_key(account: &Account, wk: &str) -> String {
    format!("graphmail-next:{}:{wk}", account.id)
}

/// How far back an Outlook sync reads when it has no link: what syncs read on
/// their own, or the older email downloaded for the mailbox once that is all
/// here.
fn graph_since(app: &AppHandle, account: &Account) -> Result<String, String> {
    let (got, wanted) =
        with_store(app, |s| Ok((s.meta(&format!("older-got:{}", account.id))?, s.meta(&format!("older:{}", account.id))?)))?;
    let period = match got {
        Some(p) if wanted.is_none() => Period::named(Some(&p)).shorter(offline(app)),
        _ => offline(app).synced(),
    };
    Ok(period.graph())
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

/// The emails being moved on their server now. They have left their old
/// place there but still have it here, so a sync must not take them for gone.
static MOVING: Mutex<Vec<Id>> = Mutex::new(Vec::new());

fn moving(id: &Id) -> bool {
    MOVING.lock().is_ok_and(|m| m.contains(id))
}

/// Keeps an email in [`MOVING`] until it is dropped.
struct Moving(Id);

impl Moving {
    fn start(id: &Id) -> Self {
        if let Ok(mut m) = MOVING.lock() {
            m.push(id.clone());
        }
        Self(id.clone())
    }
}

impl Drop for Moving {
    fn drop(&mut self) {
        if let Ok(mut m) = MOVING.lock()
            && let Some(at) = m.iter().position(|id| *id == self.0)
        {
            m.swap_remove(at);
        }
    }
}

/// A folder that a sync reads.
struct Reading<'a> {
    path: &'a str,
    role: &'a str,
    /// Where the emails its server did not send are kept.
    missed: String,
    /// It is being read for the first time.
    filling: bool,
    /// How many emails can still be asked for one at a time.
    one_by_one: usize,
}

/// Which of a folder's emails are not kept here. One kept in another folder was moved,
/// and its UID can have gone to another email since.
pub(crate) fn uids_not_here(
    s: &Store,
    account: &Account,
    path: &str,
    role: &str,
    uids: &[u32],
) -> timestack_store::Result<Vec<u32>> {
    let mut out = Vec::new();
    for uid in uids {
        let m = s.message(&local_id(account, &format!("{path}/{uid}")))?;
        if !m.is_some_and(|m| m.folder == role && m.remote == format!("{path}\n{uid}")) {
            out.push(*uid);
        }
    }
    Ok(out)
}

/// The newest UID syncs have read of a folder; `None` when they never did. Later ones
/// are for the next sync to read.
///
/// # Errors
/// While a sync still has to read the folder for the first time, or again after it was
/// rebuilt on the server.
pub(crate) fn read_up_to(app: &AppHandle, account: &Account, path: &str, validity: u32) -> Result<Option<u32>, String> {
    let (filling, stored) =
        with_store(app, |s| Ok((s.meta(&filling_key(account, path))?.is_some(), s.meta(&place_key(account, path))?)))?;
    if filling || !same_uids(stored.as_deref(), validity) {
        return Err(format!("{path} has not finished syncing yet."));
    }
    Ok(stored.as_deref().and_then(place_of).map(|(_, last)| last))
}

/// Set from the start of a folder's first read (or its read after it was
/// rebuilt) until all of it is read.
fn filling_key(account: &Account, path: &str) -> String {
    format!("imap-first:{}:{path}", account.id)
}

/// Leaves out the older emails of a folder that has very many; those now in another
/// folder stay.
fn newest_only(mine: &mut Vec<(Place, u32, bool)>) {
    let mut uids: Vec<u32> = mine.iter().filter(|(_, _, here)| *here).map(|(_, uid, _)| *uid).collect();
    uids.sort_unstable_by(|a, b| b.cmp(a));
    if let Some(oldest) = uids.get(NEW_FLAGS - 1).copied() {
        mine.retain(|(_, uid, here)| !here || *uid >= oldest);
    }
}

impl Reading<'_> {
    fn not_here(&self, s: &Store, account: &Account, uids: &[u32]) -> timestack_store::Result<Vec<u32>> {
        uids_not_here(s, account, self.path, self.role, uids)
    }

    /// Reads a batch of emails. Those the server does not send are kept as missed, and
    /// the sync goes on without them.
    async fn batch(
        &mut self,
        app: &AppHandle,
        account: &Account,
        conn: &mut Conn,
        uids: &[u32],
        read: Read,
        done: &mut Progress,
    ) -> Result<(), String> {
        let want = with_store(app, |s| self.not_here(s, account, uids))?;
        let mut alone: HashSet<u32> = want.iter().copied().collect();
        let got = match conn.fetch(&want).await {
            Ok(got) => got,
            Err(e) if conn.lost() => return Err(e.to_string()),
            Err(e) => {
                tracing::warn!(folder = %self.path, emails = want.len(), "mail sync: not sent: {e}");
                let mut got = Vec::new();
                if want.len() > 1 {
                    // One that cannot be read can fail all of them, so each is asked for alone.
                    alone = want.iter().copied().take(self.one_by_one).collect();
                    self.one_by_one -= alone.len();
                    for uid in want.iter().filter(|uid| alone.contains(uid)) {
                        match conn.fetch(&[*uid]).await {
                            Ok(one) => got.extend(one),
                            Err(e) if conn.lost() => return Err(e.to_string()),
                            Err(e) => tracing::warn!(folder = %self.path, uid, "mail sync: not sent: {e}"),
                        }
                    }
                }
                got
            }
        };
        let mut left: HashSet<u32> = want.iter().copied().collect();
        for f in &got {
            // A server can also tell of other emails, or send only flags.
            let Some(raw) = f.raw.as_deref().filter(|raw| !raw.is_empty()) else { continue };
            if !left.remove(&f.uid) {
                continue;
            }
            let key = format!("{}/{}", self.path, f.uid);
            let remote = format!("{}\n{}", self.path, f.uid);
            let sent = Sent { key: &key, remote, raw, seen: f.seen, flagged: f.flagged };
            let read = if self.filling { Read::First } else { read };
            done.fresh.extend(keep(app, account, self.role, sent, read)?);
            done.changed += 1;
        }
        let asked: Vec<(String, Asked)> = uids
            .iter()
            .map(|uid| {
                let how = match (left.contains(uid), alone.contains(uid)) {
                    (false, _) => Asked::Done,
                    (true, true) => Asked::Failed,
                    (true, false) => Asked::NotYet,
                };
                (uid.to_string(), how)
            })
            .collect();
        missed::keep(app, &self.missed, asked.iter().map(|(uid, how)| (uid.as_str(), *how)))
    }

    /// Reads again what earlier syncs did not get: `late`, and, once, what versions before
    /// 1.1.0-beta.9 went past. A refusal here does not fail the folder's sync.
    async fn late(
        &mut self,
        app: &AppHandle,
        account: &Account,
        conn: &mut Conn,
        mut late: Vec<u32>,
        check: Option<(&str, u32)>,
        done: &mut Progress,
    ) -> Result<(), String> {
        let checked_key = format!("imap-checked:{}:{}", account.id, self.path);
        if with_store(app, |s| s.meta(&checked_key))?.is_none() {
            let all = match check {
                Some((since, _)) => conn.uids_since(since).await,
                None => Ok(Vec::new()),
            };
            match all {
                Ok(mut all) => {
                    // Those after the place are not skipped: the next sync reads them.
                    all.retain(|uid| check.is_some_and(|(_, last)| *uid <= last));
                    let skipped = with_store(app, |s| self.not_here(s, account, &all))?;
                    let ids: Vec<String> = skipped.iter().map(u32::to_string).collect();
                    missed::keep(app, &self.missed, ids.iter().map(|id| (id.as_str(), Asked::NotYet)))?;
                    with_store(app, |s| s.set_meta(&checked_key, Some("1")))?;
                    late.extend(skipped);
                }
                Err(e) if conn.lost() => return Err(e.to_string()),
                Err(e) => tracing::warn!(folder = %self.path, "mail sync: looking for skipped emails: {e}"),
            }
        }
        late.sort_unstable();
        late.dedup();
        let there = match conn.still_there(&late).await {
            Ok(there) => there,
            Err(e) if conn.lost() => return Err(e.to_string()),
            Err(e) => {
                tracing::warn!(folder = %self.path, "mail sync: looking for missed emails: {e}");
                return Ok(());
            }
        };
        let gone: Vec<String> = late.iter().filter(|uid| !there.contains(uid)).map(u32::to_string).collect();
        missed::keep(app, &self.missed, gone.iter().map(|id| (id.as_str(), Asked::Done)))?;
        for chunk in there.chunks(20) {
            self.batch(app, account, conn, chunk, Read::Late, done).await?;
        }
        Ok(())
    }
}

/// Where the emails an IMAP folder's server did not send are kept.
pub(crate) fn missed_key(account: &Account, path: &str) -> String {
    format!("imap-missed:{}:{path}", account.id)
}

/// Reads what is new, changed and gone in a folder, and the emails that
/// earlier syncs did not get. Its place is kept after each batch, so a sync
/// that ends early goes on from there.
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
    // Until all of it is read, its mail is not new, so it is not announced,
    // and only recent mail is asked for.
    let filling_key = filling_key(account, path);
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
            // Their UIDs now name other emails.
            s.set_meta(&missed_key(account, path), None)?;
            // Only recent mail is read again here.
            crate::older::again(s, &account.id)?;
            Ok(places.len())
        })?;
    }
    let mut last = stored.filter(|_| !rebuilt).map_or(0, |(_, l)| l);
    let mut folder = Reading { path, role, missed: missed_key(account, path), filling, one_by_one: ONE_BY_ONE };
    let late: Vec<u32> = missed::due(app, &folder.missed)?.iter().filter_map(|uid| uid.parse().ok()).collect();
    // What was read before this sync is all there can be gaps in.
    let check = (last > 0).then_some((since, last));
    let uids = conn.new_uids(last, since, filling).await.map_err(|e| e.to_string())?;
    for chunk in uids.chunks(20) {
        folder.batch(app, account, conn, chunk, Read::New, done).await?;
        last = chunk.iter().copied().fold(last, u32::max);
        with_store(app, |s| s.set_meta(&key, Some(&format!("{validity}|{last}"))))?;
    }
    with_store(app, |s| {
        if uids.is_empty() && stored != Some((validity, last)) {
            s.set_meta(&key, Some(&format!("{validity}|{last}")))?;
        }
        if filling { s.set_meta(&filling_key, None) } else { Ok(()) }
    })?;
    folder.late(app, account, conn, late, check, done).await?;
    // Flags and removals for what is kept here.
    let places = with_store(app, |s| s.message_places(&account.id, role))?;
    let mut mine: Vec<(Place, u32, bool)> = places
        .into_iter()
        .filter_map(|p| {
            let (folder, uid) = p.remote.split_once('\n')?;
            let (uid, here) = (uid.parse().ok()?, folder == path);
            Some((p, uid, here))
        })
        .collect();
    let all = mine.len();
    let flags_key = format!("imap-flags:{}:{path}", account.id);
    let looked = with_store(app, |s| s.meta(&flags_key))?.and_then(|at| at.parse::<i64>().ok());
    let began = now_ms();
    if looked.is_some_and(|at| (began - OLD_FLAGS_MS..=began).contains(&at)) {
        newest_only(&mut mine);
    }
    let every = mine.len() == all;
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
                    (false, _) | (true, None) if moving(&p.id) => {}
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
    if every && all > NEW_FLAGS {
        with_store(app, |s| s.set_meta(&flags_key, Some(&began.to_string())))?;
    }
    Ok(())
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
    with_store(app, |s| s.reschedule_mail(id, now_ms())).inspect(|_| WAKE.notify_one())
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
                if with_store(app, |s| s.reschedule_mail(&o.id, now_ms() + 60_000)).unwrap_or(true) {
                    let _ = app.emit("mail-error", e.clone());
                } else {
                    // Taken out meanwhile, or its account was removed: it is not tried again.
                    set_send_error(&o.id, None);
                }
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

/// What an action that does not move a message changes on it.
fn apply(m: &mut Message, act: &str) {
    if let Some(mark) = Mark::named(act) {
        mark.set(m);
        return;
    }
    match act {
        "pin" => m.pinned = true,
        "unpin" => m.pinned = false,
        "mute" => m.muted = true,
        "unmute" => m.muted = false,
        "unsnooze" => m.snoozed = None,
        other => {
            if let Some(ms) = other.strip_prefix("snooze:").and_then(|v| v.parse::<i64>().ok()) {
                m.snoozed = Some(ms);
            } else if let Some(stack) = other.strip_prefix("stack:").and_then(timestack_core::mail::Stack::named) {
                m.stack = stack;
            }
        }
    }
}

/// An email that was moved, with what Undo needs to move it back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Moved {
    /// Its ID before.
    pub was: Id,
    /// Its ID now.
    pub id: Id,
    /// The folder it was in.
    pub from: String,
}

/// Applies an action to messages, here and on the server: `read`, `unread`,
/// `star`, `unstar`, `archive`, `trash`, `spam`, `inbox`, and the ones kept
/// in TimeStack: `pin`, `unpin`, `mute`, `unmute`, `snooze:<ms>`, `unsnooze`,
/// `stack:<name>` (docs/features/16-mail-organizing.md).
/// Returns the emails it moved, which can have another ID now.
pub async fn action(app: &AppHandle, ids: &[Id], act: &str) -> Result<Vec<Moved>, String> {
    if let Some(mark) = Mark::named(act) {
        return mark::mark(app, ids, mark, Copies::Along).await?.error.map_or(Ok(Vec::new()), Err);
    }
    // The copies of an email delivered more than once follow the one shown.
    let ids = with_store(app, |s| s.with_copies(ids))?;
    if matches!(act, "archive" | "trash" | "spam" | "inbox") {
        return move_emails(app, &ids, act).await;
    }
    // Move to a folder of your own.
    if let Some(to) = act.strip_prefix("move:") {
        if !to.starts_with(OWN) && !matches!(to, "archive" | "trash" | "spam" | "inbox") {
            return Err(format!("{to} is not a folder emails can be moved to."));
        }
        return move_emails(app, &ids, to).await;
    }
    change_here(app, &ids, |m| apply(m, act))?;
    Ok(Vec::new())
}

/// Moves emails back to the folders they were in (Undo). Their copies were
/// moved with them, so they are among these emails.
pub async fn move_back(app: &AppHandle, moved: &[Moved]) -> Result<(), String> {
    let mut by_folder: BTreeMap<&str, Vec<Id>> = BTreeMap::new();
    let mut missing = 0;
    for m in moved {
        if !ROLES.contains(&m.from.as_str()) && !m.from.starts_with(OWN) {
            return Err(format!("{} is not a folder emails can be moved back to.", m.from));
        }
        match with_store(app, |s| s.message(&m.id))? {
            Some(_) => by_folder.entry(&m.from).or_default().push(m.id.clone()),
            None => missing += 1,
        }
    }
    let mut problem = None;
    for (folder, ids) in by_folder {
        // One folder's problem does not keep the others from going back.
        if let Err(e) = move_emails(app, &ids, folder).await {
            problem.get_or_insert(e);
        }
    }
    match problem {
        Some(e) => Err(e),
        None if missing > 0 => Err(format!(
            "{missing} of {} emails could not be moved back. Use Refresh in Mail, then move them from the folder they are in.",
            moved.len()
        )),
        None => Ok(()),
    }
}

/// Moves emails to a folder (one of [`ROLES`] or one of your own), here and on their servers.
async fn move_emails(app: &AppHandle, ids: &[Id], to: &str) -> Result<Vec<Moved>, String> {
    let mut by_account: HashMap<String, Vec<Message>> = HashMap::new();
    for id in ids {
        if let Some(m) = with_store(app, |s| s.message(id))? {
            by_account.entry(m.account.to_string()).or_default().push(m);
        }
    }
    if by_account.is_empty() && !ids.is_empty() {
        return Err("This email is no longer here. Use Refresh in Mail, then try again.".to_owned());
    }
    let accounts = with_store(app, |s| s.accounts())?;
    let mut moved = Vec::new();
    // A folder of your own is in one mailbox: copies of the email in others stay.
    let mut elsewhere = false;
    for (acct, mut msgs) in by_account {
        let Some(account) = accounts.iter().find(|a| a.id.as_str() == acct) else { continue };
        if to.starts_with(OWN) && !folders::is_listed(app, &account.id, to) {
            elsewhere = true;
            continue;
        }
        // Those there already stay: moved again, they would only get another place.
        msgs.retain(|m| m.folder != to);
        // Imported mail lives only on this PC.
        let (local, msgs): (Vec<Message>, Vec<Message>) = msgs.into_iter().partition(|m| m.remote.is_empty());
        for m in &local {
            moved.extend(move_local(app, m, to)?);
        }
        if msgs.is_empty() {
            continue;
        }
        if matches!(account.kind, AccountKind::Google | AccountKind::Microsoft) {
            moved.extend(move_web(app, account, &msgs, to).await?);
            continue;
        }
        let target = match to.strip_prefix(OWN) {
            Some(path) => path.to_owned(),
            None => path_of(app, account, to).ok_or_else(|| format!("{} has no {to} folder.", account.name))?,
        };
        let mut conn = connect(app, account).await?;
        for m in &msgs {
            moved.push(move_imap(app, account, &mut conn, m, to, &target).await?);
        }
        conn.logout().await;
    }
    if elsewhere && moved.is_empty() {
        return Err("That folder is no longer in this mailbox. Use Refresh in Mail, then try again.".to_owned());
    }
    Ok(moved)
}

/// Keeps a move here once its server has made it. `place` is the email's
/// new key and place there, when they changed and the server said them.
fn moved_here(
    app: &AppHandle,
    account: &Account,
    m: &Message,
    to: &str,
    place: Option<(String, String)>,
) -> Result<Moved, String> {
    let id = if let Some((key, remote)) = place {
        let id = local_id(account, &key);
        touch(&[m.id.clone(), id.clone()]);
        with_store(app, |s| s.move_message(&m.id, &id, &remote, to))?;
        id
    } else {
        change_here(app, std::slice::from_ref(&m.id), |m| to.clone_into(&mut m.folder))?;
        m.id.clone()
    };
    Ok(Moved { was: m.id.clone(), id, from: m.folder.clone() })
}

/// Moves an email on its IMAP server, and finds out where it went.
async fn move_imap(
    app: &AppHandle,
    account: &Account,
    conn: &mut Conn,
    m: &Message,
    to: &str,
    target: &str,
) -> Result<Moved, String> {
    let (path, uid) = mark::imap_place(&m.remote).ok_or_else(|| "An email has no place on the server.".to_owned())?;
    let home = m.folder.strip_prefix(OWN).map(str::to_owned).or_else(|| path_of(app, account, &m.folder));
    let (path, uid) = match home.filter(|home| home != path) {
        // Moved there before, by a version or on a server that did not say its new UID.
        Some(home) => {
            let found = conn.find(&home, &m.message_id).await.map_err(|e| e.to_string())?;
            let uid =
                found.ok_or_else(|| format!("“{}” was not found in {home}. Use Refresh in Mail, then try again.", m.subject))?;
            (home, uid)
        }
        None => {
            select_known(app, account, conn, path).await?;
            (path.to_owned(), uid)
        }
    };
    let _moving = Moving::start(&m.id);
    let new = match conn.move_to(uid, target).await.map_err(|e| e.to_string())? {
        Some(new) => Some(new),
        // The server does not say it. Not finding it leaves the email to the next sync.
        None => conn.find(target, &m.message_id).await.unwrap_or_else(|e| {
            tracing::warn!(folder = %target, "mail: looking for a moved email: {e}");
            None
        }),
    };
    if m.folder == "archive" {
        // Gmail's All Mail keeps an email that is moved out of it: then it is read there again.
        missed::keep(app, &missed_key(account, &path), [(uid.to_string().as_str(), Asked::NotYet)])?;
    }
    moved_here(app, account, m, to, new.map(|uid| (format!("{target}/{uid}"), format!("{target}\n{uid}"))))
}

/// Moves Gmail and Outlook emails.
async fn move_web(app: &AppHandle, account: &Account, msgs: &[Message], to: &str) -> Result<Vec<Moved>, String> {
    let token = crate::providers::access_token(app, account).await?;
    let base = crate::providers::mail_base(account.kind);
    let mut moved = Vec::new();
    for m in msgs {
        let id = m.remote.as_str();
        let _moving = Moving::start(&m.id);
        let place = if account.kind == AccountKind::Google {
            let c = gmail::Client::with_http(crate::net::mail(app), &token, &base);
            // Folders are labels, and the ID stays. Sent and drafts keep theirs in Trash.
            // Moved out of a label of your own, it loses that label.
            let mut out: Vec<&str> = m.folder.strip_prefix(OWN).into_iter().collect();
            let done = match to {
                "trash" => c.trash(id).await,
                "spam" => {
                    out.extend(["INBOX", "TRASH"]);
                    c.modify(id, &["SPAM"], &out).await
                }
                "inbox" => {
                    out.extend(["TRASH", "SPAM"]);
                    c.modify(id, &["INBOX"], &out).await
                }
                _ => {
                    out.extend(["INBOX", "TRASH", "SPAM"]);
                    let add: Vec<&str> = to.strip_prefix(OWN).into_iter().collect();
                    c.modify(id, &add, &out).await
                }
            };
            done.map_err(|e| e.to_string())?;
            None
        } else {
            let c = graph::Client::with_http(crate::net::mail(app), &token, &base);
            let folder = match to.strip_prefix(OWN) {
                Some(own) => own,
                None => {
                    graph::FOLDERS
                        .iter()
                        .find(|(_, role)| *role == to)
                        .ok_or_else(|| format!("{} has no {to} folder.", account.name))?
                        .0
                }
            };
            // Outlook gives a moved email another ID.
            c.move_to(id, folder).await.map_err(|e| e.to_string())?.map(|new| (new.clone(), new))
        };
        moved.push(moved_here(app, account, m, to, place)?);
    }
    Ok(moved)
}

/// Moves an email that lives only on this PC. A draft kept here is removed
/// instead of moved to Trash, so there is nothing to move back.
fn move_local(app: &AppHandle, m: &Message, to: &str) -> Result<Option<Moved>, String> {
    if to == "trash" && open_draft(app, &m.id)?.is_some() {
        delete_draft(app, &m.id)?;
        return Ok(None);
    }
    change_here(app, std::slice::from_ref(&m.id), |m| to.clone_into(&mut m.folder))?;
    Ok(Some(Moved { was: m.id.clone(), id: m.id.clone(), from: m.folder.clone() }))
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
    it.remote = Some(timestack_core::Remote {
        uid: s.uid.clone(),
        href: String::new(),
        etag: String::new(),
        recurring: false,
        series: String::new(),
    });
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
    use timestack_core::Id;
    use timestack_mail::MailError;
    use timestack_store::Place;

    use super::{Asked, DAY_MS, Moving, NEW_FLAGS, Period, Read, Touched, answered, moving, newest_only, same_uids};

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
    fn only_the_newest_emails_of_a_large_folder_are_looked_at_each_time() {
        let place = |uid: u32, here| {
            (Place { id: Id::from_string(uid.to_string()), remote: String::new(), unread: false, starred: false }, uid, here)
        };
        let count = u32::try_from(NEW_FLAGS).unwrap();
        let mut few: Vec<_> = (1..=count).map(|uid| place(uid, true)).collect();
        newest_only(&mut few);
        assert_eq!(few.len(), NEW_FLAGS, "all of a smaller folder");
        let mut many: Vec<_> = (1..=count + 5).map(|uid| place(uid, true)).chain([place(1, false)]).collect();
        newest_only(&mut many);
        assert_eq!(many.len(), NEW_FLAGS + 1, "the newest, and one that is now in another folder");
        assert!(many.iter().all(|(_, uid, here)| !here || *uid > 5), "not the oldest");
    }

    #[test]
    fn older_email_is_never_news() {
        assert!(!Read::Older.is_news(10 * DAY_MS, 10 * DAY_MS), "not even from today");
    }

    #[test]
    fn an_email_read_late_is_news_for_a_day() {
        let now = 10 * DAY_MS;
        for read in [Read::First, Read::New] {
            assert!(read.is_news(0, now), "its age does not matter ({read:?})");
        }
        assert!(Read::Late.is_news(now - DAY_MS + 1, now), "read a little late");
        assert!(!Read::Late.is_news(now - DAY_MS, now), "too old to announce or answer");
    }

    #[test]
    fn only_an_email_that_is_gone_is_not_asked_for_again() {
        let mut failed = 0;
        for e in [MailError::Token, MailError::Api("the server answered 429".into())] {
            assert_eq!(answered::<()>(&Err(e), &mut failed), Asked::Failed, "busy or refused");
        }
        assert_eq!(failed, 2, "failures in a row");
        assert_eq!(answered::<()>(&Err(MailError::Gone), &mut failed), Asked::Done, "gone from the server");
        assert_eq!(failed, 0, "which is an answer");
    }

    #[test]
    fn an_email_is_being_moved_until_every_move_of_it_ends() {
        let id = Id::from_string("being-moved");
        let first = Moving::start(&id);
        let second = Moving::start(&id);
        drop(first);
        assert!(moving(&id), "the second move is still on its way");
        drop(second);
        assert!(!moving(&id), "both have ended");
    }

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
