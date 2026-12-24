//! Commands for accounts, sign-in, sync and notification sounds.
//!
//! Feature doc: docs/features/06-caldav-and-ics.md, 04-google.md, 05-microsoft.md, 26-reminders.md

use super::*;

// ------------------------------------------------------------ accounts (docs/features/06-caldav-and-ics.md)

#[tauri::command]
pub async fn accounts(app: tauri::AppHandle) -> Res<Vec<AccountView>> {
    with_state(app, |state| {
        let s = store(state)?;
        Ok(AccountView::all(s.accounts().map_err(msg)?, &s))
    })
    .await
}

/// An account as the window shows it: with whether it is syncing now, so a
/// long first sync reads "Syncing…" rather than "Not synced yet", and what it
/// must be signed in again for. Neither is stored with the account: both are
/// of this PC.
#[derive(Serialize)]
pub struct AccountView {
    #[serde(flatten)]
    account: Account,
    syncing: bool,
    /// Its contacts are synced (docs/features/38-contacts.md).
    contacts: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    renew: Option<Renew>,
}

/// What an account must be signed in again for (docs/features/21-tasks.md,
/// docs/features/38-contacts.md).
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Renew {
    /// Its sign-in allows only reading tasks, which are kept in step.
    Tasks,
    /// Its contacts are synced, and its sign-in does not allow them.
    Contacts,
}

impl Renew {
    /// What `account` must be signed in again for, if anything.
    fn of(s: &Store, account: &Account) -> Option<Self> {
        if crate::task_sync::needs_sign_in(s, account).unwrap_or(false) {
            Some(Self::Tasks)
        } else if crate::contact_sync::needs_sign_in(s, account).unwrap_or(false) {
            Some(Self::Contacts)
        } else {
            None
        }
    }
}

impl AccountView {
    pub(super) fn all(list: Vec<Account>, s: &Store) -> Vec<Self> {
        list.into_iter()
            .map(|account| Self {
                syncing: sync::is_syncing(account.id.as_str()),
                contacts: crate::contact_sync::is_on(s, &account.id).unwrap_or(false),
                renew: Renew::of(s, &account),
                account,
            })
            .collect()
    }
}

pub(super) fn new_account(kind: AccountKind, name: String, url: String, user: String, space: Option<SpaceId>) -> Res<Account> {
    Ok(Account {
        id: Id::generate().map_err(msg)?,
        kind,
        name,
        url,
        user,
        space,
        synced: 0,
        error: None,
        mail: false,
        smtp: String::new(),
        login: String::new(),
        aliases: Vec::new(),
        manual: false,
    })
}

/// Signs in to a CalDAV server, keeps the password in the secret store and
/// syncs its calendars.
#[tauri::command]
pub async fn add_caldav(
    app: tauri::AppHandle,
    url: String,
    user: String,
    password: String,
    space: Option<SpaceId>,
) -> Res<Account> {
    let base = url::Url::parse(url.trim()).map_err(|_| "Type the server address, starting with https://.".to_owned())?;
    let password = zeroize::Zeroizing::new(password);
    let client = caldav::Client::new(&base, user.trim(), &password).map_err(msg)?;
    let found = client.discover(&base).await.map_err(msg)?;
    let host = base.host_str().unwrap_or("CalDAV").trim_start_matches("caldav.").to_owned();
    let name = if host.contains("icloud") {
        "iCloud".to_owned()
    } else if host.contains("fastmail") {
        "Fastmail".to_owned()
    } else {
        host
    };
    let account = new_account(AccountKind::CalDav, name, base.to_string(), user.trim().to_owned(), space)?;
    {
        let state = app.state::<AppState>();
        state.secrets.set(&account.secret_key(), &password).map_err(msg)?;
    }
    sync::with_store(&app, |s| s.put_account(&account))?;
    tracing::info!(calendars = found.len(), "CalDAV account added");
    sync::sync_account(&app, account.clone()).await?;
    Ok(account)
}

/// Subscribes to a calendar link.
#[tauri::command]
pub async fn add_ics(app: tauri::AppHandle, url: String, name: String, space: Option<SpaceId>) -> Res<Account> {
    let link = feed::normalize(&url).map_err(msg)?;
    let name = if name.trim().is_empty() { link.host_str().unwrap_or("Calendar").to_owned() } else { name.trim().to_owned() };
    let account = new_account(AccountKind::Ics, name, link.to_string(), String::new(), space)?;
    sync::with_store(&app, |s| s.put_account(&account))?;
    if let Err(e) = sync::sync_account(&app, account.clone()).await {
        let _ = sync::with_store(&app, |s| s.delete_account(&account.id));
        return Err(e);
    }
    Ok(account)
}

/// Adds the events of a calendar file to the "On this PC" calendar. Returns how many.
#[tauri::command]
pub async fn import_ics(app: tauri::AppHandle, text: String, space: Option<SpaceId>) -> Res<usize> {
    with_state(app, move |state| {
        let events = ics::parse(&text);
        if events.is_empty() {
            return Err("No events found in that file.".to_owned());
        }
        let mut items = map::to_local_items(&events, &CalendarId::local(), &jiff::tz::TimeZone::system());
        let mut s = store(state)?;
        for it in &mut items {
            it.space.clone_from(&space);
            s.put_item(it).map_err(msg)?;
        }
        Ok(items.len())
    })
    .await
}

#[tauri::command]
pub async fn remove_account(app: tauri::AppHandle, id: Id) -> Res<()> {
    with_state(app.clone(), move |state| {
        let mut s = store(state)?;
        if let Some(a) = s.accounts().map_err(msg)?.into_iter().find(|a| a.id == id) {
            state.secrets.delete(&a.secret_key()).map_err(msg)?;
        }
        s.delete_account(&id).map_err(msg)?;
        crate::contact_sync::removed(&mut s, &id).map_err(msg)
    })
    .await?;
    // Its email goes in the background.
    crate::erase::wake(&app);
    Ok(())
}

