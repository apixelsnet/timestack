//! Drafts: kept here as they are written, and on the mail server too (in its
//! Drafts folder, or as a Gmail or Outlook draft), so one started here can be
//! finished on another device. A draft written elsewhere opens here to finish;
//! the draft written from it then takes its place, here and on the server.
//!
//! Feature doc: docs/features/15-mail-writing.md

use super::*;

/// How long a draft waits after its last change before it goes to the server,
/// so a draft saved as it is written is sent once, not at every pause.
const WAIT: Duration = Duration::from_secs(5);

/// Where a draft kept here holds what the composer needs to open it again.
pub(super) fn draft_key(id: &Id) -> String {
    format!("draft:{id}")
}

/// Where the place of a draft's copy on the server is kept ([`Uploaded`]).
fn server_key(id: &Id) -> String {
    format!("draft-server:{id}")
}

/// Marks a draft whose latest version is not on the server yet: written
/// offline, refused, or waiting for [`WAIT`]. Tried again after each sync.
const PENDING: &str = "draft-pending:";

fn pending_key(id: &Id) -> String {
    format!("{PENDING}{id}")
}

/// The draft here that a server copy belongs to, by the copy's Message-ID or
/// its ID at Gmail or Outlook, so a sync leaves the copy out.
fn own_key(server: &str) -> String {
    format!("draft-own:{server}")
}

/// Where the copy of a draft is on the server.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub(super) struct Uploaded {
    /// The account it was saved to.
    account: Id,
    /// Its Message-ID.
    mid: String,
    /// Its draft ID at Gmail, or its message ID at Outlook; empty on IMAP.
    remote: String,
    /// The ID of its message at Gmail or Outlook, as a sync reads it.
    message: String,
}

/// One upload or removal at a time, so the copy on the server is the last one.
static UPLOADS: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Each draft's latest change, so only the upload after its last change runs.
static CHANGES: std::sync::LazyLock<Mutex<HashMap<String, u64>>> = std::sync::LazyLock::new(|| Mutex::new(HashMap::new()));

fn changed(id: &Id) -> u64 {
    CHANGES.lock().map_or(0, |mut m| {
        let n = m.entry(id.to_string()).or_insert(0);
        *n += 1;
        *n
    })
}

fn latest(id: &Id) -> u64 {
    CHANGES.lock().map_or(0, |m| m.get(id.as_str()).copied().unwrap_or(0))
}

fn account_of(app: &AppHandle, id: &Id) -> Result<Account, String> {
    with_store(app, |s| s.accounts())?
        .into_iter()
        .find(|a| a.id == *id)
        .ok_or_else(|| "Pick the account to send from.".to_owned())
}

/// The draft as an email. Its Message-ID comes from its ID here, so each
/// version of it has the same one.
fn message_of(account: &Account, id: &Id, d: &DraftIn) -> Result<Vec<u8>, String> {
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
    let domain = sender.split('@').nth(1).unwrap_or("timestack.local");
    compose::build(&draft, &format!("{}@{domain}", id.as_str().to_lowercase())).map_err(|e| e.to_string())
}

/// Keeps an email being written in Drafts: a new draft, or `id` again.
/// Attachments and a send time are not kept. Its copy on the server follows
/// a few seconds later. Returns its ID.
pub fn save_draft(app: &AppHandle, id: Option<&Id>, d: &DraftIn) -> Result<Id, String> {
    let account = account_of(app, &d.account)?;
    let id = match id {
        Some(id) => id.clone(),
        None => local_id(&account, Id::generate().map_err(|e| e.to_string())?.as_str()),
    };
    let raw = message_of(&account, &id, d)?;
    let p = parse::parse(&raw).ok_or_else(|| "The draft could not be saved.".to_owned())?;
    // No place on the server: syncs and server actions leave this row alone.
    let (mut m, html) = message_from(&account, "drafts", id.as_str(), String::new(), &p, true, false);
    m.id = id.clone();
    m.date = now_ms();
    m.suggestion = None;
    let mut stored = d.clone();
    stored.files.clear();
    stored.send_at = None;
    // Only its first save takes the place of a draft from the server.
    let replaces = stored.replaces.take().filter(|_| with_store(app, |s| s.meta(&draft_key(&id))).ok().flatten().is_none());
    let json = serde_json::to_string(&stored).map_err(|e| e.to_string())?;
    with_store(app, |s| {
        s.put_message(&m, &html, &p.text, None)?;
        s.set_meta(&draft_key(&m.id), Some(&json))?;
        s.set_meta(&pending_key(&m.id), Some("1"))
    })?;
    if let Some(original) = replaces {
        take_place_of(app, &original);
    }
    upload_later(app, &m.id);
    Ok(m.id)
}

