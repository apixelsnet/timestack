//! Contacts kept in step with an account's address book (Google Contacts,
//! Outlook, CardDAV), when the person turned it on for the account: a change
//! here goes there after a moment, and each sync of the account brings in
//! theirs.
//!
//! What both sides last had is kept with each person (`person-seen:<person>`), so
//! a change on one side is told from one on the other, and nothing needs a list
//! of changes to send: a person who differs from what was seen here is to be
//! sent. Someone deleted here waits in `person-gone:<person>` for a moment, so
//! that Undo takes them back before anything is deleted at the account.
//!
//! Feature doc: docs/features/38-contacts.md

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};
use timestack_calendar::CalendarError;
use timestack_calendar::contacts::{Book, Changes, Known, Remote};
use timestack_core::contact::PersonLink;
use timestack_core::contact_sync::{Field, Seen, differs};
use timestack_core::{Account, AccountKind, Id, Person, now_ms};
use timestack_store::Store;

use crate::app::AppState;
use crate::sync::with_store;

/// How long someone deleted here waits before being deleted at the account, in
/// milliseconds: longer than Undo is offered.
const UNDO: i64 = 10_000;
/// How often an account's contacts are read, in milliseconds. Its calendars and
/// mail are read every 2 minutes.
const EVERY: i64 = 600_000;
/// How long an account may take to list someone just written, in milliseconds.
const LAG: i64 = 3_600_000;
const GONE: &str = "person-gone:";
const SIGN_IN: &str = "The account needs to be signed in again to sync its contacts.";

/// An account's contacts sync, kept in `contacts:<account>` while it is on.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Synced {
    /// Where to go on reading from.
    #[serde(default)]
    state: String,
}

/// Someone deleted here who is still at the account.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Gone {
    #[serde(flatten)]
    link: PersonLink,
    /// When, Unix milliseconds.
    at: i64,
}

fn key(account: &Id) -> String {
    format!("contacts:{account}")
}

fn seen_key(person: &Id) -> String {
    format!("person-seen:{person}")
}

fn gone_key(person: &Id) -> String {
    format!("{GONE}{person}")
}

/// Set when the account's newest sign-in allows contacts.
fn grant_key(account: &Id) -> String {
    format!("contact-grant:{account}")
}

/// Set when the provider refused contacts as not allowed.
fn refused_key(account: &Id) -> String {
    format!("contact-refused:{account}")
}

type Stored<T> = timestack_store::Result<T>;

/// Whether an account can have its contacts synced.
pub fn possible(kind: AccountKind) -> bool {
    matches!(kind, AccountKind::Google | AccountKind::Microsoft | AccountKind::CalDav)
}

/// Whether an account's contacts are synced.
///
/// # Errors
/// When the database cannot be read.
pub fn is_on(s: &Store, account: &Id) -> Stored<bool> {
    Ok(s.meta(&key(account))?.is_some())
}

/// Whether an account must be signed in again before its contacts sync: they are
/// turned on, and its sign-in does not allow them.
///
/// # Errors
/// When the database cannot be read.
pub fn needs_sign_in(s: &Store, account: &Account) -> Stored<bool> {
    Ok(is_on(s, &account.id)? && !allowed(s, account)?)
}

/// Whether an account's sign-in lets TimeStack use its contacts. A `CalDAV`
/// password is for the whole account.
fn allowed(s: &Store, account: &Account) -> Stored<bool> {
    let signed_in = matches!(account.kind, AccountKind::Google | AccountKind::Microsoft);
    Ok(!signed_in || (s.meta(&grant_key(&account.id))?.is_some() && s.meta(&refused_key(&account.id))?.is_none()))
}

/// Records whether an account's newest sign-in allows contacts.
///
/// # Errors
/// When the database cannot be written.
pub fn granted(app: &AppHandle, account: &Id, yes: bool) -> Result<(), String> {
    with_store(app, |s| {
        s.set_meta(&grant_key(account), yes.then_some("1"))?;
        if yes { s.set_meta(&refused_key(account), None) } else { Ok(()) }
    })
}

