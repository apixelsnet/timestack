//! Tasks kept in step with Google Tasks and Microsoft To Do: once an account's
//! tasks are imported, a change here (title, notes, day, done, deleted) goes
//! there, and each sync of the account brings in theirs: new tasks, changes,
//! and tasks completed or deleted there.
//!
//! An account added before 1.2 was granted only reading tasks. Its tasks
//! still come in, but a change made here waits in `task-pending:<item>` and
//! the account asks to be signed in again (Settings › Accounts, Today);
//! once it is, the next sync sends what waited. A change that could not be
//! sent for another reason (no connection) waits the same way.
//!
//! Feature doc: docs/features/21-tasks.md

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};
use timestack_calendar::tasks::{self, Change, Imported, Source};
use timestack_core::{Account, AccountKind, CalendarId, Icon, Id, Item, ItemKind, SpaceId, TaskLink};
use timestack_store::Store;

use crate::sync::with_store;

/// What an account's tasks sync into, kept in `tasks:<account>`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Synced {
    /// The space new tasks go to.
    #[serde(default)]
    pub space: Option<SpaceId>,
}

fn key(account: &Id) -> String {
    format!("tasks:{account}")
}

/// What a task was at the provider when last seen, kept in `task-seen:<item>`,
/// so a change there is told from one made here.
fn seen_key(item: &Id) -> String {
    format!("task-seen:{item}")
}

/// What the account was granted for tasks, from its last token: `write` or
/// `read`. Missing until the first token of this version.
fn grant_key(account: &Id) -> String {
    format!("task-grant:{account}")
}

/// Set when the provider refused a task change as not allowed.
fn refused_key(account: &Id) -> String {
    format!("task-refused:{account}")
}

const PENDING: &str = "task-pending:";

/// A change made here that its provider has not taken yet.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Pending {
    #[serde(flatten)]
    link: TaskLink,
    /// The task was deleted here.
    #[serde(default)]
    delete: bool,
}

fn seen(t: &Imported) -> String {
    serde_json::json!([t.title, t.notes, t.due.map(|d| d.to_string())]).to_string()
}

fn seen_of(item: &Item) -> String {
    serde_json::json!([item.title, item.notes, Some(item.date.to_string())]).to_string()
}

/// The source of an account's tasks.
fn source(account: &Account) -> Option<Source> {
    match account.kind {
        AccountKind::Google => Some(Source::Google),
        AccountKind::Microsoft => Some(Source::Microsoft),
        _ => None,
    }
}

/// The item ID a task from a provider has here.
pub fn item_id(t: &Imported) -> Id {
    Id::from_string(timestack_calendar::map::item_id(&CalendarId::local(), &t.uid))
}

/// A new task here for a task from a provider.
pub fn new_item(t: &Imported, space: Option<SpaceId>, account: Option<&Id>, today: jiff::civil::Date) -> Item {
    let mut it = Item::new(item_id(t), t.title.clone(), CalendarId::local(), t.due.unwrap_or(today));
    it.kind = ItemKind::Task;
    it.icon = Icon::Task;
    it.space = space;
    it.notes.clone_from(&t.notes);
    it.estimate = t.estimate;
    it.task_link = account.map(|a| TaskLink { account: a.clone(), list: t.list_id.clone(), id: t.id.clone() });
    it
}

/// Accounts whose tasks are kept in step.
///
/// # Errors
/// When the database cannot be read.
pub fn accounts(app: &AppHandle) -> Result<Vec<Id>, String> {
    let all = with_store(app, |s| s.accounts())?;
    with_store(app, |s| {
        let mut out = Vec::new();
        for a in all {
            if s.meta(&key(&a.id))?.is_some() {
                out.push(a.id);
            }
        }
        Ok(out)
    })
}

/// Keeps an account's tasks in step from now on, new ones going to `space`;
/// the tasks imported from it before are linked to theirs.
///
/// # Errors
/// When the database cannot be written.
pub fn start(app: &AppHandle, account: &Id, space: Option<SpaceId>, found: &[Imported]) -> Result<(), String> {
    let value = serde_json::to_string(&Synced { space }).map_err(|e| e.to_string())?;
    with_store(app, |s| {
        s.set_meta(&key(account), Some(&value))?;
        for t in found {
            s.set_meta(&seen_key(&item_id(t)), Some(&seen(t)))?;
            if let Some(mut it) = s.item(&item_id(t))?
                && it.task_link.is_none()
            {
                it.task_link = Some(TaskLink { account: account.clone(), list: t.list_id.clone(), id: t.id.clone() });
                s.put_item(&it)?;
            }
        }
        Ok(())
    })
}

