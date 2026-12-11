//! Commands for calendar copies, task imports, storage, backups, updates and the settings file.
//!
//! Feature doc: docs/features/24-live-sync.md, 25-busy-holds-and-export.md, 21-tasks.md, 29-storage-backup-and-import.md, 30-packaging-and-updates.md

use super::*;

// ------------------------------------------------------------ live sync, holds, export (24, 25)

/// Makes the "TimeStack · Space" calendar at a Google or Microsoft account; returns its ID.
#[tauri::command]
pub async fn mirror_calendar(app: tauri::AppHandle, account: Id, name: String) -> Res<String> {
    let a = sync::with_store(&app, |s| s.accounts())?
        .into_iter()
        .find(|a| a.id == account)
        .ok_or_else(|| "No such account.".to_owned())?;
    crate::mirror::create_calendar(&app, &a, &name).await
}

/// Brings live sync and busy holds up to date now; returns the problems.
#[tauri::command]
pub async fn mirror_now(app: tauri::AppHandle) -> Res<Vec<String>> {
    Ok(crate::mirror::run(&app).await)
}

/// Saves a space's events (or all) as an .ics file in Downloads and shows it.
#[tauri::command]
pub async fn export_ics(app: tauri::AppHandle, space: Option<String>) -> Res<String> {
    let path = off_ui(app.clone(), move |app| crate::mirror::export(app, space.as_deref())).await?;
    let shown = path.clone();
    let _ = on_ui(&app, move || tauri_plugin_opener::reveal_item_in_dir(&shown)).await;
    Ok(path.display().to_string())
}

// ------------------------------------------------------------ task imports (21)

/// How many tasks an import added, and how many were there already.
#[derive(serde::Serialize)]
pub struct Imported {
    added: usize,
    skipped: usize,
}

/// Imports open tasks from Google Tasks or Microsoft To Do (with an
/// account) or Todoist (with an API token, not kept) into a space.
#[tauri::command]
pub async fn import_tasks(
    app: tauri::AppHandle,
    account: Option<Id>,
    token: Option<String>,
    space: Option<SpaceId>,
) -> Res<Imported> {
    use timestack_calendar::tasks::{self, Source};
    let (source, token) = match (&account, token) {
        (Some(id), _) => {
            let a = sync::with_store(&app, |s| s.accounts())?
                .into_iter()
                .find(|a| &a.id == id)
                .ok_or_else(|| "No such account.".to_owned())?;
            let source = match a.kind {
                AccountKind::Google => Source::Google,
                AccountKind::Microsoft => Source::Microsoft,
                _ => return Err("Tasks come from Google, Microsoft or Todoist.".to_owned()),
            };
            (source, crate::providers::access_token(&app, &a).await?)
        }
        (None, Some(t)) if !t.trim().is_empty() => (Source::Todoist, t.trim().to_owned()),
        _ => return Err("Paste your Todoist API token.".to_owned()),
    };
    let found = tasks::fetch_with(crate::net::api(&app), source, &token, &crate::providers::tasks_base(source)).await.map_err(
        |e| match e {
            timestack_calendar::CalendarError::Auth if source == Source::Todoist => {
                "Todoist did not accept that token.".to_owned()
            }
            timestack_calendar::CalendarError::Auth => "The account needs to be signed in again to read its tasks.".to_owned(),
            e => e.to_string(),
        },
    )?;
    let today = jiff::ZonedDateTime::now().date();
    let (mut added, mut skipped) = (0, 0);
    let linked = account.as_ref().filter(|_| source != Source::Todoist);
    for t in &found {
        if sync::with_store(&app, |s| s.item(&crate::task_sync::item_id(t)))?.is_some() {
            skipped += 1;
            continue;
        }
        let it = crate::task_sync::new_item(t, space.clone(), linked, today);
        sync::with_store(&app, |s| s.put_item(&it))?;
        added += 1;
    }
    // Google and Microsoft tasks stay in step from now on.
    if let Some(id) = linked {
        crate::task_sync::start(&app, id, space, &found)?;
    }
    Ok(Imported { added, skipped })
}

/// Accounts whose tasks are kept in step with Google Tasks or Microsoft To Do.
#[tauri::command]
pub async fn task_sync_accounts(app: tauri::AppHandle) -> Res<Vec<Id>> {
    off_ui(app, crate::task_sync::accounts).await
}

/// Stops keeping an account's tasks in step; they stay here as they are.
#[tauri::command]
pub async fn stop_task_sync(app: tauri::AppHandle, id: Id) -> Res<()> {
    off_ui(app.clone(), move |app| crate::task_sync::stop(app, &id)).await?;
    let _ = app.emit("data-changed", ());
    Ok(())
}

// ------------------------------------------------------------ storage and backup (29)

/// The Backup page: folder, password set, last backup, files.
#[tauri::command]
pub async fn backup_status(app: tauri::AppHandle) -> Res<crate::backup::Status> {
    off_ui(app, |app| Ok(crate::backup::status(app))).await
}

/// Makes a backup now; returns its path.
#[tauri::command]
pub async fn backup_now(app: tauri::AppHandle) -> Res<String> {
    off_ui(app, |app| crate::backup::run(app).map(|p| p.display().to_string())).await
}

/// Sets (or, when empty, clears) the backup password.
#[tauri::command]
pub async fn backup_password(app: tauri::AppHandle, password: String) -> Res<()> {
    let password = zeroize::Zeroizing::new(password);
    off_ui(app, move |app| crate::backup::set_password(app, &password)).await
}

