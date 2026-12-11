//! Commands for mail: lists, folders, reading, actions, sending, drafts and attachments.
//!
//! Feature doc: docs/features/14-mail-accounts-and-reading.md to 19-attachments.md

use super::*;

// ------------------------------------------------------------ mail (docs/features/14-19)

/// Sets the other addresses a mailbox sends from, from a typed or pasted
/// list (one per line, or separated by commas).
#[tauri::command]
pub async fn set_aliases(app: tauri::AppHandle, id: Id, text: String) -> Res<Account> {
    off_ui(app, move |app| crate::mail::set_aliases(app, &id, &text)).await
}

/// Adds an IMAP mailbox once it signs in. Returns then: the first sync (up
/// to 2000 recent messages) runs on its own, as for Google and Microsoft.
#[tauri::command]
pub async fn add_imap(app: tauri::AppHandle, mailbox: crate::mail::NewMailbox) -> Res<Account> {
    let account = crate::mail::add_imap(&app, mailbox).await?;
    let first = account.clone();
    tauri::async_runtime::spawn(async move {
        let _ = sync::sync_account(&app, first).await;
    });
    Ok(account)
}

/// The most emails one page of a list holds; the window asks for the next page as
/// the list is scrolled to its end.
pub(super) const PAGE_MAX: u32 = 200;

/// A page of a mail list: `limit` emails (at most [`PAGE_MAX`]) from `offset`.
#[tauri::command]
#[allow(clippy::too_many_arguments, reason = "each argument is one filter of the list the window asks for")]
pub async fn mail_list(
    app: tauri::AppHandle,
    folder: String,
    accounts: Vec<String>,
    unread: bool,
    starred: bool,
    files: bool,
    plan: Option<bool>,
    query: String,
    offset: u32,
    limit: Option<u32>,
    space_accounts: Option<Vec<String>>,
) -> Res<Vec<timestack_core::mail::Message>> {
    let limit = limit.unwrap_or(PAGE_MAX).clamp(1, PAGE_MAX);
    let plan = plan.unwrap_or(false);
    let q = timestack_store::MailQuery {
        folder,
        accounts,
        unread,
        starred,
        files,
        plan,
        query,
        limit,
        offset,
        space_accounts,
        ..Default::default()
    };
    off_ui(app, move |app| {
        let q = scoped(app, q);
        sync::with_store(app, |s| s.messages(&q))
    })
    .await
}

/// Unread emails a saved search finds, up to 1,000, for the folder pane
/// (docs/features/10-filters-and-lenses.md).
#[tauri::command]
pub async fn mail_unread_count(
    app: tauri::AppHandle,
    accounts: Vec<String>,
    query: String,
    space_accounts: Option<Vec<String>>,
) -> Res<u32> {
    let q = timestack_store::MailQuery {
        folder: "all".into(),
        accounts,
        query,
        space_accounts,
        unread: true,
        limit: 1000,
        ..Default::default()
    };
    off_ui(app, move |app| {
        let q = scoped(app, q);
        sync::with_store(app, |s| s.message_ids(&q)).map(|ids| u32::try_from(ids.len()).unwrap_or(u32::MAX))
    })
    .await
}

/// A list's query with the folders of your own its `in:` words name, found
/// by name and by path in the accounts it lists
/// (docs/features/10-filters-and-lenses.md).
pub(super) fn scoped(app: &tauri::AppHandle, mut q: timestack_store::MailQuery) -> timestack_store::MailQuery {
    use timestack_core::mailsearch::{self, Word};
    let own = |w: &Word| matches!(w, Word::In(name) if mailsearch::standard_folder(name).is_none());
    if mailsearch::parse(&q.query).iter().any(own) {
        let accounts: Vec<Id> = if q.accounts.is_empty() {
            sync::with_store(app, |s| s.accounts()).unwrap_or_default().into_iter().map(|a| a.id).collect()
        } else {
            q.accounts.iter().map(Id::from_string).collect()
        };
        q.named = crate::folders::named(app, &accounts);
    }
    q
}

/// The emails of Today's **Email that needs you**.
#[tauri::command]
pub async fn mail_needs(app: tauri::AppHandle, accounts: Vec<String>) -> Res<Vec<timestack_core::mail::Message>> {
    with_state(app, move |state| {
        let now = jiff::ZonedDateTime::now();
        let minute = u16::try_from(i32::from(now.hour()) * 60 + i32::from(now.minute())).unwrap_or(0);
        let s = store(state)?;
        crate::needs::list(&s, accounts, now.date(), minute).map_err(msg)
    })
    .await
}

