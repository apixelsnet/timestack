//! Actions on email: read, star, move and Undo of moves, invitations,
//! unsubscribing and automatic replies.
//!
//! Feature doc: docs/features/16-mail-organizing.md, 17-mail-and-calendar.md

use super::*;

/// Changes emails here, each as it is now: what changed on it while its
/// server was asked stays. Marked as touched first, so a sync that read the
/// server before this cannot put the old state back in between.
pub(crate) fn change_here(app: &AppHandle, ids: &[Id], change: impl Fn(&mut Message)) -> Result<(), String> {
    touch(ids);
    with_store(app, |s| s.change_messages(ids, change)).map(|_| ())
}

/// What an action that does not move a message changes on it.
pub(super) fn apply(m: &mut Message, act: &str) {
    if let Some(mark) = Mark::named(act) {
        mark.set(m);
        return;
    }
    match act {
        "pin" => m.pinned = true,
        "unpin" => m.pinned = false,
        "mute" => m.muted = true,
        "unmute" => m.muted = false,
        "unsnooze" => m.snoozed = None,
        other => {
            if let Some(ms) = other.strip_prefix("snooze:").and_then(|v| v.parse::<i64>().ok()) {
                m.snoozed = Some(ms);
            } else if let Some(stack) = other.strip_prefix("stack:").and_then(timestack_core::mail::Stack::named) {
                m.stack = stack;
            }
        }
    }
}

/// An email that was moved, with what Undo needs to move it back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Moved {
    /// Its ID before.
    pub was: Id,
    /// Its ID now.
    pub id: Id,
    /// The folder it was in.
    pub from: String,
}

/// Applies an action to messages, here and on the server: `read`, `unread`,
/// `star`, `unstar`, `archive`, `trash`, `spam`, `inbox`, and the ones kept
/// in TimeStack: `pin`, `unpin`, `mute`, `unmute`, `snooze:<ms>`, `unsnooze`,
/// `stack:<name>` (docs/features/16-mail-organizing.md).
/// Returns the emails it moved, which can have another ID now.
pub async fn action(app: &AppHandle, ids: &[Id], act: &str) -> Result<Vec<Moved>, String> {
    if let Some(mark) = Mark::named(act) {
        return mark::mark(app, ids, mark, Copies::Along).await?.error.map_or(Ok(Vec::new()), Err);
    }
    // The copies of an email delivered more than once follow the one shown.
    let ids = with_store(app, |s| s.with_copies(ids))?;
    if matches!(act, "archive" | "trash" | "spam" | "inbox") {
        return move_emails(app, &ids, act).await;
    }
    // Move to a folder of your own.
    if let Some(to) = act.strip_prefix("move:") {
        if !to.starts_with(OWN) && !matches!(to, "archive" | "trash" | "spam" | "inbox") {
            return Err(format!("{to} is not a folder emails can be moved to."));
        }
        return move_emails(app, &ids, to).await;
    }
    change_here(app, &ids, |m| apply(m, act))?;
    Ok(Vec::new())
}

/// Moves emails back to the folders they were in (Undo). Their copies were
/// moved with them, so they are among these emails.
pub async fn move_back(app: &AppHandle, moved: &[Moved]) -> Result<(), String> {
    let mut by_folder: BTreeMap<&str, Vec<Id>> = BTreeMap::new();
    let mut missing = 0;
    for m in moved {
        if !ROLES.contains(&m.from.as_str()) && !m.from.starts_with(OWN) {
            return Err(format!("{} is not a folder emails can be moved back to.", m.from));
        }
        match with_store(app, |s| s.message(&m.id))? {
            Some(_) => by_folder.entry(&m.from).or_default().push(m.id.clone()),
            None => missing += 1,
        }
    }
    let mut problem = None;
    for (folder, ids) in by_folder {
        // One folder's problem does not keep the others from going back.
        if let Err(e) = move_emails(app, &ids, folder).await {
            problem.get_or_insert(e);
        }
    }
    match problem {
        Some(e) => Err(e),
        None if missing > 0 => Err(format!(
            "{missing} of {} emails could not be moved back. Use Refresh in Mail, then move them from the folder they are in.",
            moved.len()
        )),
        None => Ok(()),
    }
}