/// Restores a backup file.
#[tauri::command]
pub async fn backup_restore(app: tauri::AppHandle, path: String, password: String) -> Res<timestack_store::backup::Restored> {
    let password = zeroize::Zeroizing::new(password);
    off_ui(app, move |app| crate::backup::restore(app, std::path::Path::new(&path), &password)).await
}

/// Emails kept on this PC, and the bytes of their bodies.
#[tauri::command]
pub async fn mail_storage(app: tauri::AppHandle) -> Res<(u64, u64)> {
    with_state(app, |state| store(state)?.mail_size().map_err(msg)).await
}

/// Removes the bodies of mail older than the offline period now.
#[tauri::command]
pub async fn mail_free_space(app: tauri::AppHandle) -> Res<usize> {
    off_ui(app, crate::mail::free_space).await
}

/// What downloading the older email of an offline period would take, for each mailbox.
#[tauri::command]
pub async fn mail_older_count(app: tauri::AppHandle, period: String) -> Res<Vec<crate::older::Cost>> {
    crate::older::costs(&app, &period).await
}

/// Starts downloading the older email of these mailboxes, for the offline period saved now.
#[tauri::command]
pub async fn mail_older_start(app: tauri::AppHandle, accounts: Vec<Id>, period: String) -> Res<()> {
    off_ui(app, move |app| crate::older::start(app, &accounts, &period)).await
}

/// Stops downloading a mailbox's older email; what is here stays.
#[tauri::command]
pub async fn mail_older_stop(app: tauri::AppHandle, account: Id) -> Res<()> {
    off_ui(app, move |app| crate::older::stop(app, &account)).await
}

/// How far the downloads of older email are.
#[tauri::command]
pub async fn mail_older_status(app: tauri::AppHandle) -> Res<Vec<crate::older::Status>> {
    off_ui(app, crate::older::status).await
}

/// Imports .eml and mbox files (name, base64 content) into a mailbox's Archive.
#[tauri::command]
pub async fn import_mail(app: tauri::AppHandle, account: Id, files: Vec<(String, String)>) -> Res<(usize, usize)> {
    off_ui(app, move |app| {
        let mut raws = Vec::new();
        for (name, b64) in files {
            let data = timestack_mail::b64::decode(&b64).ok_or_else(|| format!("{name} could not be read."))?;
            raws.extend(crate::mail::messages_in(&name, data));
        }
        crate::mail::import_raw(app, &account, raws)
    })
    .await
}

/// Imports a Thunderbird Local Folders file into a mailbox's Archive.
#[tauri::command]
pub async fn import_mail_path(app: tauri::AppHandle, account: Id, path: String) -> Res<(usize, usize)> {
    off_ui(app, move |app| {
        let known = crate::mail::thunderbird().into_iter().flat_map(|p| p.folders).any(|(_, p, _)| p == path);
        if !known {
            return Err("That file is not a Thunderbird folder.".to_owned());
        }
        let data = std::fs::read(&path).map_err(|e| e.to_string())?;
        crate::mail::import_raw(app, &account, crate::mail::messages_in(&path, data))
    })
    .await
}

/// Thunderbird profiles on this PC, with their accounts and local folders.
#[tauri::command]
pub async fn thunderbird_scan(app: tauri::AppHandle) -> Res<Vec<crate::mail::TbProfile>> {
    off_ui(app, |_| Ok(crate::mail::thunderbird())).await
}

// ------------------------------------------------------------ updates (30)

/// Whether this build updates, its version, and a release waiting.
#[tauri::command]
pub async fn update_status(app: tauri::AppHandle) -> Res<crate::update::Status> {
    with_state(app, |state| Ok(crate::update::status(&*store(state)?))).await
}

/// Looks for a newer release now.
#[tauri::command]
pub async fn update_check(app: tauri::AppHandle) -> Res<Option<crate::update::Offer>> {
    use tauri::Manager;
    let state = app.state::<AppState>();
    crate::update::check(&state.store, None).await
}

/// Installs the newer release, then starts it and quits this one.
#[tauri::command]
pub async fn update_install(app: tauri::AppHandle) -> Res<String> {
    let v = crate::update::install(None).await?;
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(800)).await;
        crate::update::relaunch(&handle);
    });
    Ok(v.to_string())
}

// ------------------------------------------------------------ settings file (29)

/// Writes the settings file to Downloads, shows it, and returns its path.
#[tauri::command]
pub async fn export_settings(app: tauri::AppHandle) -> Res<String> {
    let path = off_ui(app.clone(), crate::settings_io::export).await?;
    let shown = path.clone();
    let _ = on_ui(&app, move || tauri_plugin_opener::reveal_item_in_dir(&shown)).await;
    Ok(path.display().to_string())
}

/// Puts a settings file's settings and spaces in place; this PC's own stay.
#[tauri::command]
pub async fn import_settings(app: tauri::AppHandle, text: String) -> Res<crate::settings_io::Imported> {
    let (imported, key) = off_ui(app.clone(), move |app| crate::settings_io::import(app, &text)).await?;
    if let Some(key) = key {
        let handle = app.clone();
        on_ui(&app, move || {
            if let Some(problem) = app::register_shortcut(&handle, &key) {
                tracing::warn!("quick add shortcut: {problem}");
            }
            Ok::<(), String>(())
        })
        .await?;
    }
    Ok(imported)
}