/// Unread and total emails by account and list, for the folder pane.
#[tauri::command]
pub async fn mail_folder_counts(app: tauri::AppHandle, accounts: Vec<String>) -> Res<Vec<timestack_store::FolderCount>> {
    with_state(app, move |state| store(state)?.folder_counts(&accounts).map_err(msg)).await
}

/// The folders of your own of these accounts.
#[tauri::command]
pub async fn mail_own_folders(app: tauri::AppHandle, accounts: Vec<Id>) -> Res<Vec<crate::folders::OwnFolder>> {
    off_ui(app, move |app| Ok(crate::folders::listed(app, &accounts))).await
}

pub(super) fn mail_account(app: &tauri::AppHandle, id: &Id) -> Res<timestack_core::Account> {
    sync::with_store(app, |s| s.accounts())?
        .into_iter()
        .find(|a| a.id == *id && a.mail)
        .ok_or_else(|| "That mailbox is no longer here.".to_owned())
}

/// Makes a folder of your own, at the top or in `parent`.
#[tauri::command]
pub async fn mail_folder_new(app: tauri::AppHandle, account: Id, name: String, parent: Option<String>) -> Res<()> {
    let account = mail_account(&app, &account)?;
    crate::folders::create(&app, &account, &name, parent.as_deref()).await
}

/// Renames a folder of your own.
#[tauri::command]
pub async fn mail_folder_rename(app: tauri::AppHandle, account: Id, folder: String, name: String) -> Res<()> {
    let account = mail_account(&app, &account)?;
    crate::folders::rename(&app, &account, &folder, &name).await
}

/// Deletes a folder of your own, with the folders in it.
#[tauri::command]
pub async fn mail_folder_delete(app: tauri::AppHandle, account: Id, folder: String) -> Res<()> {
    let account = mail_account(&app, &account)?;
    crate::folders::delete(&app, &account, &folder).await
}

/// A message's cleaned HTML and text, and its conversation.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MailBody {
    html: String,
    text: String,
    thread: Vec<timestack_core::mail::Message>,
    /// For an encrypted or signed email: what opening it found (docs/features/43-encrypted-email.md).
    secure: Option<crate::secure::Opened>,
}

#[tauri::command]
pub async fn mail_body(app: tauri::AppHandle, id: Id) -> Res<MailBody> {
    off_ui(app, move |app| mail_body_now(app, &id)).await
}

pub(super) fn mail_body_now(app: &tauri::AppHandle, id: &Id) -> Res<MailBody> {
    let (mut html, mut text, m, thread, raw) = sync::with_store(app, |s| {
        let (html, text) = s.message_body(id)?.unwrap_or_default();
        let m = s.message(id)?;
        let thread = match &m {
            Some(m) => s.thread(&m.thread)?.into_iter().filter(|x| x.id != m.id).collect(),
            None => Vec::new(),
        };
        let raw = match &m {
            Some(m) if m.protection != timestack_core::mail::Protection::Plain => s.message_raw(&m.id)?,
            _ => None,
        };
        Ok((html, text, m, thread, raw))
    })?;
    let mut secure = None;
    if let Some(m) = m.filter(|m| m.protection != timestack_core::mail::Protection::Plain) {
        // The store is not held while decrypting.
        let (h, t, opened) = crate::secure::open(app, &m, raw.as_deref());
        if m.protection == timestack_core::mail::Protection::Encrypted {
            html = h;
            text = t;
        }
        secure = Some(opened);
    }
    Ok(MailBody { html, text, thread, secure })
}

/// Marks every unread email of a list read (Mark all as read), in the background: the
/// same list and every filter of `mail_list`, also beyond the pages shown.
#[tauri::command]
#[allow(clippy::too_many_arguments, reason = "each argument is one filter of the list the window asks for")]
pub async fn mail_read_all(
    app: tauri::AppHandle,
    folder: String,
    accounts: Vec<String>,
    starred: bool,
    files: bool,
    plan: bool,
    query: String,
    space_accounts: Option<Vec<String>>,
) -> Res<crate::mark::Marked> {
    let q = timestack_store::MailQuery { folder, accounts, starred, files, plan, query, space_accounts, ..Default::default() };
    let q = off_ui(app.clone(), move |app| Ok(scoped(app, q))).await?;
    crate::mark::read_all(&app, q).await
}