/// Moves emails to a folder (one of [`ROLES`] or one of your own), here and on their servers.
pub(super) async fn move_emails(app: &AppHandle, ids: &[Id], to: &str) -> Result<Vec<Moved>, String> {
    let mut by_account: HashMap<String, Vec<Message>> = HashMap::new();
    for id in ids {
        if let Some(m) = with_store(app, |s| s.message(id))? {
            by_account.entry(m.account.to_string()).or_default().push(m);
        }
    }
    if by_account.is_empty() && !ids.is_empty() {
        return Err("This email is no longer here. Use Refresh in Mail, then try again.".to_owned());
    }
    let accounts = with_store(app, |s| s.accounts())?;
    let mut moved = Vec::new();
    // A folder of your own is in one mailbox: copies of the email in others stay.
    let mut elsewhere = false;
    for (acct, mut msgs) in by_account {
        let Some(account) = accounts.iter().find(|a| a.id.as_str() == acct) else { continue };
        if to.starts_with(OWN) && !folders::is_listed(app, &account.id, to) {
            elsewhere = true;
            continue;
        }
        // Those there already stay: moved again, they would only get another place.
        msgs.retain(|m| m.folder != to);
        // Imported mail lives only on this PC.
        let (local, msgs): (Vec<Message>, Vec<Message>) = msgs.into_iter().partition(|m| m.remote.is_empty());
        for m in &local {
            moved.extend(move_local(app, m, to)?);
        }
        if msgs.is_empty() {
            continue;
        }
        if matches!(account.kind, AccountKind::Google | AccountKind::Microsoft) {
            moved.extend(move_web(app, account, &msgs, to).await?);
            continue;
        }
        let target = match to.strip_prefix(OWN) {
            Some(path) => path.to_owned(),
            None => path_of(app, account, to).ok_or_else(|| format!("{} has no {to} folder.", account.name))?,
        };
        let mut conn = connect(app, account).await?;
        for m in &msgs {
            moved.push(move_imap(app, account, &mut conn, m, to, &target).await?);
        }
        conn.logout().await;
    }
    if elsewhere && moved.is_empty() {
        return Err("That folder is no longer in this mailbox. Use Refresh in Mail, then try again.".to_owned());
    }
    Ok(moved)
}

/// Keeps a move here once its server has made it. `place` is the email's
/// new key and place there, when they changed and the server said them.
pub(super) fn moved_here(
    app: &AppHandle,
    account: &Account,
    m: &Message,
    to: &str,
    place: Option<(String, String)>,
) -> Result<Moved, String> {
    let id = if let Some((key, remote)) = place {
        let id = local_id(account, &key);
        touch(&[m.id.clone(), id.clone()]);
        with_store(app, |s| s.move_message(&m.id, &id, &remote, to))?;
        id
    } else {
        change_here(app, std::slice::from_ref(&m.id), |m| to.clone_into(&mut m.folder))?;
        m.id.clone()
    };
    Ok(Moved { was: m.id.clone(), id, from: m.folder.clone() })
}

/// Moves an email on its IMAP server, and finds out where it went.
pub(super) async fn move_imap(
    app: &AppHandle,
    account: &Account,
    conn: &mut Conn,
    m: &Message,
    to: &str,
    target: &str,
) -> Result<Moved, String> {
    let (path, uid) = mark::imap_place(&m.remote).ok_or_else(|| "An email has no place on the server.".to_owned())?;
    let home = m.folder.strip_prefix(OWN).map(str::to_owned).or_else(|| path_of(app, account, &m.folder));
    let (path, uid) = match home.filter(|home| home != path) {
        // Moved there before, by a version or on a server that did not say its new UID.
        Some(home) => {
            let found = conn.find(&home, &m.message_id).await.map_err(|e| e.to_string())?;
            let uid =
                found.ok_or_else(|| format!("“{}” was not found in {home}. Use Refresh in Mail, then try again.", m.subject))?;
            (home, uid)
        }
        None => {
            select_known(app, account, conn, path).await?;
            (path.to_owned(), uid)
        }
    };
    let _moving = Moving::start(&m.id);
    let new = match conn.move_to(uid, target).await.map_err(|e| e.to_string())? {
        Some(new) => Some(new),
        // The server does not say it. Not finding it leaves the email to the next sync.
        None => conn.find(target, &m.message_id).await.unwrap_or_else(|e| {
            tracing::warn!(folder = %target, "mail: looking for a moved email: {e}");
            None
        }),
    };
    if m.folder == "archive" {
        // Gmail's All Mail keeps an email that is moved out of it: then it is read there again.
        missed::keep(app, &missed_key(account, &path), [(uid.to_string().as_str(), Asked::NotYet)])?;
    }
    moved_here(app, account, m, to, new.map(|uid| (format!("{target}/{uid}"), format!("{target}\n{uid}"))))
}

