//! Commands for contacts, follow-ups and encrypted email.
//!
//! Feature doc: docs/features/38-contacts.md, 39-follow-ups.md, 43-encrypted-email.md

use super::*;

// ------------------------------------------------------------ contacts (docs/features/38-contacts.md)

/// Everyone in Contacts.
#[tauri::command]
pub async fn people_list(app: tauri::AppHandle) -> Res<Vec<timestack_core::Person>> {
    with_state(app, |state| store(state)?.people().map_err(msg)).await
}

/// Adds or changes a person.
#[tauri::command]
pub async fn person_save(app: tauri::AppHandle, person: timestack_core::Person) -> Res<timestack_core::Person> {
    off_ui(app, move |app| crate::people::save(app, person)).await
}

/// Deletes a person.
#[tauri::command]
pub async fn person_delete(app: tauri::AppHandle, id: Id) -> Res<()> {
    off_ui(app, move |app| crate::people::delete(app, &id)).await
}

/// Syncs an account's contacts from now on, signing it in again first when its
/// sign-in does not allow them; returns how many people are in step.
#[tauri::command]
pub async fn contact_sync_start(app: tauri::AppHandle, id: Id) -> Res<usize> {
    let started = crate::contact_sync::start(&app, &id).await;
    let _ = app.emit("data-changed", ());
    started
}

/// Stops syncing an account's contacts; everyone stays here and there.
#[tauri::command]
pub async fn contact_sync_stop(app: tauri::AppHandle, id: Id) -> Res<()> {
    crate::contact_sync::stop(&app, &id).await?;
    let _ = app.emit("data-changed", ());
    Ok(())
}

/// Reads a vCard file's text; returns how many were added and updated.
#[tauri::command]
pub async fn people_import(app: tauri::AppHandle, text: String) -> Res<(usize, usize)> {
    off_ui(app, move |app| crate::people::import(app, &text)).await
}

/// Writes Contacts to a vCard file in Downloads; returns its path.
#[tauri::command]
pub async fn people_export(app: tauri::AppHandle) -> Res<String> {
    off_ui(app, |app| crate::people::export(app).map(|p| p.display().to_string())).await
}

/// People for an address being typed.
#[tauri::command]
pub async fn people_suggest(app: tauri::AppHandle, query: String) -> Res<Vec<crate::people::Suggestion>> {
    off_ui(app, move |app| crate::people::suggest(app, &query, 8)).await
}

/// Emails waiting for a reply (docs/features/39-follow-ups.md).
#[tauri::command]
pub async fn follow_ups(app: tauri::AppHandle) -> Res<Vec<timestack_core::followup::FollowUp>> {
    off_ui(app, crate::people::list).await
}

/// Puts a follow-up away.
#[tauri::command]
pub async fn follow_up_done(app: tauri::AppHandle, id: String) -> Res<()> {
    off_ui(app, move |app| crate::people::done(app, &id)).await
}

// ------------------------------------------------------------ encryption (docs/features/43-encrypted-email.md)

/// Your OpenPGP keys (never the private part).
#[tauri::command]
pub async fn pgp_keys(app: tauri::AppHandle) -> Res<Vec<crate::secure::KeyView>> {
    off_ui(app, crate::secure::keys).await
}

/// Makes a key for one of your addresses.
#[tauri::command]
pub async fn pgp_create(app: tauri::AppHandle, address: String, name: String) -> Res<crate::secure::KeyView> {
    off_ui(app, move |app| crate::secure::create(app, &address, &name)).await
}

/// Adds a private key made elsewhere.
#[tauri::command]
pub async fn pgp_import(app: tauri::AppHandle, armored: String, passphrase: String) -> Res<crate::secure::KeyView> {
    let armored = zeroize::Zeroizing::new(armored);
    let passphrase = zeroize::Zeroizing::new(passphrase);
    off_ui(app, move |app| crate::secure::import(app, &armored, &passphrase)).await
}

/// Writes your private key, locked with a passphrase, to Downloads; returns its path.
#[tauri::command]
pub async fn pgp_export(app: tauri::AppHandle, id: String, passphrase: String) -> Res<String> {
    let passphrase = zeroize::Zeroizing::new(passphrase);
    off_ui(app, move |app| crate::secure::export(app, &id, &passphrase).map(|p| p.display().to_string())).await
}

/// Deletes one of your keys.
#[tauri::command]
pub async fn pgp_delete(app: tauri::AppHandle, id: String) -> Res<()> {
    off_ui(app, move |app| crate::secure::delete(app, &id)).await
}

/// What a public key says about itself.
#[tauri::command]
pub async fn pgp_key_info(app: tauri::AppHandle, armored: String) -> Res<timestack_mail::pgp::KeyInfo> {
    off_ui(app, move |_| crate::secure::key_info(&armored)).await
}

/// Whether each address has a key, and whether the sender has one.
#[tauri::command]
pub async fn pgp_recipients(
    app: tauri::AppHandle,
    sender: String,
    addresses: Vec<String>,
) -> Res<(bool, Vec<(String, crate::secure::KeySource)>)> {
    off_ui(app, move |app| Ok((crate::secure::has_own_key(app, &sender), crate::secure::recipients(app, &addresses)))).await
}

/// The key an address sent along in its email (Autocrypt), armored.
#[tauri::command]
pub async fn pgp_autocrypt_key(app: tauri::AppHandle, address: String) -> Res<Option<String>> {
    off_ui(app, move |app| Ok(crate::secure::autocrypt_key(app, &address))).await
}
