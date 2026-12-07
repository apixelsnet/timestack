//! Older email: what is in the offline period but further back than syncs
//! read on their own. It can be many gigabytes, so it is downloaded only for
//! the mailboxes it was asked for, after showing what it takes ([`costs`]).
//! It runs in the background beside the syncs, newest email first, at most
//! [`DAY_BYTES`] a day for each mailbox, and goes on after a restart: what is
//! left is what the server has and this PC does not.
//!
//! Feature doc: docs/features/29-storage-backup-and-import.md

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use timestack_core::{Account, AccountKind, Id, now_ms};
use timestack_mail::imap::{Conn, Fetched};
use timestack_mail::{MailError, gmail, graph};
use timestack_store::Store;

use crate::mail::{self, Period, Sent};
use crate::mark::in_background;
use crate::missed;
use crate::sync::with_store;

/// The most bytes downloaded for a mailbox in a day; the batch that reaches
/// it is finished. Google allows Workspace accounts 2,500 MB a day over IMAP,
/// and can block one above that for up to 24 hours. The rest is for the syncs
/// and for other apps.
const DAY_BYTES: u64 = 1_000_000_000;
/// The folders it reads. Trash, Spam and Drafts are left out.
const ROLES: [&str; 3] = ["inbox", "sent", "archive"];
/// Emails asked for at a time.
const BATCH: usize = 10;
/// Emails looked up in the database at a time, and the pause after each, so
/// whoever waits for the database gets it.
const LOOK_UP: usize = 200;
const PAUSE: Duration = Duration::from_millis(5);
/// How often an email the server does not send is asked for.
const TRIES: u32 = 3;
/// Batches in a row of which nothing came, after which it waits.
const STOP_AFTER: u32 = 5;
/// The wait after a problem, and before looking whether a new day has begun.
const WAIT_MS: i64 = 5 * 60_000;
/// How long counting one mailbox can take.
const COUNT_TIME: Duration = Duration::from_secs(180);
/// How often the window reads its lists again meanwhile.
const SHOW_EVERY: Duration = Duration::from_secs(60);
/// The size of an email when this PC has none to go by.
const USUAL_BYTES: u64 = 75_000;

const FIRST_SYNC: &str = "Its first sync has not finished yet.";

/// What downloading a mailbox's older email would take.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cost {
    account: Id,
    name: String,
    address: String,
    /// Whether older email can be downloaded for this kind of mailbox.
    available: bool,
    emails: usize,
    /// About how much space they take, by the size of those already here.
    bytes: u64,
    /// The fewest days it takes.
    days: u64,
    /// Why they could not be counted.
    error: Option<String>,
}

/// What a download is doing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum State {
    /// To start, or to go on after a problem.
    #[default]
    Waiting,
    Counting,
    Downloading,
    /// Until tomorrow: the day's limit is reached.
    Tomorrow,
    Done,
}

/// How far a mailbox's download is.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    account: Id,
    name: String,
    state: State,
    done: usize,
    total: usize,
    /// Emails the server did not send.
    failed: usize,
    /// Why it waits.
    error: Option<String>,
}

/// What is known of a mailbox's download while TimeStack runs.
#[derive(Default)]
struct Job {
    running: bool,
    state: State,
    done: usize,
    total: usize,
    error: Option<String>,
    /// The earliest time to go on, Unix milliseconds.
    next: i64,
    /// How often each email was not sent.
    tries: HashMap<String, u32>,
}

impl Job {
    fn given_up(&self, key: &str) -> bool {
        self.tries.get(key).is_some_and(|n| *n >= TRIES)
    }

    fn failed(&self) -> usize {
        self.tries.values().filter(|n| **n >= TRIES).count()
    }
}

static JOBS: Mutex<BTreeMap<String, Job>> = Mutex::new(BTreeMap::new());

fn jobs() -> MutexGuard<'static, BTreeMap<String, Job>> {
    JOBS.lock().unwrap_or_else(PoisonError::into_inner)
}