/// Marks these emails read or unread and says what changed. `copies`: also the other
/// copies of an email delivered more than once; not for Undo, which puts back only
/// what was changed.
#[tauri::command]
pub async fn mail_mark(app: tauri::AppHandle, ids: Vec<Id>, read: bool, copies: bool) -> Res<crate::mark::Marked> {
    use crate::mark::{Copies, Mark};
    let mark = if read { Mark::Read } else { Mark::Unread };
    let copies = if copies { Copies::Along } else { Copies::Left };
    // A task of its own: it goes on when the window is closed or reloaded.
    tauri::async_runtime::spawn(async move { crate::mark::mark(&app, &ids, mark, copies).await }).await.map_err(msg)?
}

#[tauri::command]
pub async fn mail_action(app: tauri::AppHandle, ids: Vec<Id>, action: String) -> Res<Vec<crate::mail::Moved>> {
    crate::mail::action(&app, &ids, &action).await
}

/// Moves emails back to the folders they were in (Undo of a move).
#[tauri::command]
pub async fn mail_move_back(app: tauri::AppHandle, moved: Vec<crate::mail::Moved>) -> Res<()> {
    crate::mail::move_back(&app, &moved).await
}

#[tauri::command]
pub async fn mail_send(app: tauri::AppHandle, draft: crate::mail::DraftIn) -> Res<String> {
    off_ui(app, move |app| crate::mail::queue(app, &draft)).await
}

/// Keeps an email being written in Drafts (a new draft without `id`); returns its ID.
#[tauri::command]
pub async fn mail_draft_save(app: tauri::AppHandle, id: Option<Id>, draft: crate::mail::DraftIn) -> Res<Id> {
    off_ui(app, move |app| crate::mail::save_draft(app, id.as_ref(), &draft)).await
}

/// The composer's copy of a draft kept on this PC; none for any other email.
#[tauri::command]
pub async fn mail_draft_open(app: tauri::AppHandle, id: Id) -> Res<Option<String>> {
    off_ui(app, move |app| crate::mail::open_draft(app, &id)).await
}

/// Removes a draft kept on this PC.
#[tauri::command]
pub async fn mail_draft_delete(app: tauri::AppHandle, id: Id) -> Res<()> {
    off_ui(app, move |app| crate::mail::delete_draft(app, &id)).await
}

/// Takes a message out of the outbox; returns its draft for the composer.
#[tauri::command]
pub async fn mail_unsend(app: tauri::AppHandle, id: String) -> Res<Option<String>> {
    off_ui(app, move |app| {
        crate::mail::forget_send_error(&id);
        let draft = sync::with_store(app, |s| s.unqueue_mail(&id))?.map(|o| o.draft);
        if draft.is_some() {
            // Not sent: nothing to wait for.
            crate::people::done(app, &id)?;
        }
        Ok(draft)
    })
    .await
}

/// A message waiting in the outbox, with why its last try failed.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OutboxItem {
    #[serde(flatten)]
    outgoing: timestack_store::Outgoing,
    /// Why the last try failed; none before a try or after one that worked.
    error: Option<String>,
}

/// Everything waiting to be sent, soonest first.
#[tauri::command]
pub async fn mail_outbox(app: tauri::AppHandle) -> Res<Vec<OutboxItem>> {
    with_state(app, |state| {
        let list = store(state)?.outbox().map_err(msg)?;
        Ok(list.into_iter().map(|o| OutboxItem { error: crate::mail::send_error(&o.id), outgoing: o }).collect())
    })
    .await
}

/// Sends a waiting message now instead of at its time; false when it already went.
#[tauri::command]
pub async fn mail_send_now(app: tauri::AppHandle, id: String) -> Res<bool> {
    off_ui(app, move |app| crate::mail::send_now(app, &id)).await
}

/// Saves an attachment to the data folder and opens it. Reading a large email and
/// writing its file run off the window's thread; opening the file runs on it.
#[tauri::command]
pub async fn mail_attachment(app: tauri::AppHandle, id: Id, index: usize) -> Res<()> {
    let (path, safe) = off_ui(app.clone(), move |app| save_attachment(app, &id, index)).await?;
    // A file that runs code is shown in its folder, never started by a click in an email.
    if runs_code(&safe) {
        on_ui(&app, move || tauri_plugin_opener::reveal_item_in_dir(&path)).await?;
        return Err(format!(
            "{safe} can run programs on this PC, so TimeStack shows it in its folder instead of opening it. Open it only if you trust the sender."
        ));
    }
    on_ui(&app, move || tauri_plugin_opener::open_path(path.display().to_string(), None::<&str>)).await
}

/// An attachment shown in the window: what it is, and its bytes in base64.
#[derive(Serialize)]
pub struct Preview {
    /// `image/png`, `image/jpeg`, `image/gif`, `image/webp`, `image/bmp` or `application/pdf`.
    mime: &'static str,
    /// The file, in base64.
    data: String,
}