/// Moves Gmail and Outlook emails.
pub(super) async fn move_web(app: &AppHandle, account: &Account, msgs: &[Message], to: &str) -> Result<Vec<Moved>, String> {
    let token = crate::providers::access_token(app, account).await?;
    let base = crate::providers::mail_base(account.kind);
    let mut moved = Vec::new();
    for m in msgs {
        let id = m.remote.as_str();
        let _moving = Moving::start(&m.id);
        let place = if account.kind == AccountKind::Google {
            let c = gmail::Client::with_http(crate::net::mail(app), &token, &base);
            // Folders are labels, and the ID stays. Sent and drafts keep theirs in Trash.
            // Moved out of a label of your own, it loses that label.
            let mut out: Vec<&str> = m.folder.strip_prefix(OWN).into_iter().collect();
            let done = match to {
                "trash" => c.trash(id).await,
                "spam" => {
                    out.extend(["INBOX", "TRASH"]);
                    c.modify(id, &["SPAM"], &out).await
                }
                "inbox" => {
                    out.extend(["TRASH", "SPAM"]);
                    c.modify(id, &["INBOX"], &out).await
                }
                _ => {
                    out.extend(["INBOX", "TRASH", "SPAM"]);
                    let add: Vec<&str> = to.strip_prefix(OWN).into_iter().collect();
                    c.modify(id, &add, &out).await
                }
            };
            done.map_err(|e| e.to_string())?;
            None
        } else {
            let c = graph::Client::with_http(crate::net::mail(app), &token, &base);
            let folder = match to.strip_prefix(OWN) {
                Some(own) => own,
                None => {
                    graph::FOLDERS
                        .iter()
                        .find(|(_, role)| *role == to)
                        .ok_or_else(|| format!("{} has no {to} folder.", account.name))?
                        .0
                }
            };
            // Outlook gives a moved email another ID.
            c.move_to(id, folder).await.map_err(|e| e.to_string())?.map(|new| (new.clone(), new))
        };
        moved.push(moved_here(app, account, m, to, place)?);
    }
    Ok(moved)
}

/// Moves an email that lives only on this PC. A draft kept here is removed
/// instead of moved to Trash, so there is nothing to move back.
pub(super) fn move_local(app: &AppHandle, m: &Message, to: &str) -> Result<Option<Moved>, String> {
    if to == "trash" && open_draft(app, &m.id)?.is_some() {
        delete_draft(app, &m.id)?;
        return Ok(None);
    }
    change_here(app, std::slice::from_ref(&m.id), |m| to.clone_into(&mut m.folder))?;
    Ok(Some(Moved { was: m.id.clone(), id: m.id.clone(), from: m.folder.clone() }))
}

/// Answers an invitation by email and, for yes or maybe, adds it to the calendar.
pub fn answer_invite(app: &AppHandle, id: &Id, answer: &str) -> Result<Option<timestack_core::Item>, String> {
    let m = with_store(app, |s| s.message(id))?.ok_or_else(|| "That email is gone.".to_owned())?;
    let s = m.suggestion.clone().filter(|s| s.kind == "invite").ok_or_else(|| "That email is not an invitation.".to_owned())?;
    let account = with_store(app, |st| st.accounts())?
        .into_iter()
        .find(|a| a.id == m.account)
        .ok_or_else(|| "The account is gone.".to_owned())?;
    let word = match answer {
        "yes" => "Accepted",
        "maybe" => "Tentative",
        _ => "Declined",
    };
    let me = my_address(&account, &m);
    let draft = DraftIn {
        account: account.id.clone(),
        from: me.clone(),
        from_name: name_of(app, &account.id),
        to: s.organizer.clone(),
        cc: String::new(),
        subject: format!("{word}: {}", s.title),
        html: format!("<p>{word}: {}</p>", s.title.replace('&', "&amp;").replace('<', "&lt;")),
        in_reply_to: m.message_id.clone(),
        send_at: None,
        files: Vec::new(),
        calendar: Some(extract::invite_reply(&s, &me, answer)),
        encrypt: false,
        sign: false,
        follow_up: None,
        replaces: None,
    };
    queue(app, &draft)?;
    if answer == "no" {
        return Ok(None);
    }
    let date = s.date.parse::<jiff::civil::Date>().map_err(|e| e.to_string())?;
    let mut it =
        timestack_core::Item::new(Id::generate().map_err(|e| e.to_string())?, s.title.clone(), CalendarId::local(), date);
    it.start = s.start;
    it.end = s.end;
    it.location = s.location.clone();
    it.space = account.space.clone();
    it.from_email = true;
    it.remote = Some(timestack_core::Remote {
        uid: s.uid.clone(),
        href: String::new(),
        etag: String::new(),
        recurring: false,
        series: String::new(),
    });
    let it = with_store(app, |st| st.put_item(&it))?;
    Ok(Some(it))
}