fn with_job<T>(id: &Id, f: impl FnOnce(&mut Job) -> T) -> T {
    f(jobs().entry(id.to_string()).or_default())
}

/// Marks a mailbox's download as running until dropped.
struct Busy(Id);

impl Busy {
    /// `None` when it runs already, or is to wait.
    fn take(id: &Id) -> Option<Self> {
        with_job(id, |job| {
            if job.running || job.next > now_ms() {
                return None;
            }
            job.running = true;
            Some(Self(id.clone()))
        })
    }
}

impl Drop for Busy {
    fn drop(&mut self) {
        with_job(&self.0, |job| job.running = false);
    }
}

/// How a run ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum End {
    /// Nothing is left to ask for.
    All,
    /// Some emails were not sent and are asked for again.
    Again,
    /// The day's limit is reached.
    Tomorrow,
    /// It was stopped, or the offline period changed.
    Stopped,
}

/// Where the period asked for is kept, until all of it is here.
fn wanted_key(id: &Id) -> String {
    format!("older:{id}")
}

/// Where the period last asked for is kept, also after that.
fn got_key(id: &Id) -> String {
    format!("older-got:{id}")
}

/// Where the day and the bytes downloaded on it are kept.
fn day_key(id: &Id) -> String {
    format!("older-day:{id}")
}

/// Mailboxes whose older email can be downloaded: all kinds with mail.
fn available(account: &Account) -> bool {
    account.mail && matches!(account.kind, AccountKind::Imap | AccountKind::Google | AccountKind::Microsoft)
}

fn has_mail(account: &Account) -> bool {
    available(account)
}

/// The bytes left of a day's limit, by what is kept under [`day_key`].
fn left_of(stored: Option<&str>, today: &str) -> u64 {
    let used = stored
        .and_then(|s| s.split_once('|'))
        .filter(|(day, _)| *day == today)
        .and_then(|(_, bytes)| bytes.parse().ok())
        .unwrap_or(0);
    DAY_BYTES.saturating_sub(used)
}

fn today() -> String {
    jiff::ZonedDateTime::now().date().to_string()
}

const fn days_for(bytes: u64) -> u64 {
    bytes.div_ceil(DAY_BYTES)
}

/// The Gmail search for older email. What syncs may still be reading is left
/// out: new email is announced, and older email is not.
fn gmail_query(period: Period) -> String {
    format!("{} older_than:2d -in:spam -in:trash -in:drafts", period.gmail()).trim_start().to_owned()
}

/// Counts the older email of every mailbox, and about what downloading it takes.
pub async fn costs(app: &AppHandle, period: &str) -> Result<Vec<Cost>, String> {
    let period = Period::named(Some(period));
    let accounts = in_background(app, |app| with_store(app, |s| s.accounts())).await?;
    let each = accounts.into_iter().filter(has_mail).map(|account| async move {
        let found = match tokio::time::timeout(COUNT_TIME, cost(app, &account, period)).await {
            Ok(found) => found,
            Err(_) => Err("Counting took too long.".to_owned()),
        };
        let (emails, bytes, error) = match found {
            Ok((emails, bytes)) => (emails, bytes, None),
            Err(e) => (0, 0, Some(e)),
        };
        Cost {
            available: available(&account),
            account: account.id,
            name: account.name,
            address: account.user,
            emails,
            bytes,
            days: days_for(bytes),
            error,
        }
    });
    Ok(futures_util::future::join_all(each).await)
}