/// Sends a draft to its server once it has not changed for [`WAIT`].
fn upload_later(app: &AppHandle, id: &Id) {
    let change = changed(id);
    let (app, id) = (app.clone(), id.clone());
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(WAIT).await;
        if latest(&id) != change {
            return;
        }
        let _one = UPLOADS.lock().await;
        if let Err(e) = upload(&app, &id).await {
            tracing::warn!("draft not saved on the mail server yet: {e}");
        }
    });
}

/// Sends the drafts of an account that are not on its server yet: after a
/// sync, so a draft written offline goes up once the server answers again,
/// and those kept here before drafts went to the server.
pub(crate) async fn upload_pending_drafts(app: &AppHandle, account: &Account) {
    let listed =
        with_store(app, |s| Ok((s.meta_prefixed("draft:")?, s.meta_prefixed(PENDING)?, s.meta_prefixed("draft-server:")?)));
    let Ok((drafts, pending, placed)) = listed else { return };
    let marked = |prefix: &str, list: &[(String, String)], id: &str| list.iter().any(|(k, _)| k.strip_prefix(prefix) == Some(id));
    for (key, json) in drafts {
        let Some(id) = key.strip_prefix("draft:") else { continue };
        let due = marked(PENDING, &pending, id) || !marked("draft-server:", &placed, id);
        if !due || !serde_json::from_str::<DraftIn>(&json).is_ok_and(|d| d.account == account.id) {
            continue;
        }
        let id = Id::from_string(id);
        let _one = UPLOADS.lock().await;
        if let Err(e) = upload(app, &id).await {
            tracing::warn!(account = %account.name, "draft not saved on the mail server yet: {e}");
            return;
        }
    }
}

/// Puts a draft's latest version on its server, in place of the copy there.
/// An email to be encrypted is never kept on the server unencrypted.
async fn upload(app: &AppHandle, id: &Id) -> Result<(), String> {
    // Discarded or sent meanwhile.
    let Some(json) = with_store(app, |s| s.meta(&draft_key(id)))? else { return Ok(()) };
    let d: DraftIn = serde_json::from_str(&json).map_err(|e| e.to_string())?;
    let account = account_of(app, &d.account)?;
    let mut before: Option<Uploaded> = with_store(app, |s| s.meta(&server_key(id)))?.and_then(|j| serde_json::from_str(&j).ok());
    // Moved to another account, or now to be encrypted: the copy there goes.
    if let Some(b) = &before
        && (b.account != account.id || d.encrypt)
    {
        if let Ok(old) = account_of(app, &b.account) {
            remove(app, &old, b).await?;
        }
        forget(app, id, b)?;
        before = None;
    }
    if d.encrypt || !account.mail {
        return with_store(app, |s| s.set_meta(&pending_key(id), None));
    }
    let raw = message_of(&account, id, &d)?;
    let mid = parse::parse(&raw).map(|p| p.message_id).unwrap_or_default();
    let now = match account.kind {
        AccountKind::Imap => {
            // Its Drafts folder is known after the first sync; the draft waits until then.
            let Some(path) = path_of(app, &account, "drafts") else { return Ok(()) };
            let mut conn = connect(app, &account).await?;
            let saved = conn.save_draft(&path, &raw, &mid).await.map_err(|e| e.to_string());
            conn.logout().await;
            saved?;
            Uploaded { account: account.id.clone(), mid, remote: String::new(), message: String::new() }
        }
        AccountKind::Google => {
            let token = crate::providers::access_token(app, &account).await?;
            let c = gmail::Client::with_http(crate::net::mail(app), &token, &crate::providers::mail_base(account.kind));
            let existing = before.as_ref().map(|b| b.remote.as_str()).filter(|r| !r.is_empty());
            let (draft, message) = c.save_draft(existing, &raw).await.map_err(|e| e.to_string())?;
            Uploaded { account: account.id.clone(), mid, remote: draft, message }
        }
        AccountKind::Microsoft => {
            let token = crate::providers::access_token(app, &account).await?;
            let c = graph::Client::with_http(crate::net::mail(app), &token, &crate::providers::mail_base(account.kind));
            // Outlook does not change a draft from MIME: a new one takes its place.
            let made = c.create_draft(&raw).await.map_err(|e| e.to_string())?;
            if let Some(b) = &before
                && !b.remote.is_empty()
                && let Err(e) = c.delete(&b.remote).await
            {
                tracing::warn!("the earlier copy of a draft stays in Outlook: {e}");
            }
            Uploaded { account: account.id.clone(), mid, remote: made.clone(), message: made }
        }
        AccountKind::Ics | AccountKind::CalDav => return with_store(app, |s| s.set_meta(&pending_key(id), None)),
    };
    let place = serde_json::to_string(&now).map_err(|e| e.to_string())?;
    with_store(app, |s| {
        if let Some(b) = &before
            && !b.message.is_empty()
            && b.message != now.message
        {
            s.set_meta(&own_key(&b.message), None)?;
        }
        s.set_meta(&server_key(id), Some(&place))?;
        for key in [&now.mid, &now.message] {
            if !key.is_empty() {
                s.set_meta(&own_key(key), Some(id.as_str()))?;
            }
        }
        // Changed again meanwhile: it stays marked, and goes up again.
        if s.meta(&draft_key(id))?.as_deref() == Some(json.as_str()) {
            s.set_meta(&pending_key(id), None)?;
        }
        Ok(())
    })
}