/// The accounts whose contacts sync.
fn accounts_on(s: &Store) -> Stored<Vec<Id>> {
    let all = s.meta_prefixed("contacts:")?;
    Ok(all.into_iter().map(|(k, _)| Id::from_string(k.trim_start_matches("contacts:").to_owned())).collect())
}

fn seen(s: &Store, person: &Id) -> Stored<Option<Seen>> {
    Ok(s.meta(&seen_key(person))?.and_then(|v| serde_json::from_str(&v).ok()))
}

fn put_seen(s: &mut Store, person: &Id, seen: Option<&Seen>) -> Stored<()> {
    let value = seen.map(serde_json::to_string).transpose()?;
    s.set_meta(&seen_key(person), value.as_deref())
}

fn linked<'a>(p: &'a Person, account: &Id) -> Option<&'a PersonLink> {
    p.link.as_ref().filter(|l| &l.account == account)
}

fn deletions(s: &Store, account: &Id) -> Stored<Vec<(String, Gone)>> {
    let all = s.meta_prefixed(GONE)?;
    Ok(all
        .into_iter()
        .filter_map(|(k, v)| serde_json::from_str::<Gone>(&v).ok().map(|g| (k, g)))
        .filter(|(_, g)| &g.link.account == account)
        .collect())
}

/// Leaves a person here as one of this PC alone.
fn unlink(s: &mut Store, p: &Person) -> Stored<()> {
    s.put_person(&Person { link: None, ..p.clone() })?;
    put_seen(s, &p.id, None)
}

/// Forgets an account: its people stay here, nothing more goes there.
///
/// # Errors
/// When the database cannot be written.
pub fn forget(s: &mut Store, account: &Id) -> Stored<()> {
    s.set_meta(&key(account), None)?;
    s.set_meta(&refused_key(account), None)?;
    for (k, _) in deletions(s, account)? {
        put_seen(s, &Id::from_string(k.trim_start_matches(GONE).to_owned()), None)?;
        s.set_meta(&k, None)?;
    }
    for p in s.people()? {
        if linked(&p, account).is_some() {
            unlink(s, &p)?;
        }
    }
    Ok(())
}

/// Forgets a removed account, and what its sign-in allowed.
///
/// # Errors
/// When the database cannot be written.
pub fn removed(s: &mut Store, account: &Id) -> Stored<()> {
    forget(s, account)?;
    s.set_meta(&grant_key(account), None)
}

/// Saves a person, settling which address book they are in: once in one they stay
/// in it, and a new one goes to the account asked for while its contacts sync.
///
/// # Errors
/// When the database cannot be written.
pub fn save(s: &mut Store, mut p: Person) -> Stored<Person> {
    let old = s.person(&p.id)?;
    p.link = match (old.and_then(|o| o.link), p.link) {
        (Some(link), _) if is_on(s, &link.account)? => Some(link),
        (_, Some(link)) if is_on(s, &link.account)? => {
            // Taken back with Undo before the deletion was sent: still there.
            let there = seen(s, &p.id)?.is_some();
            Some(PersonLink { id: if there { link.id } else { String::new() }, ..link })
        }
        _ => None,
    };
    s.set_meta(&gone_key(&p.id), None)?;
    s.put_person(&p)
}

/// Deletes a person; one in an account's address book is deleted there too, a
/// moment later. Returns that account.
///
/// # Errors
/// When the person does not exist or the database cannot be written.
pub fn delete(s: &mut Store, id: &Id) -> Stored<Option<Id>> {
    let link = s.person(id)?.and_then(|p| p.link).filter(|l| !l.id.is_empty());
    s.delete_person(id)?;
    let Some(link) = link else { return Ok(None) };
    let account = link.account.clone();
    s.set_meta(&gone_key(id), Some(&serde_json::to_string(&Gone { link, at: now_ms() })?))?;
    Ok(Some(account))
}