async fn cost(app: &AppHandle, account: &Account, period: Period) -> Result<(usize, u64), String> {
    if !available(account) {
        return Ok((0, 0));
    }
    let emails = if account.kind == AccountKind::Google {
        gmail_ids(app, account, period).await?.len()
    } else if account.kind == AccountKind::Microsoft {
        outlook_folders(app, account, period).await?.iter().map(|f| f.ids.len()).sum()
    } else {
        let mut conn = mail::connect(app, account).await?;
        let folders = imap_folders(app, account, &mut conn, period).await;
        conn.logout().await;
        folders?.iter().map(|f| f.uids.len()).sum()
    };
    let id = account.id.clone();
    let average = in_background(app, move |app| {
        with_store(app, |s| match s.mail_average(Some(&id))? {
            Some(average) => Ok(Some(average)),
            None => s.mail_average(None),
        })
    })
    .await?
    .unwrap_or(USUAL_BYTES);
    Ok((emails, average.saturating_mul(u64::try_from(emails).unwrap_or(u64::MAX))))
}

/// Downloads the older email of these mailboxes from now on. `period` is the
/// one whose cost was shown: nothing starts when another one is set.
pub fn start(app: &AppHandle, accounts: &[Id], period: &str) -> Result<(), String> {
    if mail::offline(app) != Period::named(Some(period)) {
        return Err("The Offline mail setting was not saved. Nothing was downloaded.".to_owned());
    }
    with_store(app, |s| {
        for account in s.accounts()?.iter().filter(|a| accounts.contains(&a.id) && available(a)) {
            s.set_meta(&got_key(&account.id), Some(period))?;
            s.set_meta(&wanted_key(&account.id), Some(period))?;
        }
        Ok(())
    })?;
    for id in accounts {
        with_job(id, |job| {
            job.next = 0;
            job.error = None;
            job.tries.clear();
            if !job.running {
                (job.state, job.done, job.total) = (State::Waiting, 0, 0);
            }
        });
    }
    go_on(app);
    tell(app);
    Ok(())
}

/// Stops downloading a mailbox's older email. What is here stays.
pub fn stop(app: &AppHandle, account: &Id) -> Result<(), String> {
    with_store(app, |s| {
        s.set_meta(&wanted_key(account), None)?;
        s.set_meta(&got_key(account), None)
    })?;
    tell(app);
    Ok(())
}

/// After a folder was rebuilt on its server, and its email here removed: what
/// was asked for before is downloaded again.
pub fn again(s: &mut Store, account: &Id) -> timestack_store::Result<()> {
    match s.meta(&got_key(account))? {
        Some(period) => s.set_meta(&wanted_key(account), Some(&period)),
        None => Ok(()),
    }
}

/// The downloads asked for, and those that ended since TimeStack started.
pub fn status(app: &AppHandle) -> Result<Vec<Status>, String> {
    let accounts = with_store(app, |s| {
        let mut out = Vec::new();
        for account in s.accounts()? {
            let wanted = s.meta(&wanted_key(&account.id))?.is_some();
            out.push((account, wanted));
        }
        Ok(out)
    })?;
    let (jobs, none) = (jobs(), Job::default());
    Ok(accounts
        .into_iter()
        .filter_map(|(account, wanted)| {
            let job = jobs.get(account.id.as_str()).unwrap_or(&none);
            (wanted || job.state == State::Done).then(|| Status {
                state: job.state,
                done: job.done,
                total: job.total,
                failed: job.failed(),
                error: job.error.clone(),
                account: account.id,
                name: account.name,
            })
        })
        .collect())
}

fn tell(app: &AppHandle) {
    let _ = app.emit("older-mail", ());
}

/// Starts or goes on with the downloads asked for.
pub fn go_on(app: &AppHandle) {
    let wanted = with_store(app, |s| {
        let mut out = Vec::new();
        for account in s.accounts()?.into_iter().filter(available) {
            if let Some(period) = s.meta(&wanted_key(&account.id))? {
                out.push((account, period));
            }
        }
        Ok(out)
    });
    for (account, asked) in wanted.unwrap_or_default() {
        let Some(busy) = Busy::take(&account.id) else { continue };
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let period = Period::named(Some(&asked)).shorter(mail::offline(&app));
            let mut run =
                Run { app: &app, account: &account, asked, period, in_row: 0, some_failed: false, shown: Instant::now() };
            let ended = run.all().await;
            run.end(ended);
            // No longer running before the window reads the status.
            drop(busy);
            tell(&app);
            if with_job(&account.id, |job| job.done > 0) {
                let _ = app.emit("data-changed", ());
            }
        });
    }
}