/// Deletes the copy of a draft from its server.
async fn remove(app: &AppHandle, account: &Account, u: &Uploaded) -> Result<(), String> {
    match account.kind {
        AccountKind::Imap => {
            let Some(path) = path_of(app, account, "drafts") else { return Ok(()) };
            let mut conn = connect(app, account).await?;
            let removed = conn.remove_draft(&path, &u.mid).await.map_err(|e| e.to_string());
            conn.logout().await;
            removed.map(|_| ())
        }
        AccountKind::Google => {
            let token = crate::providers::access_token(app, account).await?;
            let c = gmail::Client::with_http(crate::net::mail(app), &token, &crate::providers::mail_base(account.kind));
            let drafts = if !u.remote.is_empty() {
                vec![u.remote.clone()]
            } else if !u.mid.is_empty() {
                c.drafts_with(&u.mid).await.map_err(|e| e.to_string())?
            } else {
                Vec::new()
            };
            if drafts.is_empty() && !u.message.is_empty() {
                return c.trash(&u.message).await.map_err(|e| e.to_string());
            }
            for draft in drafts {
                c.delete_draft(&draft).await.map_err(|e| e.to_string())?;
            }
            Ok(())
        }
        AccountKind::Microsoft if !u.remote.is_empty() => {
            let token = crate::providers::access_token(app, account).await?;
            let c = graph::Client::with_http(crate::net::mail(app), &token, &crate::providers::mail_base(account.kind));
            c.delete(&u.remote).await.map_err(|e| e.to_string())
        }
        _ => Ok(()),
    }
}

/// Forgets where a draft's copy on the server was.
fn forget(app: &AppHandle, id: &Id, u: &Uploaded) -> Result<(), String> {
    with_store(app, |s| {
        s.set_meta(&server_key(id), None)?;
        for key in [&u.mid, &u.message] {
            if !key.is_empty() && s.meta(&own_key(key))?.as_deref() == Some(id.as_str()) {
                s.set_meta(&own_key(key), None)?;
            }
        }
        Ok(())
    })
}

/// Removes a draft written elsewhere, here and on its server, now that a
/// draft written from it here takes its place.
fn take_place_of(app: &AppHandle, original: &Id) {
    let Ok(Some(m)) = with_store(app, |s| s.message(original)) else { return };
    if m.folder != "drafts" || m.remote.is_empty() {
        return;
    }
    let Ok(account) = account_of(app, &m.account) else { return };
    if let Err(e) = with_store(app, |s| s.delete_message(original)) {
        tracing::warn!("a replaced draft stays: {e}");
        return;
    }
    // Gmail's drafts are found by Message-ID; Outlook's by the message's ID.
    let remote = if account.kind == AccountKind::Microsoft { m.remote.clone() } else { String::new() };
    let gone = Uploaded { account: m.account.clone(), mid: m.message_id.clone(), remote, message: m.remote.clone() };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let _one = UPLOADS.lock().await;
        if let Err(e) = remove(&app, &account, &gone).await {
            tracing::warn!("a replaced draft stays on the mail server: {e}");
        }
    });
}