/// Stops keeping an account's tasks in step: they stay here as they are.
///
/// # Errors
/// When the database cannot be written.
pub fn stop(app: &AppHandle, account: &Id) -> Result<(), String> {
    with_store(app, |s| {
        s.set_meta(&key(account), None)?;
        s.set_meta(&refused_key(account), None)?;
        for (k, v) in s.meta_prefixed(PENDING)? {
            if serde_json::from_str::<Pending>(&v).is_ok_and(|p| &p.link.account == account) {
                s.set_meta(&k, None)?;
            }
        }
        for mut it in s.open_tasks()? {
            if it.task_link.as_ref().is_some_and(|l| &l.account == account) {
                it.task_link = None;
                s.put_item(&it)?;
            }
        }
        Ok(())
    })
}

/// Whether an account must be signed in again before changes to its tasks
/// reach its provider: its tasks are kept in step, and its sign-in allows only
/// reading them, or the provider refused a change.
///
/// # Errors
/// When the database cannot be read.
pub fn needs_sign_in(s: &Store, account: &Account) -> timestack_store::Result<bool> {
    if source(account).is_none() || s.meta(&key(&account.id))?.is_none() {
        return Ok(false);
    }
    Ok(s.meta(&grant_key(&account.id))?.as_deref() == Some("read") || s.meta(&refused_key(&account.id))?.is_some())
}

/// Records what an account's newest sign-in allows for tasks. Allowed to
/// change them, a refusal noted before is forgotten.
///
/// # Errors
/// When the database cannot be written.
pub fn granted(app: &AppHandle, account: &Id, write: bool) -> Result<(), String> {
    with_store(app, |s| {
        s.set_meta(&grant_key(account), Some(if write { "write" } else { "read" }))?;
        if write {
            s.set_meta(&refused_key(account), None)?;
        }
        Ok(())
    })
}

/// Keeps a change for the next sync. When the provider refused it as not
/// allowed, the account is marked to be signed in again, and the change only
/// waits: that is no error for the person who made it.
fn wait(app: &AppHandle, item: &Id, pending: &Pending, e: Option<timestack_calendar::CalendarError>) -> Result<(), String> {
    let value = serde_json::to_string(pending).map_err(|e| e.to_string())?;
    let refused = matches!(e, Some(timestack_calendar::CalendarError::Auth));
    with_store(app, |s| {
        s.set_meta(&format!("{PENDING}{item}"), Some(&value))?;
        if refused {
            s.set_meta(&refused_key(&pending.link.account), Some("1"))?;
        }
        Ok(())
    })?;
    if refused {
        let _ = app.emit("data-changed", ());
    }
    match e {
        Some(e) if !refused => Err(format!("{e} TimeStack tries again at the next sync.")),
        _ => Ok(()),
    }
}

fn refused(e: timestack_calendar::CalendarError) -> String {
    match e {
        timestack_calendar::CalendarError::Auth => "The account needs to be signed in again to change its tasks.".to_owned(),
        e => e.to_string(),
    }
}

/// The account and its source for a linked task, while its tasks are kept in step.
fn linked(app: &AppHandle, link: &TaskLink) -> Result<Option<(Account, Source)>, String> {
    let Some(account) = with_store(app, |s| s.accounts())?.into_iter().find(|a| a.id == link.account) else { return Ok(None) };
    let on = with_store(app, |s| s.meta(&key(&account.id)))?.is_some();
    Ok(source(&account).filter(|_| on).map(|s| (account, s)))
}

/// Sends a change to a linked task to its provider.
///
/// # Errors
/// When the provider refuses it or cannot be reached.
pub async fn push(app: &AppHandle, item: &Item) -> Result<(), String> {
    let Some(link) = &item.task_link else { return Ok(()) };
    let Some((account, src)) = linked(app, link)? else { return Ok(()) };
    let pending = Pending { link: link.clone(), delete: false };
    if with_store(app, |s| needs_sign_in(s, &account))? {
        return wait(app, &item.id, &pending, None);
    }
    let token = crate::providers::access_token(app, &account).await?;
    if let Err(e) = send(app, src, &token, item).await {
        return wait(app, &item.id, &pending, Some(e));
    }
    sent(app, item)
}