/// One run of a mailbox's download.
struct Run<'a> {
    app: &'a AppHandle,
    account: &'a Account,
    /// The period asked for, as kept.
    asked: String,
    /// The shorter of that one and the offline period: never more than was
    /// asked for, and nothing whose body would be removed again.
    period: Period,
    /// Batches in a row of which nothing came.
    in_row: u32,
    /// Whether an email was not sent and is asked for again.
    some_failed: bool,
    /// When the window last read its lists.
    shown: Instant,
}

impl Run<'_> {
    fn end(&self, ended: Result<End, String>) {
        let id = &self.account.id;
        let (state, error, wait) = match ended {
            Ok(End::All) => {
                // Asked for again meanwhile, perhaps for longer: that is still to do.
                let saved = with_store(self.app, |s| {
                    let same = s.meta(&wanted_key(id))?.as_deref() == Some(self.asked.as_str());
                    if same { s.set_meta(&wanted_key(id), None) } else { Ok(()) }
                });
                match saved {
                    Ok(()) => (State::Done, None, 0),
                    Err(e) => (State::Waiting, Some(e), WAIT_MS),
                }
            }
            Ok(End::Again) => (State::Waiting, Some("Some emails were not sent.".to_owned()), WAIT_MS),
            Ok(End::Tomorrow) => (State::Tomorrow, None, WAIT_MS),
            Ok(End::Stopped) => (State::Waiting, None, 0),
            Err(e) => {
                tracing::warn!(account = %self.account.name, "older mail: {e}");
                (State::Waiting, Some(e), WAIT_MS)
            }
        };
        with_job(id, |job| (job.state, job.error, job.next) = (state, error, now_ms() + wait));
    }

    async fn all(&mut self) -> Result<End, String> {
        if let Some(end) = self.stopped()? {
            return Ok(end);
        }
        with_job(&self.account.id, |job| (job.state, job.done, job.total) = (State::Counting, 0, 0));
        tell(self.app);
        let end = if self.account.kind == AccountKind::Google {
            self.gmail().await?
        } else if self.account.kind == AccountKind::Microsoft {
            self.outlook().await?
        } else {
            let mut conn = mail::connect(self.app, self.account).await?;
            let end = self.imap(&mut conn).await;
            conn.logout().await;
            end?
        };
        Ok(end.unwrap_or(if self.some_failed { End::Again } else { End::All }))
    }

    /// Why to stop here, if there is a reason.
    fn stopped(&self) -> Result<Option<End>, String> {
        let id = &self.account.id;
        let (wanted, day) = with_store(self.app, |s| {
            let here = s.accounts()?.iter().any(|a| a.id == *id);
            Ok((s.meta(&wanted_key(id))?.filter(|_| here), s.meta(&day_key(id))?))
        })?;
        let same = wanted.as_deref() == Some(self.asked.as_str())
            && Period::named(Some(&self.asked)).shorter(mail::offline(self.app)) == self.period;
        Ok(if !same {
            Some(End::Stopped)
        } else if left_of(day.as_deref(), &today()) == 0 {
            Some(End::Tomorrow)
        } else {
            None
        })
    }

    fn begin(&self, total: usize) {
        with_job(&self.account.id, |job| (job.state, job.error, job.total) = (State::Downloading, None, total));
        tell(self.app);
    }

    /// Counts what was downloaded toward the day's limit.
    fn downloaded(&self, bytes: usize) -> Result<(), String> {
        let (key, today) = (day_key(&self.account.id), today());
        with_store(self.app, |s| {
            let used = DAY_BYTES - left_of(s.meta(&key)?.as_deref(), &today);
            let used = used.saturating_add(u64::try_from(bytes).unwrap_or(u64::MAX));
            s.set_meta(&key, Some(&format!("{today}|{used}")))
        })
    }

    /// Ends a batch: which of its emails did not come, how many it had, and whether any came.
    fn batch_done(&mut self, missing: &[String], emails: usize, some_came: bool) -> Result<(), String> {
        let retry = with_job(&self.account.id, |job| {
            job.done += emails;
            for key in missing {
                *job.tries.entry(key.clone()).or_default() += 1;
            }
            missing.iter().any(|key| !job.given_up(key))
        });
        self.some_failed |= retry;
        tell(self.app);
        if self.shown.elapsed() > SHOW_EVERY {
            self.shown = Instant::now();
            let _ = self.app.emit("data-changed", ());
        }
        self.in_row = if some_came || missing.is_empty() { 0 } else { self.in_row + 1 };
        if self.in_row >= STOP_AFTER { Err("The mail server is not sending email now.".to_owned()) } else { Ok(()) }
    }

    /// Keeps an email on a thread for database work.
    async fn keep(&self, role: String, key: String, remote: String, email: Email) -> Result<(), String> {
        let account = self.account.clone();
        in_background(self.app, move |app| {
            let Email { raw, seen, flagged } = &email;
            mail::keep_older(app, &account, &role, Sent { key: &key, remote, raw, seen: *seen, flagged: *flagged })
        })
        .await?;
        tokio::time::sleep(PAUSE).await;
        Ok(())
    }

    async fn imap(&mut self, conn: &mut Conn) -> Result<Option<End>, String> {
        let mut folders = imap_folders(self.app, self.account, conn, self.period).await?;
        with_job(&self.account.id, |job| {
            for f in &mut folders {
                f.uids.retain(|uid| !job.given_up(&format!("{}/{uid}", f.path)));
            }
        });
        self.begin(folders.iter().map(|f| f.uids.len()).sum());
        for f in folders.iter().filter(|f| !f.uids.is_empty()) {
            if conn.select(&f.path).await.map_err(|e| e.to_string())? != f.validity {
                return Err(format!("{} was rebuilt on the mail server.", f.path));
            }
            for uids in f.uids.chunks(BATCH) {
                if let Some(end) = self.stopped()? {
                    return Ok(Some(end));
                }
                let got = fetch(conn, uids).await?;
                // All of it first: what cannot be kept was downloaded too.
                self.downloaded(got.iter().filter_map(|one| one.raw.as_ref()).map(Vec::len).sum())?;
                let mut left: HashSet<u32> = uids.iter().copied().collect();
                for one in got {
                    // A server can also tell of other emails, or send only flags.
                    let Some(raw) = one.raw.filter(|raw| !raw.is_empty()) else { continue };
                    if left.remove(&one.uid) {
                        let (key, remote) = (format!("{}/{}", f.path, one.uid), format!("{}\n{}", f.path, one.uid));
                        self.keep(f.role.to_owned(), key, remote, Email { raw, seen: one.seen, flagged: one.flagged }).await?;
                    }
                }
                let missing: Vec<String> = left.iter().map(|uid| format!("{}/{uid}", f.path)).collect();
                self.batch_done(&missing, uids.len(), missing.len() < uids.len())?;
            }
        }
        Ok(None)
    }

    async fn gmail(&mut self) -> Result<Option<End>, String> {
        let mut ids = gmail_ids(self.app, self.account, self.period).await?;
        with_job(&self.account.id, |job| ids.retain(|id| !job.given_up(id)));
        self.begin(ids.len());
        for some in ids.chunks(BATCH) {
            if let Some(end) = self.stopped()? {
                return Ok(Some(end));
            }
            // For each batch: a token lasts an hour, and all of them can take days.
            let c = gmail_client(self.app, self.account).await?;
            let mut missing = Vec::new();
            for id in some {
                match c.get_raw(id).await {
                    Ok((g, raw)) => {
                        self.downloaded(raw.len())?;
                        let email = Email { raw, seen: !g.unread(), flagged: g.starred() };
                        self.keep(g.folder(), id.clone(), id.clone(), email).await?;
                    }
                    Err(MailError::Gone) => {}
                    Err(e) => {
                        tracing::warn!("older mail: an email was not sent: {e}");
                        missing.push(id.clone());
                    }
                }
            }
            self.batch_done(&missing, some.len(), missing.len() < some.len())?;
        }
        Ok(None)
    }
}

