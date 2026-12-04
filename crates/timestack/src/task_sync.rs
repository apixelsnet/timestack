//! Tasks kept in step with Google Tasks and Microsoft To Do: once an account's
//! tasks are imported, a change here (title, notes, day, done, deleted) goes
//! there, and each sync of the account brings in theirs: new tasks, changes,
//! and tasks completed or deleted there.
//!
//! Feature doc: docs/features/21-tasks.md

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};
use timestack_calendar::tasks::{self, Change, Imported, Source};
use timestack_core::{Account, AccountKind, CalendarId, Icon, Id, Item, ItemKind, SpaceId, TaskLink};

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
        for mut it in s.open_tasks()? {
            if it.task_link.as_ref().is_some_and(|l| &l.account == account) {
                it.task_link = None;
                s.put_item(&it)?;
            }
        }
        Ok(())
    })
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
    let token = crate::providers::access_token(app, &account).await?;
    let change = Change { title: &item.title, notes: &item.notes, due: Some(item.date), done: item.done };
    let base = crate::providers::tasks_base(src);
    tasks::update(crate::net::api(app), src, &token, &base, &link.list, &link.id, &change).await.map_err(refused)?;
    let value = seen_of(item);
    with_store(app, |s| s.set_meta(&seen_key(&item.id), Some(&value)))
}

/// Deletes a linked task at its provider.
///
/// # Errors
/// When the provider refuses it or cannot be reached.
pub async fn push_delete(app: &AppHandle, item: &Item) -> Result<(), String> {
    let Some(link) = &item.task_link else { return Ok(()) };
    let Some((account, src)) = linked(app, link)? else { return Ok(()) };
    let token = crate::providers::access_token(app, &account).await?;
    let base = crate::providers::tasks_base(src);
    tasks::delete(crate::net::api(app), src, &token, &base, &link.list, &link.id).await.map_err(refused)?;
    with_store(app, |s| s.set_meta(&seen_key(&item.id), None))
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
    let open = tasks::fetch_with(crate::net::api(app), src, &token, &crate::providers::tasks_base(src)).await.map_err(refused)?;
    let today = jiff::ZonedDateTime::now().date();
    let changed = with_store(app, |s| {
        let mut changed = false;
        let ids: std::collections::HashSet<Id> = open.iter().map(item_id).collect();
        for mut it in s.open_tasks()? {
            if it.task_link.as_ref().is_some_and(|l| l.account == account.id) && !ids.contains(&it.id) {
                it.done = true;
                s.put_item(&it)?;
                s.set_meta(&seen_key(&it.id), None)?;
                changed = true;
            }
        }
        for t in &open {
            let id = item_id(t);
            let now = seen(t);
            if s.meta(&seen_key(&id))?.as_deref() == Some(now.as_str()) {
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