/// Sends a task as it is here.
async fn send(app: &AppHandle, src: Source, token: &str, item: &Item) -> Result<(), timestack_calendar::CalendarError> {
    let Some(link) = &item.task_link else { return Ok(()) };
    let change = Change { title: &item.title, notes: &item.notes, due: Some(item.date), done: item.done };
    let base = crate::providers::tasks_base(src);
    tasks::update(crate::net::api(app), src, token, &base, &link.list, &link.id, &change).await
}

/// Notes a task as seen there as it is here, with nothing waiting.
fn sent(app: &AppHandle, item: &Item) -> Result<(), String> {
    let value = seen_of(item);
    with_store(app, |s| {
        s.set_meta(&format!("{PENDING}{}", item.id), None)?;
        s.set_meta(&seen_key(&item.id), Some(&value))
    })
}

/// Deletes a linked task at its provider.
///
/// # Errors
/// When the provider refuses it or cannot be reached.
pub async fn push_delete(app: &AppHandle, item: &Item) -> Result<(), String> {
    let Some(link) = &item.task_link else { return Ok(()) };
    let Some((account, src)) = linked(app, link)? else { return Ok(()) };
    let pending = Pending { link: link.clone(), delete: true };
    if with_store(app, |s| needs_sign_in(s, &account))? {
        return wait(app, &item.id, &pending, None);
    }
    let token = crate::providers::access_token(app, &account).await?;
    let base = crate::providers::tasks_base(src);
    if let Err(e) = tasks::delete(crate::net::api(app), src, &token, &base, &link.list, &link.id).await {
        return wait(app, &item.id, &pending, Some(e));
    }
    with_store(app, |s| {
        s.set_meta(&format!("{PENDING}{}", item.id), None)?;
        s.set_meta(&seen_key(&item.id), None)
    })
}

/// Sends the changes of an account that waited, one by one. Stops
/// at a refusal (the account is then marked to be signed in again); a change
/// that still cannot be sent waits for the next sync.
async fn flush(app: &AppHandle, account: &Account, src: Source, token: &str) -> Result<(), String> {
    let waiting: Vec<(String, Pending)> = with_store(app, |s| s.meta_prefixed(PENDING))?
        .into_iter()
        .filter_map(|(k, v)| serde_json::from_str::<Pending>(&v).ok().map(|p| (k, p)))
        .filter(|(_, p)| p.link.account == account.id)
        .collect();
    let base = crate::providers::tasks_base(src);
    for (k, p) in waiting {
        let id = Id::from_string(k.trim_start_matches(PENDING).to_owned());
        let item = if p.delete { None } else { with_store(app, |s| s.item(&id))? };
        let result = match &item {
            Some(it) => send(app, src, token, it).await,
            None => tasks::delete(crate::net::api(app), src, token, &base, &p.link.list, &p.link.id).await,
        };
        match result {
            Ok(()) => match &item {
                Some(it) => sent(app, it)?,
                None => with_store(app, |s| {
                    s.set_meta(&k, None)?;
                    s.set_meta(&seen_key(&id), None)
                })?,
            },
            Err(timestack_calendar::CalendarError::Auth) => {
                with_store(app, |s| s.set_meta(&refused_key(&account.id), Some("1")))?;
                return Ok(());
            }
            Err(e) => return Err(e.to_string()),
        }
    }
    Ok(())
}