impl Run<'_> {
    /// As [`Run::gmail`], folder by folder. Once a folder's emails are all
    /// here (or given up), the link that lists them is left for its next sync,
    /// so changes to them reach this PC from then on.
    async fn outlook(&mut self) -> Result<Option<End>, String> {
        let mut folders = outlook_folders(self.app, self.account, self.period).await?;
        with_job(&self.account.id, |job| {
            for f in &mut folders {
                f.ids.retain(|m| !job.given_up(&m.id));
            }
        });
        self.begin(folders.iter().map(|f| f.ids.len()).sum());
        for f in &folders {
            let failed_before = self.some_failed;
            self.some_failed = false;
            for some in f.ids.chunks(BATCH) {
                if let Some(end) = self.stopped()? {
                    return Ok(Some(end));
                }
                let c = graph_client(self.app, self.account).await?;
                let mut missing = Vec::new();
                for m in some {
                    match c.mime(&m.id).await {
                        Ok(raw) => {
                            self.downloaded(raw.len())?;
                            let email = Email { raw, seen: m.is_read, flagged: m.flagged() };
                            self.keep(f.role.to_owned(), m.id.clone(), m.id.clone(), email).await?;
                        }
                        Err(MailError::Gone) => {}
                        Err(e) => {
                            tracing::warn!("older mail: an email was not sent: {e}");
                            missing.push(m.id.clone());
                        }
                    }
                }
                self.batch_done(&missing, some.len(), missing.len() < some.len())?;
            }
            if !self.some_failed {
                let (key, link) = (mail::graph_next_key(self.account, f.wk), f.link.clone());
                with_store(self.app, |s| s.set_meta(&key, Some(&link)))?;
            }
            self.some_failed |= failed_before;
        }
        Ok(None)
    }
}