/// What the composer needs to open a draft: one kept here, or one written
/// elsewhere (in Drafts, from its server), which a draft written from it here
/// will take the place of. `None` for any other email.
pub fn open_draft(app: &AppHandle, id: &Id) -> Result<Option<String>, String> {
    if let Some(json) = with_store(app, |s| s.meta(&draft_key(id)))? {
        return Ok(Some(json));
    }
    let Some(m) = with_store(app, |s| s.message(id))? else { return Ok(None) };
    if m.folder != "drafts" || m.remote.is_empty() {
        return Ok(None);
    }
    let account = account_of(app, &m.account)?;
    let html = with_store(app, |s| s.message_body(id))?.map(|(html, _)| html).unwrap_or_default();
    serde_json::to_string(&written_elsewhere(&account, &m, html)).map(Some).map_err(|e| e.to_string())
}

/// A draft from the server as the composer opens it.
fn written_elsewhere(account: &Account, m: &Message, html: String) -> DraftIn {
    let from = m.from.address.to_lowercase();
    DraftIn {
        account: account.id.clone(),
        from: if account.sends_from(&from) && from != account.user.to_lowercase() { from } else { String::new() },
        from_name: String::new(),
        to: typed(&m.to),
        cc: typed(&m.cc),
        subject: m.subject.clone(),
        html,
        in_reply_to: m.in_reply_to.clone(),
        send_at: None,
        files: Vec::new(),
        calendar: None,
        encrypt: false,
        sign: false,
        follow_up: None,
        replaces: Some(m.id.clone()),
    }
}

/// People as they are typed in To and Cc: `Name <address>`, the name in
/// quotes when it has a comma or another sign that would split it.
fn typed(people: &[Contact]) -> String {
    people
        .iter()
        .map(|c| {
            let name = c.name.replace('"', "");
            match name.trim() {
                "" => c.address.clone(),
                n if n.contains([',', ';', '<', '>']) => format!("\"{n}\" <{}>", c.address),
                n => format!("{n} <{}>", c.address),
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Whether an email a sync read is the server's copy of a draft kept here,
/// by its place on the server (`remote`) or its Message-ID.
pub(super) fn is_own_draft(app: &AppHandle, remote: &str, message_id: &str) -> bool {
    with_store(app, |s| {
        for key in [remote, message_id] {
            if key.is_empty() {
                continue;
            }
            if let Some(id) = s.meta(&own_key(key))?
                && s.meta(&draft_key(&Id::from_string(id)))?.is_some()
            {
                return Ok(true);
            }
        }
        Ok(false)
    })
    .unwrap_or(false)
}

/// Removes a draft (sent or discarded) here, then its copy on the server.
pub fn delete_draft(app: &AppHandle, id: &Id) -> Result<(), String> {
    let kept = with_store(app, |s| {
        if s.meta(&draft_key(id))?.is_none() {
            return Ok(false);
        }
        s.delete_message(id)?;
        s.set_meta(&draft_key(id), None)?;
        s.set_meta(&pending_key(id), None)?;
        Ok(true)
    })?;
    if !kept {
        return Ok(());
    }
    // An upload waiting for its time stops; one under way ends first, so the
    // copy it made is the one removed.
    changed(id);
    let (app, id) = (app.clone(), id.clone());
    tauri::async_runtime::spawn(async move {
        let _one = UPLOADS.lock().await;
        let Ok(Some(place)) = with_store(&app, |s| s.meta(&server_key(&id))) else { return };
        let Ok(u) = serde_json::from_str::<Uploaded>(&place) else { return };
        match account_of(&app, &u.account) {
            Ok(account) => {
                if let Err(e) = remove(&app, &account, &u).await {
                    tracing::warn!("a sent or discarded draft stays on the mail server: {e}");
                }
            }
            Err(e) => tracing::warn!("draft on the mail server: {e}"),
        }
        let _ = forget(&app, &id, &u);
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use timestack_core::mail::Contact;

    use super::typed;

    #[test]
    fn people_are_written_as_they_would_be_typed() {
        let c = |name: &str, address: &str| Contact { name: name.into(), address: address.into() };
        assert_eq!(
            typed(&[c("Ana Lima", "ana@example.com"), c("", "bo@example.com"), c("Lima, Ana", "al@example.com")]),
            "Ana Lima <ana@example.com>, bo@example.com, \"Lima, Ana\" <al@example.com>",
            "a name with a comma in quotes"
        );
        assert_eq!(typed(&[c("\"Q\"", "q@example.com")]), "Q <q@example.com>", "quotes in a name are dropped");
    }
}