/// Whether anything waits to be sent to an account.
fn waiting(s: &Store, account: &Id) -> Stored<bool> {
    if !deletions(s, account)?.is_empty() {
        return Ok(true);
    }
    for p in s.people()? {
        let Some(l) = linked(&p, account) else { continue };
        if l.id.is_empty() || !seen(s, &p.id)?.unwrap_or_default().to_send(&p).is_empty() {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Takes what changed at an account. Returns whether anything changed here.
fn take(s: &mut Store, account: &Id, changes: &Changes, now: i64) -> Stored<bool> {
    let mut people = s.people()?;
    let on = accounts_on(s)?;
    let leaving: Vec<String> = deletions(s, account)?.into_iter().map(|(_, g)| g.link.id).collect();
    let mut changed = false;
    for r in &changes.people {
        let is = |id: &String| *id == r.id || r.before.contains(id);
        // Deleted here, and soon there.
        if leaving.iter().any(is) {
            continue;
        }
        let known = people.iter().position(|p| linked(p, account).is_some_and(|l| l.id == r.id));
        let known = known.or_else(|| people.iter().position(|p| linked(p, account).is_some_and(|l| is(&l.id))));
        let same = |p: &Person| match &p.link {
            // Being added there: the answer may have been lost on the way.
            Some(l) if &l.account == account => l.id.is_empty() && differs(p, &r.person).is_empty(),
            Some(l) if on.contains(&l.account) => false,
            // Of this PC alone, or of an account that no longer syncs (after a restore).
            _ => r.person.emails.iter().any(|e| p.has_address(e)),
        };
        let at = known.or_else(|| people.iter().position(same));
        let mine = match at {
            Some(i) => people[i].clone(),
            None => Person { id: Id::generate()?, ..r.person.clone() },
        };
        let before = if known.is_some() { seen(s, &mine.id)? } else { None };
        // The account still lists the version before the last one written.
        if before.as_ref().is_some_and(|b| r.stamp != 0 && r.stamp < b.stamp) {
            continue;
        }
        let (out, next) = before.as_ref().map_or_else(|| Seen::join(&mine, &r.person), |b| b.merge(&mine, &r.person));
        let mut out = out.cleaned().unwrap_or_else(|| mine.clone());
        out.link = Some(PersonLink { account: account.clone(), id: r.id.clone() });
        put_seen(s, &out.id, Some(&Seen { etag: r.etag.clone(), stamp: r.stamp, ..next }))?;
        if at.is_none() || out != mine {
            let out = s.put_person(&out)?;
            changed = true;
            match at {
                Some(i) => people[i] = out,
                None => people.push(out),
            }
        }
    }
    let gone = changes.gone.iter().map(|id| (id, false)).chain(changes.missing.iter().map(|id| (id, true)));
    for (id, only_missing) in gone {
        for (k, g) in deletions(s, account)? {
            if &g.link.id == id && !only_missing {
                s.set_meta(&k, None)?;
            }
        }
        let Some(i) = people.iter().position(|p| linked(p, account).is_some_and(|l| &l.id == id)) else { continue };
        let was = seen(s, &people[i].id)?.unwrap_or_default();
        if only_missing && now - was.written < LAG {
            continue;
        }
        let p = people.remove(i);
        // An encryption key and changes the account never got are only here.
        if p.key.is_empty() && was.to_send(&p).is_empty() {
            s.delete_person(&p.id)?;
            put_seen(s, &p.id, None)?;
        } else {
            unlink(s, &p)?;
        }
        changed = true;
    }
    Ok(changed)
}

/// What an account knows of the people linked to it.
fn known(s: &Store, account: &Id) -> Stored<Known> {
    let mut out = Known::new();
    for p in s.people()? {
        if let Some(l) = linked(&p, account).filter(|l| !l.id.is_empty()) {
            out.insert(l.id.clone(), seen(s, &p.id)?.map(|s| s.etag).unwrap_or_default());
        }
    }
    Ok(out)
}

/// Notes that a person was added to an account.
fn added(s: &mut Store, account: &Id, sent: &Person, r: &Remote) -> Stored<()> {
    let link = PersonLink { account: account.clone(), id: r.id.clone() };
    let Some(now) = s.person(&sent.id)? else {
        // Deleted here while they were being added.
        let gone = Gone { link, at: 0 };
        return s.set_meta(&gone_key(&sent.id), Some(&serde_json::to_string(&gone)?));
    };
    if now.link.as_ref().is_none_or(|l| &l.account != account) {
        return Ok(());
    }
    s.put_person(&Person { link: Some(link), ..now })?;
    let seen = Seen { there: r.person.clone(), here: sent.clone(), etag: r.etag.clone(), stamp: r.stamp, written: now_ms() };
    put_seen(s, &sent.id, Some(&seen))
}

/// Notes that parts of a person were changed at an account.
fn updated(s: &mut Store, sent: &Person, was: &Seen, fields: &[Field], r: &Remote) -> Stored<()> {
    if s.person(&sent.id)?.is_none_or(|p| p.link.is_none()) {
        return Ok(());
    }
    let next = Seen { etag: r.etag.clone(), stamp: r.stamp, written: now_ms(), ..was.clone() };
    put_seen(s, &sent.id, Some(&next.sent(sent, &r.person, fields)))
}

/// Runs something with the store.
fn db<T>(store: &Mutex<Store>, f: impl FnOnce(&mut Store) -> Stored<T>) -> Result<T, String> {
    let mut s = store.lock().map_err(|_| "The database is not available.".to_owned())?;
    f(&mut s).map_err(|e| e.to_string())
}

/// Tells one person's trouble from the account's: a person the account does not
/// take waits for the next sync, everything else ends this one.
fn one_only(store: &Mutex<Store>, account: &Id, p: &Id, e: CalendarError) -> Result<(), String> {
    match e {
        CalendarError::Auth => {
            db(store, |s| s.set_meta(&refused_key(account), Some("1")))?;
            Err(SIGN_IN.to_owned())
        }
        CalendarError::Status(400 | 409 | 412 | 422) | CalendarError::Parse(_) => {
            tracing::warn!(person = %p, "contact not sent: {e}");
            Ok(())
        }
        e => Err(e.to_string()),
    }
}

/// Sends what was changed here to an account.
async fn send(store: &Mutex<Store>, book: &Book, account: &Id, undo: i64) -> Result<(), String> {
    for (k, g) in db(store, |s| deletions(s, account))? {
        if now_ms() - g.at < undo {
            continue;
        }
        let person = Id::from_string(k.trim_start_matches(GONE).to_owned());
        match book.delete(&g.link.id).await {
            Ok(()) => db(store, |s| {
                // Taken back meanwhile: they are added again.
                let back = s.person(&person)?;
                if let Some(p) = back.filter(|p| p.link.is_some()) {
                    s.put_person(&Person { link: Some(PersonLink { account: account.clone(), id: String::new() }), ..p })?;
                }
                put_seen(s, &person, None)?;
                s.set_meta(&k, None)
            })?,
            Err(e) => one_only(store, account, &person, e)?,
        }
    }
    for p in db(store, |s| s.people())? {
        let Some(link) = linked(&p, account) else { continue };
        if link.id.is_empty() {
            match book.create(&p).await {
                Ok(r) => db(store, |s| added(s, account, &p, &r))?,
                Err(e) => one_only(store, account, &p.id, e)?,
            }
            continue;
        }
        let was = db(store, |s| seen(s, &p.id))?.unwrap_or_default();
        let fields = was.to_send(&p);
        if fields.is_empty() {
            continue;
        }
        match book.update(&link.id, &p, &fields).await {
            Ok(Some(r)) => db(store, |s| updated(s, &p, &was, &fields, &r))?,
            // Deleted there, changed here: they stay on this PC.
            Ok(None) => db(store, |s| s.person(&p.id)?.map_or(Ok(()), |p| unlink(s, &p)))?,
            Err(e) => one_only(store, account, &p.id, e)?,
        }
    }
    Ok(())
}

/// Brings an account's contacts and those here in step. Returns whether anything
/// changed here.
async fn run(store: &Mutex<Store>, book: &Book, account: &Id, undo: i64) -> Result<bool, String> {
    send(store, book, account, undo).await?;
    let (state, known) = db(store, |s| Ok((s.meta(&key(account))?, known(s, account)?)))?;
    let Some(state) = state else { return Ok(false) };
    let state: Synced = serde_json::from_str(&state).unwrap_or_default();
    let changes = match book.read(Some(&state.state), &known).await {
        Ok(c) => c,
        Err(CalendarError::Auth) => {
            db(store, |s| s.set_meta(&refused_key(account), Some("1")))?;
            return Err(SIGN_IN.to_owned());
        }
        Err(e) => return Err(e.to_string()),
    };
    let changed = db(store, |s| {
        // Turned off while it was read.
        if !is_on(s, account)? {
            return Ok(false);
        }
        let changed = take(s, account, &changes, now_ms())?;
        s.set_meta(&key(account), Some(&serde_json::to_string(&Synced { state: changes.state.clone() })?))?;
        Ok(changed)
    })?;
    // Someone who was on both sides: each gets what the other had.
    send(store, book, account, undo).await?;
    Ok(changed)
}

/// One at a time: two runs over the same people would add someone twice.
static ONE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// The address book of an account.
async fn open(app: &AppHandle, account: &Account) -> Result<Book, String> {
    let book = match account.kind {
        AccountKind::Google => {
            let token = crate::providers::access_token(app, account).await?;
            Book::google(crate::net::api(app), &token, &crate::providers::google_contacts_base())
        }
        AccountKind::Microsoft => {
            let token = crate::providers::access_token(app, account).await?;
            Book::outlook(crate::net::api(app), &token, &crate::providers::calendar_base(account.kind))
        }
        AccountKind::CalDav => {
            let url = url::Url::parse(&account.url).map_err(|e| e.to_string())?;
            let pw = zeroize::Zeroizing::new(crate::sync::password(app, account)?);
            Book::dav(&url, &account.user, &pw).await
        }
        AccountKind::Ics | AccountKind::Imap => return Err("This account has no contacts.".to_owned()),
    };
    book.map_err(|e| e.to_string())
}

/// When each account's contacts were last read, Unix milliseconds.
static READ: Mutex<BTreeMap<String, i64>> = Mutex::new(BTreeMap::new());

/// Reads contacts with the next sync of each account, however recent the last
/// time was: the person asked for a sync.
pub fn read_soon() {
    READ.lock().unwrap_or_else(PoisonError::into_inner).clear();
}

/// Whether an account's contacts are to be read again; notes that they are.
fn due(account: &Id, now: i64) -> bool {
    let mut read = READ.lock().unwrap_or_else(PoisonError::into_inner);
    if read.get(account.as_str()).is_some_and(|last| now - last < EVERY) {
        return false;
    }
    read.insert(account.to_string(), now);
    true
}

/// Syncs an account's contacts, when that is on, its sign-in allows it and the
/// last time is long enough ago.
///
/// # Errors
/// When the account refuses or cannot be reached.
pub async fn sync(app: &AppHandle, account: &Account) -> Result<(), String> {
    if !with_store(app, |s| Ok(is_on(s, &account.id)? && allowed(s, account)?))? || !due(&account.id, now_ms()) {
        return Ok(());
    }
    let one = ONE.lock().await;
    let result = match open(app, account).await {
        Ok(book) => run(&app.state::<AppState>().store, &book, &account.id, UNDO).await,
        Err(e) => Err(e),
    };
    drop(one);
    if result.is_err() {
        // Tried again with the next sync.
        READ.lock().unwrap_or_else(PoisonError::into_inner).remove(account.id.as_str());
    }
    if !matches!(result, Ok(false)) {
        let _ = app.emit("data-changed", ());
    }
    result.map(|_| ())
}

/// Sends what waits for every account whose contacts sync, in the background.
pub fn changed_all(app: &AppHandle) {
    for id in with_store(app, |s| accounts_on(s)).unwrap_or_default() {
        changed(app, &id, false);
    }
}

/// Sends a change made here to its account in the background, after a moment: a
/// deletion waits until Undo is over. What fails is sent with the next sync.
pub fn changed(app: &AppHandle, account: &Id, deleted: bool) {
    let (app, id) = (app.clone(), account.clone());
    tauri::async_runtime::spawn(async move {
        let wait = if deleted { u64::try_from(UNDO).unwrap_or(0) + 500 } else { 1000 };
        tokio::time::sleep(Duration::from_millis(wait)).await;
        if let Err(e) = flush(&app, &id).await {
            tracing::warn!("contacts not sent: {e}");
        }
    });
}

async fn flush(app: &AppHandle, id: &Id) -> Result<(), String> {
    let _one = ONE.lock().await;
    let account = with_store(app, |s| {
        let account = s.accounts()?.into_iter().find(|a| &a.id == id);
        let Some(a) = account else { return Ok(None) };
        Ok((is_on(s, id)? && allowed(s, &a)? && waiting(s, id)?).then_some(a))
    })?;
    let Some(account) = account else { return Ok(()) };
    let book = open(app, &account).await?;
    send(&app.state::<AppState>().store, &book, id, UNDO).await
}

/// Turns on syncing an account's contacts and syncs them. A Google or Microsoft
/// account signed in without them is signed in again first, in the browser.
/// Returns how many people are in step.
///
/// # Errors
/// When the sign-in does not allow contacts or the account cannot be read;
/// contacts are not synced then.
pub async fn start(app: &AppHandle, id: &Id) -> Result<usize, String> {
    let find = |s: &mut Store| Ok(s.accounts()?.into_iter().find(|a| &a.id == id));
    let mut account = with_store(app, find)?.ok_or_else(|| "The account is gone.".to_owned())?;
    if !possible(account.kind) {
        return Err("This account has no contacts.".to_owned());
    }
    if !with_store(app, |s| allowed(s, &account))? {
        account = crate::providers::sign_in_again(app, id, true).await?;
        if !with_store(app, |s| allowed(s, &account))? {
            return Err(format!(
                "{} does not let TimeStack use your contacts. Try again and allow TimeStack to see and change your contacts.",
                account.name
            ));
        }
    }
    let was_on = with_store(app, |s| {
        let on = is_on(s, id)?;
        if !on {
            s.set_meta(&key(id), Some("{}"))?;
        }
        Ok(on)
    })?;
    read_soon();
    if let Err(e) = sync(app, &account).await {
        // Once read, it stays on: what could not be sent goes with the next sync.
        let read = with_store(app, |s| s.meta(&key(id)))?.is_some_and(|v| v != "{}");
        if was_on || !read {
            if !was_on {
                with_store(app, |s| forget(s, id))?;
            }
            return Err(e);
        }
        tracing::warn!("contacts not all sent: {e}");
    }
    with_store(app, |s| Ok(s.people()?.iter().filter(|p| linked(p, id).is_some()).count()))
}

/// Stops syncing an account's contacts: everyone stays here and there.
///
/// # Errors
/// When the database cannot be written.
pub async fn stop(app: &AppHandle, id: &Id) -> Result<(), String> {
    let _one = ONE.lock().await;
    with_store(app, |s| forget(s, id))
}

#[cfg(test)]
mod tests;