/// An email as its server sent it.
struct Email {
    raw: Vec<u8>,
    seen: bool,
    flagged: bool,
}

/// The emails of a batch. When the server refuses it, each is asked for
/// alone, because one that cannot be read can fail all of them.
async fn fetch(conn: &mut Conn, uids: &[u32]) -> Result<Vec<Fetched>, String> {
    match conn.fetch(uids).await {
        Ok(got) => return Ok(got),
        Err(e) if conn.lost() => return Err(e.to_string()),
        Err(e) => tracing::warn!(emails = uids.len(), "older mail: not sent: {e}"),
    }
    let mut got = Vec::new();
    for uid in uids {
        match conn.fetch(&[*uid]).await {
            Ok(one) => got.extend(one),
            Err(e) if conn.lost() => return Err(e.to_string()),
            Err(e) => tracing::warn!(uid, "older mail: not sent: {e}"),
        }
    }
    Ok(got)
}

/// A folder and its emails to download, newest first.
struct Folder {
    path: String,
    role: &'static str,
    validity: u32,
    uids: Vec<u32>,
}

/// The emails of the period that a mailbox's folders have and this PC does
/// not. Those a sync still has to read or ask for again are left to it.
async fn imap_folders(app: &AppHandle, account: &Account, conn: &mut Conn, period: Period) -> Result<Vec<Folder>, String> {
    if account.synced == 0 {
        return Err(FIRST_SYNC.to_owned());
    }
    let said = |e: MailError| e.to_string();
    let all = conn.folders().await.map_err(said)?;
    let is_gmail = conn.is_gmail().await.map_err(said)?;
    let since = period.imap();
    let mut out = Vec::new();
    for role in ROLES {
        let Some(path) = all.iter().find(|f| f.role == role).map(|f| f.path.clone()) else { continue };
        let validity = match conn.select(&path).await {
            Ok(validity) => validity,
            Err(e) if conn.lost() || role == "inbox" => return Err(e.to_string()),
            Err(e) => {
                tracing::warn!(folder = %path, "older mail: {e}");
                continue;
            }
        };
        let Some(last) = mail::read_up_to(app, account, &path, validity)? else {
            if role == "inbox" {
                return Err(FIRST_SYNC.to_owned());
            }
            // Syncs cannot read this folder, so its email would never be updated.
            continue;
        };
        let found =
            if is_gmail && role == "archive" { conn.gmail_archived_since(&since).await } else { conn.uids_since(&since).await };
        let mut found = found.map_err(said)?;
        if last == 0 {
            // Nothing was recent enough for a sync to read, so the next one goes by date too.
            let recent = conn.uids_since(&mail::offline(app).synced().imap()).await.map_err(said)?;
            let recent: HashSet<u32> = recent.into_iter().collect();
            found.retain(|uid| !recent.contains(uid));
        } else {
            found.retain(|uid| *uid <= last);
        }
        let late: HashSet<String> = missed::all(app, &mail::missed_key(account, &path))?.into_iter().collect();
        found.retain(|uid| !late.contains(&uid.to_string()));
        let mut uids = Vec::new();
        for some in found.chunks(LOOK_UP) {
            let (some, account, path) = (some.to_vec(), account.clone(), path.clone());
            let new = in_background(app, move |app| with_store(app, |s| mail::uids_not_here(s, &account, &path, role, &some)));
            uids.extend(new.await?);
            tokio::time::sleep(PAUSE).await;
        }
        uids.reverse();
        out.push(Folder { path, role, validity, uids });
    }
    Ok(out)
}