/// Brings in an account's task changes, when its tasks are kept in step:
/// new open tasks, changes made there since last seen, and tasks completed or
/// deleted there (done here). Returns whether anything changed.
///
/// # Errors
/// When the provider refuses or cannot be reached.
pub async fn pull(app: &AppHandle, account: &Account) -> Result<bool, String> {
    let Some(src) = source(account) else { return Ok(false) };
    let Some(synced) = with_store(app, |s| s.meta(&key(&account.id)))? else { return Ok(false) };
    let synced: Synced = serde_json::from_str(&synced).unwrap_or_default();
    let token = crate::providers::access_token(app, account).await?;
    if !with_store(app, |s| needs_sign_in(s, account))? {
        flush(app, account, src, &token).await?;
    }
    let open = match tasks::fetch_with(crate::net::api(app), src, &token, &crate::providers::tasks_base(src)).await {
        Ok(open) => open,
        Err(e) => {
            if matches!(e, timestack_calendar::CalendarError::Auth) {
                with_store(app, |s| s.set_meta(&refused_key(&account.id), Some("1")))?;
            }
            return Err(refused(e));
        }
    };
    let today = jiff::ZonedDateTime::now().date();
    let changed = with_store(app, |s| {
        let mut changed = false;
        let ids: std::collections::HashSet<Id> = open.iter().map(item_id).collect();
        // A change made here that is not sent yet wins over theirs.
        let waiting: std::collections::HashSet<Id> = s
            .meta_prefixed(PENDING)?
            .into_iter()
            .map(|(k, _)| Id::from_string(k.trim_start_matches(PENDING).to_owned()))
            .collect();
        for mut it in s.open_tasks()? {
            if it.task_link.as_ref().is_some_and(|l| l.account == account.id)
                && !ids.contains(&it.id)
                && !waiting.contains(&it.id)
            {
                it.done = true;
                s.put_item(&it)?;
                s.set_meta(&seen_key(&it.id), None)?;
                changed = true;
            }
        }
        for t in &open {
            let id = item_id(t);
            let now = seen(t);
            if waiting.contains(&id) || s.meta(&seen_key(&id))?.as_deref() == Some(now.as_str()) {
                continue;
            }
            match s.item(&id)? {
                Some(mut it) => {
                    it.title.clone_from(&t.title);
                    it.notes.clone_from(&t.notes);
                    if let Some(d) = t.due {
                        it.date = d;
                    }
                    it.task_link = Some(TaskLink { account: account.id.clone(), list: t.list_id.clone(), id: t.id.clone() });
                    s.put_item(&it)?;
                }
                None => {
                    s.put_item(&new_item(t, synced.space.clone(), Some(&account.id), today))?;
                }
            }
            s.set_meta(&seen_key(&id), Some(&now))?;
            changed = true;
        }
        Ok(changed)
    })?;
    if changed {
        let _ = app.emit("data-changed", ());
    }
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(kind: AccountKind) -> Account {
        Account {
            id: Id::from_string("acct1"),
            kind,
            name: "Google".into(),
            url: String::new(),
            user: "ana@example.com".into(),
            space: None,
            synced: 0,
            error: None,
            mail: true,
            smtp: String::new(),
            login: String::new(),
            aliases: Vec::new(),
            manual: false,
        }
    }

    #[test]
    fn an_account_signs_in_again_only_when_its_kept_tasks_cannot_change() {
        let mut s = Store::open_in_memory().unwrap();
        let g = account(AccountKind::Google);
        s.set_meta(&grant_key(&g.id), Some("read")).unwrap();
        assert!(!needs_sign_in(&s, &g).unwrap(), "tasks not kept in step: nothing to renew");
        s.set_meta(&key(&g.id), Some("{}")).unwrap();
        assert!(needs_sign_in(&s, &g).unwrap(), "kept in step, sign-in only reads them");
        s.set_meta(&grant_key(&g.id), Some("write")).unwrap();
        assert!(!needs_sign_in(&s, &g).unwrap(), "renewed");
        s.set_meta(&grant_key(&g.id), None).unwrap();
        assert!(!needs_sign_in(&s, &g).unwrap(), "not known yet (no token of this version): no question");
        s.set_meta(&refused_key(&g.id), Some("1")).unwrap();
        assert!(needs_sign_in(&s, &g).unwrap(), "the provider refused a change");
        let imap = account(AccountKind::Imap);
        s.set_meta(&key(&imap.id), Some("{}")).unwrap();
        assert!(!needs_sign_in(&s, &imap).unwrap(), "only Google and Microsoft");
    }

    #[test]
    fn a_waiting_change_keeps_its_link_and_reads_as_before() {
        let p = Pending { link: TaskLink { account: Id::from_string("a"), list: "L".into(), id: "T".into() }, delete: true };
        let text = serde_json::to_string(&p).unwrap();
        let back: Pending = serde_json::from_str(&text).unwrap();
        assert!(back.delete && back.link.id == "T", "round trip");
        let old: Pending = serde_json::from_str(r#"{"account":"a","list":"L","id":"T"}"#).unwrap();
        assert!(!old.delete, "a change, when not said");
    }
}
