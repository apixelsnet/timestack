//! The outbox (Undo send, Send later), sending, and drafts.
//!
//! Feature doc: docs/features/15-mail-writing.md

use super::*;

/// Why each message still in the outbox failed the last time it was tried,
/// for the window's Outbox. Kept in memory: after a restart the next try
/// (within a minute) fills it again.
pub(super) static SEND_ERRORS: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

pub(super) fn set_send_error(id: &str, error: Option<&str>) {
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

pub(super) async fn send_due(app: &AppHandle) {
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
pub(super) async fn keep_sent_copy(app: &AppHandle, account: &Account, o: &Outgoing) {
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

pub(super) async fn send_one(app: &AppHandle, account: &Account, o: &Outgoing) -> Result<(), String> {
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
pub(super) fn sender_name(name: &str) -> String {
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
pub(super) fn draft_key(id: &Id) -> String {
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