/// An Outlook folder: its emails of the period that this PC does not have,
/// newest first, and the link that lists all of the period, for its syncs.
struct OutlookFolder {
    wk: &'static str,
    role: &'static str,
    link: String,
    ids: Vec<graph::MsMail>,
}

async fn graph_client(app: &AppHandle, account: &Account) -> Result<graph::Client, String> {
    let token = crate::providers::access_token(app, account).await?;
    Ok(graph::Client::with_http(crate::net::mail(app), &token, &crate::providers::mail_base(account.kind)))
}

/// As [`imap_folders`], for an Outlook mailbox: the period of each folder is
/// listed afresh (IDs, flags and dates only). Those a sync still has to ask
/// for again are left to it.
async fn outlook_folders(app: &AppHandle, account: &Account, period: Period) -> Result<Vec<OutlookFolder>, String> {
    if account.synced == 0 {
        return Err(FIRST_SYNC.to_owned());
    }
    let c = graph_client(app, account).await?;
    let since = period.graph();
    let mut out = Vec::new();
    for (wk, role) in graph::FOLDERS.into_iter().filter(|(_, role)| ROLES.contains(role)) {
        let listed = c.delta(wk, &since, None).await.map_err(|e| e.to_string())?;
        let late: HashSet<String> = missed::all(app, &format!("graphmail-missed:{}:{wk}", account.id))?.into_iter().collect();
        let mut found: Vec<graph::MsMail> = listed.changed.into_iter().filter(|m| !late.contains(&m.id)).collect();
        found.sort_by(|a, b| b.received_date_time.cmp(&a.received_date_time));
        let mut ids = Vec::new();
        for some in found.chunks(LOOK_UP) {
            let (some, account) = (some.to_vec(), account.clone());
            let keys: Vec<String> = some.iter().map(|m| m.id.clone()).collect();
            let new: HashSet<String> = in_background(app, move |app| with_store(app, |s| mail::not_here(s, &account, &keys)))
                .await?
                .into_iter()
                .collect();
            ids.extend(some.into_iter().filter(|m| new.contains(&m.id)));
            tokio::time::sleep(PAUSE).await;
        }
        out.push(OutlookFolder { wk, role, link: listed.link, ids });
    }
    Ok(out)
}