/// The largest attachment shown in the window; a larger one opens in its app.
const PREVIEW_MAX: usize = 25 * 1024 * 1024;

/// Shows an image or PDF attachment in the window. It is read from the email each time and
/// never written to disk, so an encrypted email's files stay off the disk too.
#[tauri::command]
pub async fn mail_attachment_preview(app: tauri::AppHandle, id: Id, index: usize) -> Res<Preview> {
    off_ui(app, move |app| {
        let (_, bytes) = attachment_bytes(app, &id, index)?;
        let mime = preview_kind(&bytes).ok_or_else(|| "This file cannot be shown here. Open it in its app.".to_owned())?;
        Ok(Preview { mime, data: timestack_mail::b64::encode(&bytes) })
    })
    .await
}

/// What the window can show, from the file's first bytes, never from the name or type the
/// sender gave it: a web page named photo.png is not shown.
pub(super) fn preview_kind(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() > PREVIEW_MAX {
        return None;
    }
    match bytes {
        [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, ..] => Some("image/png"),
        [0xFF, 0xD8, 0xFF, ..] => Some("image/jpeg"),
        [b'G', b'I', b'F', b'8', b'7' | b'9', b'a', ..] => Some("image/gif"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        [b'B', b'M', ..] if bytes.len() > 26 => Some("image/bmp"),
        [b'%', b'P', b'D', b'F', b'-', ..] => Some("application/pdf"),
        _ => None,
    }
}

/// An attachment's name and bytes, from the email kept on this PC (decrypted, for an encrypted one).
fn attachment_bytes(app: &tauri::AppHandle, id: &Id, index: usize) -> Res<(String, Vec<u8>)> {
    let (m, raw) = sync::with_store(app, |s| Ok((s.message(id)?, s.message_raw(id)?)))?;
    let m = m.ok_or_else(|| "That email is gone.".to_owned())?;
    let raw = raw.ok_or_else(|| "The file is not kept on this PC; it is older than the offline mail setting.".to_owned())?;
    if m.protection == timestack_core::mail::Protection::Encrypted {
        return crate::secure::attachment(app, &m, &raw, index);
    }
    let a = m.attachments.iter().find(|a| a.index == index).ok_or_else(|| "That attachment is gone.".to_owned())?;
    let bytes = timestack_mail::parse::attachment(&raw, index).ok_or_else(|| "The file could not be read.".to_owned())?;
    Ok((a.name.clone(), bytes))
}

/// Writes an attachment to the data folder; returns its path and safe file name.
pub(super) fn save_attachment(app: &tauri::AppHandle, id: &Id, index: usize) -> Res<(std::path::PathBuf, String)> {
    let state = app.state::<AppState>();
    let (name, bytes) = attachment_bytes(app, id, index)?;
    let safe: String =
        name.chars().map(|c| if c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | ' ') { c } else { '_' }).collect();
    let dir = state.data_dir.join("attachments").join(id.as_str());
    std::fs::create_dir_all(&dir).map_err(msg)?;
    let path = dir.join(safe.trim_start_matches('.'));
    std::fs::write(&path, bytes).map_err(msg)?;
    // Marked as downloaded from the internet, as a browser does, so SmartScreen and Office's
    // Protected View check it; the file stays usable if the mark cannot be written.
    #[cfg(windows)]
    let _ = std::fs::write(format!("{}:Zone.Identifier", path.display()), "[ZoneTransfer]\r\nZoneId=3\r\n");
    Ok((path, safe))
}

/// Whether a file name's type runs code or changes the system when opened: programs,
/// scripts, installers, shortcuts, disk images and the like.
pub(super) fn runs_code(name: &str) -> bool {
    const TYPES: [&str; 4] = [
        "exe com scr pif bat cmd ps1 psm1 psd1 vbs vbe js jse wsf wsh hta",
        "msi msp mst msix msixbundle appx appxbundle appinstaller application",
        "lnk url website reg cpl inf scf jar gadget chm iso img vhd vhdx xll",
        "settingcontent-ms library-ms search-ms diagcab msc sys dll ocx",
    ];
    let lower = name.trim_end_matches(['.', ' ']).to_lowercase();
    lower.rsplit_once('.').is_some_and(|(_, ext)| TYPES.iter().flat_map(|l| l.split_whitespace()).any(|t| t == ext))
}

/// Makes a task from an email, for today.
#[tauri::command]
pub async fn mail_to_task(app: tauri::AppHandle, id: Id) -> Res<Item> {
    with_state(app, move |state| mail_to_task_now(state, &id)).await
}