/// Unsubscribes from a list: one-click (RFC 8058) for web addresses, else
/// the page opens; an email for mailto addresses. Then archives the email.
pub async fn unsubscribe(app: &AppHandle, id: &Id) -> Result<String, String> {
    let m = with_store(app, |s| s.message(id))?.ok_or_else(|| "That email is gone.".to_owned())?;
    let target = m.unsubscribe.clone().ok_or_else(|| "This email has no unsubscribe address.".to_owned())?;
    // The address comes from the sender: one plain address or web page, nothing hidden in it.
    if target.chars().any(char::is_control) {
        return Err("This unsubscribe address is not a web or mail address.".to_owned());
    }
    let said = if let Some(mail) = target.strip_prefix("mailto:") {
        let (addr, query) = mail.split_once('?').unwrap_or((mail, ""));
        if addr.is_empty() || addr.contains(|c: char| c.is_whitespace() || ",;<>\"'%".contains(c)) {
            return Err("This unsubscribe address is not one email address.".to_owned());
        }
        let subject = query.split('&').find_map(|kv| kv.strip_prefix("subject=")).unwrap_or("unsubscribe").replace("%20", " ");
        queue(
            app,
            &DraftIn {
                account: m.account.clone(),
                from: String::new(),
                from_name: name_of(app, &m.account),
                to: addr.to_owned(),
                cc: String::new(),
                subject,
                html: "<p>unsubscribe</p>".into(),
                in_reply_to: String::new(),
                send_at: None,
                files: Vec::new(),
                calendar: None,
                encrypt: false,
                sign: false,
                follow_up: None,
                replaces: None,
            },
        )?;
        "Sent the unsubscribe email.".to_owned()
    } else if target.starts_with("https://") {
        // One-click goes only to a server on the internet: a sender cannot make the click reach
        // this PC or a device on the home network; those pages open in the browser instead.
        let host = url::Url::parse(&target).ok().and_then(|u| u.host_str().map(str::to_owned));
        let public = host.as_deref().is_some_and(|h| !h.is_empty() && !timestack_core::net::is_private(h));
        let http = reqwest::Client::builder().timeout(Duration::from_secs(20)).build().map_err(|e| e.to_string())?;
        let ok = if public {
            http.post(&target)
                .header(reqwest::header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body("List-Unsubscribe=One-Click")
                .send()
                .await
                .is_ok_and(|r| r.status().is_success())
        } else {
            false
        };
        if ok {
            "Unsubscribed.".to_owned()
        } else {
            tauri_plugin_opener::open_url(&target, None::<&str>).map_err(|e| e.to_string())?;
            "The sender's unsubscribe page is open in your browser.".to_owned()
        }
    } else {
        return Err("This unsubscribe address is not a web or mail address.".to_owned());
    };
    let _ = action(app, std::slice::from_ref(id), "archive").await;
    Ok(said)
}

/// Turns automatic replies on or off on Gmail and Outlook mailboxes (IMAP
/// mailboxes are answered by TimeStack while it runs). Returns the problems.
pub async fn set_auto_reply(app: &AppHandle, on: bool, from: &str, to: &str, text: &str, only: &[String]) -> Vec<String> {
    let mut problems = Vec::new();
    let tz = TimeZone::system();
    let ms = |d: &str, end: bool| -> i64 {
        d.parse::<jiff::civil::Date>()
            .ok()
            .map(|d| if end { d.saturating_add(jiff::Span::new().days(1)) } else { d })
            .and_then(|d| tz.to_timestamp(d.at(0, 0, 0, 0)).ok())
            .map_or(0, |t| t.as_millisecond())
    };
    let (start, end) = (ms(from, false), ms(to, true));
    let iso =
        |t: i64| jiff::Timestamp::from_millisecond(t).map(|t| t.strftime("%Y-%m-%dT%H:%M:%S").to_string()).unwrap_or_default();
    for account in with_store(app, |s| s.accounts())
        .unwrap_or_default()
        .into_iter()
        .filter(|a| a.mail && matches!(a.kind, AccountKind::Google | AccountKind::Microsoft))
    {
        if !only.is_empty() && !only.iter().any(|o| o == account.id.as_str()) {
            continue;
        }
        let result = async {
            let token = crate::providers::access_token(app, &account).await?;
            let base = crate::providers::mail_base(account.kind);
            let html = format!("<p>{}</p>", text.replace('&', "&amp;").replace('<', "&lt;").replace('\n', "<br>"));
            if account.kind == AccountKind::Google {
                gmail::Client::with_http(crate::net::mail(app), &token, &base)
                    .vacation(on, "Away", &html, start, end)
                    .await
                    .map_err(|e| e.to_string())
            } else {
                graph::Client::with_http(crate::net::mail(app), &token, &base)
                    .auto_reply(on, &html, &iso(start), &iso(end))
                    .await
                    .map_err(|e| e.to_string())
            }
        }
        .await;
        if let Err(e) = result {
            problems.push(format!("{}: {e}", account.name));
        }
    }
    problems
}