async fn gmail_client(app: &AppHandle, account: &Account) -> Result<gmail::Client, String> {
    let token = crate::providers::access_token(app, account).await?;
    Ok(gmail::Client::with_http(crate::net::mail(app), &token, &crate::providers::mail_base(account.kind)))
}

/// As [`imap_folders`], for a mailbox signed in with Google.
async fn gmail_ids(app: &AppHandle, account: &Account, period: Period) -> Result<Vec<String>, String> {
    if account.synced == 0 {
        return Err(FIRST_SYNC.to_owned());
    }
    let c = gmail_client(app, account).await?;
    let mut found = c.list(&gmail_query(period), usize::MAX).await.map_err(|e| e.to_string())?;
    let late: HashSet<String> = missed::all(app, &format!("gmail-missed:{}", account.id))?.into_iter().collect();
    found.retain(|id| !late.contains(id));
    let mut ids = Vec::new();
    for some in found.chunks(LOOK_UP) {
        let (some, account) = (some.to_vec(), account.clone());
        ids.extend(in_background(app, move |app| with_store(app, |s| mail::not_here(s, &account, &some))).await?);
        tokio::time::sleep(PAUSE).await;
    }
    Ok(ids)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_days_limit_starts_again_the_next_day() {
        assert_eq!(left_of(None, "2026-11-30"), DAY_BYTES, "nothing downloaded yet");
        assert_eq!(left_of(Some("2026-11-30|400"), "2026-11-30"), DAY_BYTES - 400, "what is left of today's");
        assert_eq!(left_of(Some("2026-11-30|9999999999"), "2026-11-30"), 0, "a last batch can go over it");
        assert_eq!(left_of(Some("2026-11-29|9999999999"), "2026-11-30"), DAY_BYTES, "yesterday's does not count");
        assert_eq!(left_of(Some("not a day"), "2026-11-30"), DAY_BYTES, "nor what cannot be read");
        assert_eq!([0, 1, DAY_BYTES, DAY_BYTES + 1].map(days_for), [0, 1, 1, 2], "the fewest days");
    }

    #[test]
    fn gmail_is_asked_only_for_settled_email_outside_trash_spam_and_drafts() {
        assert_eq!(gmail_query(Period::named(Some("all"))), "older_than:2d -in:spam -in:trash -in:drafts", "all mail");
        let year = gmail_query(Period::named(Some("365")));
        assert_eq!(year, "newer_than:365d older_than:2d -in:spam -in:trash -in:drafts", "a year");
    }

    #[test]
    fn an_email_is_given_up_after_three_tries() {
        let mut job = Job::default();
        job.tries.insert("INBOX/1".into(), TRIES - 1);
        job.tries.insert("INBOX/2".into(), TRIES);
        assert!(!job.given_up("INBOX/1") && job.given_up("INBOX/2") && !job.given_up("INBOX/3"), "by its own tries");
        assert_eq!(job.failed(), 1, "only those given up are said to have failed");
    }

    #[test]
    fn a_download_runs_once_and_waits_its_time() {
        let id = Id::from_string("older-busy-test");
        let busy = Busy::take(&id).expect("free");
        assert!(Busy::take(&id).is_none(), "already running");
        drop(busy);
        with_job(&id, |job| job.next = now_ms() + WAIT_MS);
        assert!(Busy::take(&id).is_none(), "waiting");
        with_job(&id, |job| job.next = 0);
        assert!(Busy::take(&id).is_some(), "its time has come");
    }
}