/// The removed accounts with email on this PC.
#[tauri::command]
pub async fn mail_removed(app: tauri::AppHandle) -> Res<Vec<timestack_store::RemovedMail>> {
    off_ui(app, crate::erase::status).await
}

/// Deletes the email of these removed accounts from this PC, in the background.
#[tauri::command]
pub async fn mail_removed_delete(app: tauri::AppHandle, accounts: Vec<Id>) -> Res<()> {
    off_ui(app, move |app| crate::erase::removed(app, &accounts)).await
}

/// Syncs every account now; returns the problems, if any.
#[tauri::command]
pub async fn sync_now(app: tauri::AppHandle) -> Res<Vec<String>> {
    Ok(sync::sync_all(&app).await)
}

/// Syncs one account now, also one synced only when asked; returns its
/// problem, if any.
#[tauri::command]
pub async fn sync_one(app: tauri::AppHandle, id: Id) -> Res<Option<String>> {
    let account = sync::with_store(&app, |s| s.accounts())?.into_iter().find(|a| a.id == id);
    let Some(account) = account else { return Err("The account is gone.".to_owned()) };
    crate::contact_sync::read_soon();
    let problem = sync::sync_account(&app, account).await.err();
    let _ = crate::mirror::run(&app).await;
    Ok(problem)
}

/// Syncs an account every few minutes (`manual` false) or only when asked.
#[tauri::command]
pub async fn set_manual_sync(app: tauri::AppHandle, id: Id, manual: bool) -> Res<()> {
    off_ui(app, move |app| {
        sync::with_store(app, |s| match s.accounts()?.into_iter().find(|a| a.id == id) {
            Some(now) => s.put_account(&Account { manual, ..now }),
            None => Ok(()),
        })?;
        let _ = app.emit("accounts-changed", ());
        Ok(())
    })
    .await
}

/// Signs in to Google or Microsoft in the browser and adds the account.
/// Returns once the account is saved: the first sync (calendars and up to
/// 2000 recent messages) can take minutes, so it runs on its own and the
/// window hears `data-changed` when it ends; a problem shows under the account.
#[tauri::command]
pub async fn sign_in(app: tauri::AppHandle, provider: String, space: Option<SpaceId>) -> Res<Account> {
    let kind = match provider.as_str() {
        "google" => AccountKind::Google,
        "microsoft" => AccountKind::Microsoft,
        _ => return Err("Unknown provider.".to_owned()),
    };
    let account = crate::providers::sign_in(&app, kind, space).await?;
    let first = account.clone();
    tauri::async_runtime::spawn(async move {
        let _ = sync::sync_account(&app, first).await;
    });
    Ok(account)
}

/// Signs an account in again through the browser, keeping the account and
/// its email, then syncs it, which sends task changes that waited. Returns
/// what is still missing, such as the permission to change tasks when it was
/// left out on the provider's page.
#[tauri::command]
pub async fn sign_in_again(app: tauri::AppHandle, id: Id) -> Res<Option<String>> {
    let account = crate::providers::sign_in_again(&app, &id, false).await?;
    let still = sync::with_store(&app, |s| Ok(Renew::of(s, &account)))?;
    let _ = app.emit("data-changed", ());
    crate::contact_sync::read_soon();
    let again = account.clone();
    tauri::async_runtime::spawn(async move {
        let _ = sync::sync_account(&app, again).await;
        let _ = app.emit("data-changed", ());
    });
    Ok(still.map(|what| {
        let what = match what {
            Renew::Tasks => "change tasks. Sign in again and allow TimeStack to change your tasks.",
            Renew::Contacts => "use your contacts. Sign in again and allow TimeStack to see and change your contacts.",
        };
        format!("{} still does not let TimeStack {what}", account.name)
    }))
}

/// Shows a sample reminder the way Windows will.
#[tauri::command]
pub fn test_reminder(app: tauri::AppHandle) {
    crate::reminders::test(&app);
}

pub(super) fn notice_event(name: &str) -> Res<timestack_core::sounds::Event> {
    timestack_core::sounds::Event::named(name).ok_or_else(|| "Unknown notification.".to_owned())
}

/// Which notifications have a sound file, and whether one can be chosen.
#[tauri::command]
pub async fn own_sounds(app: tauri::AppHandle) -> Res<crate::notices::OwnSounds> {
    off_ui(app, |app| Ok(crate::notices::own_sounds(app))).await
}

/// Keeps a copy of a sound file (base64) for a kind of notification, or
/// removes it.
#[tauri::command]
pub async fn keep_own_sound(app: tauri::AppHandle, event: String, data: Option<String>) -> Res<()> {
    use timestack_core::sounds::{MAX_BYTES, WavError};
    off_ui(app, move |app| {
        let event = notice_event(&event)?;
        let Some(data) = data else { return crate::notices::keep_own(app, event, None) };
        // Checked before it is decoded: base64 takes 4 characters for 3 bytes.
        if data.len() > MAX_BYTES / 3 * 4 + 8 {
            return Err(WavError::Large.to_string());
        }
        let bytes = timestack_mail::b64::decode(&data).ok_or_else(|| WavError::Format.to_string())?;
        crate::notices::keep_own(app, event, Some(&bytes))
    })
    .await
}

/// Shows a notification of a kind, to hear its sound.
#[tauri::command]
pub async fn test_sound(app: tauri::AppHandle, event: String) -> Res<()> {
    off_ui(app, move |app| {
        crate::notices::test(app, notice_event(&event)?);
        Ok(())
    })
    .await
}