pub(super) fn mail_to_task_now(state: &tauri::State<'_, AppState>, id: &Id) -> Res<Item> {
    let mut s = store(state)?;
    let mut m = s.message(id).map_err(msg)?.ok_or_else(|| "That email is gone.".to_owned())?;
    let accounts = s.accounts().map_err(msg)?;
    let space = accounts.iter().find(|a| a.id == m.account).and_then(|a| a.space.clone());
    let mut it = Item::new(
        Id::generate().map_err(msg)?,
        format!("Reply: {}", m.subject),
        CalendarId::local(),
        jiff::ZonedDateTime::now().date(),
    );
    it.kind = timestack_core::ItemKind::Task;
    it.icon = timestack_core::Icon::Task;
    it.space = space;
    it.from_email = true;
    it.notes = format!("From {} <{}>: {}", m.from.label(), m.from.address, m.snippet);
    let it = s.put_item(&it).map_err(msg)?;
    m.tasked = true;
    s.update_message(&m).map_err(msg)?;
    Ok(it)
}

/// The folders of a mail account: path and role.
#[tauri::command]
pub async fn mail_folders(app: tauri::AppHandle, account: Id) -> Res<Vec<(String, String)>> {
    off_ui(app, move |app| {
        let a = sync::with_store(app, |s| s.accounts())?
            .into_iter()
            .find(|a| a.id == account)
            .ok_or_else(|| "No such account.".to_owned())?;
        Ok(crate::mail::folders(app, &a))
    })
    .await
}

/// Opens a link from an email in the browser or mail app: http, https and mailto only.
#[tauri::command]
pub fn open_url(url: String) -> Res<()> {
    let ok = url.starts_with("https://") || url.starts_with("http://") || url.starts_with("mailto:");
    if !ok || url.chars().any(char::is_control) {
        return Err("Only web and mail links open from TimeStack.".to_owned());
    }
    tauri_plugin_opener::open_url(url, None::<&str>).map_err(msg)
}

/// Answers an invitation: `yes`, `maybe` or `no`.
#[tauri::command]
pub async fn mail_invite(app: tauri::AppHandle, id: Id, answer: String) -> Res<Option<Item>> {
    off_ui(app, move |app| crate::mail::answer_invite(app, &id, &answer)).await
}

#[tauri::command]
pub async fn mail_unsubscribe(app: tauri::AppHandle, id: Id) -> Res<String> {
    crate::mail::unsubscribe(&app, &id).await
}

/// Automatic replies on Gmail and Outlook mailboxes; returns the problems.
#[tauri::command]
pub async fn mail_auto_reply(
    app: tauri::AppHandle,
    on: bool,
    from: String,
    to: String,
    message: String,
    accounts: Vec<String>,
) -> Res<Vec<String>> {
    Ok(crate::mail::set_auto_reply(&app, on, &from, &to, &message, &accounts).await)
}

#[cfg(test)]
mod tests {
    use super::{preview_kind, runs_code};

    #[test]
    fn programs_in_attachments_are_not_opened() {
        for name in
            ["invoice.pdf.exe", "setup.MSI", "run.js", "notes.hta", "link.lnk", "x.ps1", "disk.iso", "a.exe. ", "page.url"]
        {
            assert!(runs_code(name), "{name}");
        }
        for name in ["report.pdf", "q4.xlsx", "photo.jpg", "notes.txt", "archive.zip", "noextension"] {
            assert!(!runs_code(name), "{name}");
        }
    }

    #[test]
    fn previews_are_known_by_their_bytes_not_their_names() {
        assert_eq!(preview_kind(b"\x89PNG\r\n\x1a\nrest"), Some("image/png"));
        assert_eq!(preview_kind(b"\xff\xd8\xff\xe0rest"), Some("image/jpeg"));
        assert_eq!(preview_kind(b"GIF89a.."), Some("image/gif"));
        assert_eq!(preview_kind(b"RIFF\0\0\0\0WEBPVP8 "), Some("image/webp"));
        assert_eq!(preview_kind(b"%PDF-1.7\n"), Some("application/pdf"));
        assert_eq!(preview_kind(&[b"BM".as_slice(), &[0; 40]].concat()), Some("image/bmp"));
        for other in [b"<html><script>".as_slice(), b"<svg onload=x>", b"PK\x03\x04", b"", b"BM"] {
            assert_eq!(preview_kind(other), None, "{other:?}");
        }
        assert_eq!(preview_kind(&[b"%PDF-".as_slice(), &vec![0; 25 * 1024 * 1024]].concat()), None, "too large");
    }
}
