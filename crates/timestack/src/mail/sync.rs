//! IMAP sync: reading each folder, keeping new email, rules and
//! automatic replies on arrival, and changes made here winning over older flags.
//!
//! Feature doc: docs/features/14-mail-accounts-and-reading.md, 16-mail-organizing.md

use super::*;

/// What a sync of an IMAP account has done so far, kept when it ends early.
#[derive(Default)]
pub(super) struct Progress {
    /// Messages read, changed or removed.
    changed: usize,
    /// New messages in the inbox, for the notifications.
    fresh: Vec<Message>,
}

/// One sync of an IMAP account.
pub async fn sync_imap(app: &AppHandle, account: &Account) -> Result<usize, String> {
    let mut done = Progress::default();
    let ended = sync_folders(app, account, &mut done).await;
    // What was read before an error is not read again, so it is announced now.
    notify_new(app, account, &done.fresh);
    match ended {
        Ok(()) => {
            // After an error these wait for the account's next sync: they need the server too.
            run_pending(app, &account.id).await;
            ensure_watcher(app, account);
            Ok(done.changed)
        }
        Err(e) => {
            if done.changed > 0 {
                let _ = app.emit("data-changed", ());
            }
            Err(e)
        }
    }
}

/// Reads the standard folders, then those of your own. A dropped connection is opened again once,
/// and the folder goes on from where it stopped; a second drop, or a server
/// that stopped answering, ends the sync.
pub(super) async fn sync_folders(app: &AppHandle, account: &Account, done: &mut Progress) -> Result<(), String> {
    let server = imap::Server::parse(&account.url).map_err(|e| e.to_string())?;
    let pw = password(app, account)?;
    let mut conn = imap::connect(&server, account.sign_in_name(), &pw).await.map_err(|e| e.to_string())?;
    let all = conn.folders().await.map_err(|e| e.to_string())?;
    keep_folder_list(app, account, &all)?;
    let since = offline(app).synced().imap();
    let mut reconnected = false;
    let mut inbox = Ok(());
    let standard =
        ROLES.iter().filter_map(|&role| all.iter().find(|f| f.role == role).map(|f| (f.path.clone(), role.to_owned())));
    let own = all.iter().filter(|f| !ROLES.contains(&f.role.as_str())).map(|f| (f.path.clone(), format!("{OWN}{}", f.path)));
    let places: Vec<(String, String)> = standard.chain(own).collect();
    for (path, role) in &places {
        let mut result = sync_folder(app, account, &mut conn, path, role, &since, done).await;
        if let Err(e) = &result
            && conn.lost()
            && !conn.stalled()
            && !reconnected
        {
            tracing::info!(folder = %path, "mail sync: connecting again: {e}");
            reconnected = true;
            conn = imap::connect(&server, account.sign_in_name(), &pw).await.map_err(|e| e.to_string())?;
            result = sync_folder(app, account, &mut conn, path, role, &since, done).await;
        }
        match result {
            Ok(()) => {}
            // The other folders would fail or wait too, so the sync ends here
            // and the account shows why.
            Err(e) if conn.lost() => return Err(e),
            Err(e) => {
                tracing::warn!(folder = %path, "mail sync: {e}");
                // Without its inbox the mailbox is not synced; the others are still read.
                if role == "inbox" {
                    inbox = Err(e);
                }
            }
        }
    }
    conn.logout().await;
    inbox
}

/// When a sync reads an email.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Read {
    /// With all the mail that was there before: not announced.
    First,
    /// As it arrives.
    New,
    /// After an earlier sync did not get it (see `missed`).
    Late,
    /// Asked for as older email (see `older`). Rules only sort and mute it: what
    /// they do to new email, such as delete it, is not meant for years of mail.
    Older,
}

impl Read {
    /// Whether an email of `date` is still news. One read late can be weeks
    /// old: too late to answer automatically or to announce.
    const fn is_news(self, date: i64, now: i64) -> bool {
        match self {
            Self::First | Self::New => true,
            Self::Late => date > now - DAY_MS,
            Self::Older => false,
        }
    }
}

/// An email as its server sent it.
pub(crate) struct Sent<'a> {
    /// What its ID here is made from.
    pub(crate) key: &'a str,
    /// Where it is on the server.
    pub(crate) remote: String,
    pub(crate) raw: &'a [u8],
    pub(crate) seen: bool,
    pub(crate) flagged: bool,
}

/// Keeps an email downloaded as older email.
pub(crate) fn keep_older(app: &AppHandle, account: &Account, role: &str, sent: Sent<'_>) -> Result<(), String> {
    keep(app, account, role, sent, Read::Older).map(|_| ())
}

/// Keeps an email a sync read. Returns it when it is to be announced.
pub(super) fn keep(
    app: &AppHandle,
    account: &Account,
    role: &str,
    sent: Sent<'_>,
    read: Read,
) -> Result<Option<Message>, String> {
    let Some(p) = parse::parse(sent.raw) else {
        // It would be the same the next time, so it is not asked for again.
        tracing::warn!(account = %account.id, "an email that is not in the email format was left out");
        return Ok(None);
    };
    // The server's copy of a draft kept here: the draft is shown, not the copy.
    if role == "drafts" && is_own_draft(app, &sent.remote, &p.message_id) {
        return Ok(None);
    }
    let (m, html) = message_from(account, role, sent.key, sent.remote, &p, sent.seen, sent.flagged);
    let news = read.is_news(m.date, now_ms());
    let (m, actions) = intake(app, account, m, &p, role, news);
    let saved = with_store(app, |s| s.put_message(&m, &html, &p.text, Some(sent.raw)))?;
    // A rule is about to take it out of the inbox, or to mark it as read.
    let handled = actions.iter().any(|a| matches!(a.as_str(), "archive" | "read" | "trash" | "spam"));
    if read != Read::Older {
        pending_actions(&account.id, &m.id, actions);
    }
    Ok((role == "inbox" && news && !handled && read != Read::First).then_some(saved))
}

/// Rules and automatic replies for an incoming message: the message to
/// store, and the server actions its rules ask for. Only `news` is answered.
pub(super) fn intake(
    app: &AppHandle,
    account: &Account,
    mut m: Message,
    p: &Parsed,
    role: &str,
    news: bool,
) -> (Box<Message>, Vec<String>) {
    let mut actions = Vec::new();
    // A public key the sender sent along (Autocrypt), kept for encrypting replies.
    if let Some(key) = &p.autocrypt
        && role != "sent"
        && !account.sends_from(&m.from.address)
    {
        crate::secure::remember_autocrypt(app, &m.from.address, key, m.date);
    }
    if role == "inbox" {
        if news {
            auto_reply(app, account, &m, p);
        }
        let rules: Vec<rules::Rule> =
            settings(app).get("mailRules").and_then(|r| serde_json::from_value(r.clone()).ok()).unwrap_or_default();
        let (acts, stack, mute) = rules::apply(&rules, &m);
        if let Some(st) = stack {
            m.stack = st;
        }
        m.muted |= mute;
        actions = acts;
    }
    (Box::new(m), actions)
}

/// What rules ask for, until the account's sync has read its mail: the
/// account, the message and the action. Accounts sync at the same time, and
/// each runs only its own.
pub(super) static PENDING: Mutex<Vec<(Id, Id, String)>> = Mutex::new(Vec::new());

pub(super) fn pending_actions(account: &Id, id: &Id, actions: Vec<String>) {
    if let Ok(mut p) = PENDING.lock() {
        p.extend(actions.into_iter().map(|a| (account.clone(), id.clone(), a)));
    }
}

pub(super) async fn run_pending(app: &AppHandle, account: &Id) {
    let list: Vec<(Id, Id, String)> =
        PENDING.lock().map(|mut p| p.extract_if(.., |(of, _, _)| of == account).collect()).unwrap_or_default();
    // A move gives an email another ID, which the rest of its actions need.
    let mut now: HashMap<Id, Id> = HashMap::new();
    for (_, id, act) in list {
        let id = now.get(&id).unwrap_or(&id).clone();
        match action(app, std::slice::from_ref(&id), &act).await {
            Ok(moved) => {
                for m in moved {
                    for id in now.values_mut().filter(|id| **id == m.was) {
                        id.clone_from(&m.id);
                    }
                    now.insert(m.was, m.id);
                }
            }
            Err(e) => tracing::warn!("rule {act}: {e}"),
        }
    }
}

/// While automatic replies are on for this IMAP mailbox, answers a person's
/// first email in the period (Gmail and Outlook answer on their servers).
pub(super) fn auto_reply(app: &AppHandle, account: &Account, m: &Message, p: &Parsed) {
    if account.kind != AccountKind::Imap
        || p.list
        || account.sends_from(&m.from.address)
        || m.stack != timestack_core::mail::Stack::People
    {
        return;
    }
    let s = settings(app);
    let Some(ooo) = s.get("ooo").filter(|o| o.get("on").and_then(serde_json::Value::as_bool) == Some(true)) else { return };
    let today = jiff::ZonedDateTime::now().date().to_string();
    let field = |k: &str| ooo.get(k).and_then(|v| v.as_str()).unwrap_or_default().to_owned();
    let (from, to, text) = (field("from"), field("to"), field("msg"));
    if (!from.is_empty() && today < from) || (!to.is_empty() && today > to) {
        return;
    }
    if ooo.get("mbs").and_then(|b| b.get(account.id.as_str())).and_then(serde_json::Value::as_bool) == Some(false) {
        return;
    }
    let key = format!("ooo:{}:{}:{from}", account.id, m.from.address);
    if with_store(app, |st| st.meta(&key)).ok().flatten().is_some() {
        return;
    }
    let draft = DraftIn {
        account: account.id.clone(),
        from: my_address(account, m),
        from_name: name_of(app, &account.id),
        to: m.from.address.clone(),
        cc: String::new(),
        subject: format!("Automatic reply: {}", m.subject),
        html: format!("<p>{}</p>", text.replace('&', "&amp;").replace('<', "&lt;").replace('\n', "<br>")),
        in_reply_to: m.message_id.clone(),
        send_at: None,
        files: Vec::new(),
        calendar: None,
        encrypt: false,
        sign: false,
        follow_up: None,
        replaces: None,
    };
    if queue(app, &draft).is_ok() {
        let _ = with_store(app, |st| st.set_meta(&key, Some("1")));
    }
}

/// How a web request for an email went, and how many have failed in a row.
pub(super) fn answered<T>(result: &Result<T, MailError>, failed: &mut u32) -> Asked {
    match result {
        Ok(_) | Err(MailError::Gone) => {
            *failed = 0;
            Asked::Done
        }
        Err(e) => {
            *failed += 1;
            tracing::warn!("mail sync: an email was not sent: {e}");
            Asked::Failed
        }
    }
}

/// When the read and star flags of each message were last changed here
/// (`touch`), so a sync that read the server's flags before that does not put
/// the old ones back. Kept in memory for ten minutes.
#[derive(Default)]
pub(super) struct Touched(HashMap<String, i64>);

impl Touched {
    const KEEP_MS: i64 = 10 * 60_000;

    fn touch<'a>(&mut self, ids: impl IntoIterator<Item = &'a str>, at: i64) {
        self.0.retain(|_, t| at - *t < Self::KEEP_MS);
        self.0.extend(ids.into_iter().map(|id| (id.to_owned(), at)));
    }

    /// Whether the message was changed here at or after `at`.
    fn since(&self, id: &str, at: i64) -> bool {
        self.0.get(id).is_some_and(|t| *t >= at)
    }
}

pub(super) static TOUCHED: std::sync::LazyLock<Mutex<Touched>> = std::sync::LazyLock::new(|| Mutex::new(Touched::default()));

pub(super) fn touch(ids: &[Id]) {
    if let Ok(mut t) = TOUCHED.lock() {
        t.touch(ids.iter().map(Id::as_str), now_ms());
    }
}

pub(super) fn touched_since(id: &Id, at: i64) -> bool {
    TOUCHED.lock().is_ok_and(|t| t.since(id.as_str(), at))
}

/// The emails being moved on their server now. They have left their old
/// place there but still have it here, so a sync must not take them for gone.
pub(super) static MOVING: Mutex<Vec<Id>> = Mutex::new(Vec::new());

pub(super) fn moving(id: &Id) -> bool {
    MOVING.lock().is_ok_and(|m| m.contains(id))
}

/// Keeps an email in [`MOVING`] until it is dropped.
pub(super) struct Moving(Id);

impl Moving {
    pub(super) fn start(id: &Id) -> Self {
        if let Ok(mut m) = MOVING.lock() {
            m.push(id.clone());
        }
        Self(id.clone())
    }
}

impl Drop for Moving {
    fn drop(&mut self) {
        if let Ok(mut m) = MOVING.lock()
            && let Some(at) = m.iter().position(|id| *id == self.0)
        {
            m.swap_remove(at);
        }
    }
}

/// A folder that a sync reads.
pub(super) struct Reading<'a> {
    path: &'a str,
    role: &'a str,
    /// Where the emails its server did not send are kept.
    missed: String,
    /// It is being read for the first time.
    filling: bool,
    /// How many emails can still be asked for one at a time.
    one_by_one: usize,
}

/// Which of a folder's emails are not kept here. One kept in another folder was moved,
/// and its UID can have gone to another email since.
pub(crate) fn uids_not_here(
    s: &Store,
    account: &Account,
    path: &str,
    role: &str,
    uids: &[u32],
) -> timestack_store::Result<Vec<u32>> {
    let mut out = Vec::new();
    for uid in uids {
        let m = s.message(&local_id(account, &format!("{path}/{uid}")))?;
        if !m.is_some_and(|m| m.folder == role && m.remote == format!("{path}\n{uid}")) {
            out.push(*uid);
        }
    }
    Ok(out)
}

/// The newest UID syncs have read of a folder; `None` when they never did. Later ones
/// are for the next sync to read.
///
/// # Errors
/// While a sync still has to read the folder for the first time, or again after it was
/// rebuilt on the server.
pub(crate) fn read_up_to(app: &AppHandle, account: &Account, path: &str, validity: u32) -> Result<Option<u32>, String> {
    let (filling, stored) =
        with_store(app, |s| Ok((s.meta(&filling_key(account, path))?.is_some(), s.meta(&place_key(account, path))?)))?;
    if filling || !same_uids(stored.as_deref(), validity) {
        return Err(format!("{path} has not finished syncing yet."));
    }
    Ok(stored.as_deref().and_then(place_of).map(|(_, last)| last))
}

/// Set from the start of a folder's first read (or its read after it was
/// rebuilt) until all of it is read.
pub(super) fn filling_key(account: &Account, path: &str) -> String {
    format!("imap-first:{}:{path}", account.id)
}

/// Leaves out the older emails of a folder that has very many; those now in another
/// folder stay.
pub(super) fn newest_only(mine: &mut Vec<(Place, u32, bool)>) {
    let mut uids: Vec<u32> = mine.iter().filter(|(_, _, here)| *here).map(|(_, uid, _)| *uid).collect();
    uids.sort_unstable_by(|a, b| b.cmp(a));
    if let Some(oldest) = uids.get(NEW_FLAGS - 1).copied() {
        mine.retain(|(_, uid, here)| !here || *uid >= oldest);
    }
}

impl Reading<'_> {
    fn not_here(&self, s: &Store, account: &Account, uids: &[u32]) -> timestack_store::Result<Vec<u32>> {
        uids_not_here(s, account, self.path, self.role, uids)
    }

    /// Reads a batch of emails. Those the server does not send are kept as missed, and
    /// the sync goes on without them.
    async fn batch(
        &mut self,
        app: &AppHandle,
        account: &Account,
        conn: &mut Conn,
        uids: &[u32],
        read: Read,
        done: &mut Progress,
    ) -> Result<(), String> {
        let want = with_store(app, |s| self.not_here(s, account, uids))?;
        let mut alone: HashSet<u32> = want.iter().copied().collect();
        let got = match conn.fetch(&want).await {
            Ok(got) => got,
            Err(e) if conn.lost() => return Err(e.to_string()),
            Err(e) => {
                tracing::warn!(folder = %self.path, emails = want.len(), "mail sync: not sent: {e}");
                let mut got = Vec::new();
                if want.len() > 1 {
                    // One that cannot be read can fail all of them, so each is asked for alone.
                    alone = want.iter().copied().take(self.one_by_one).collect();
                    self.one_by_one -= alone.len();
                    for uid in want.iter().filter(|uid| alone.contains(uid)) {
                        match conn.fetch(&[*uid]).await {
                            Ok(one) => got.extend(one),
                            Err(e) if conn.lost() => return Err(e.to_string()),
                            Err(e) => tracing::warn!(folder = %self.path, uid, "mail sync: not sent: {e}"),
                        }
                    }
                }
                got
            }
        };
        let mut left: HashSet<u32> = want.iter().copied().collect();
        for f in &got {
            // A server can also tell of other emails, or send only flags.
            let Some(raw) = f.raw.as_deref().filter(|raw| !raw.is_empty()) else { continue };
            if !left.remove(&f.uid) {
                continue;
            }
            let key = format!("{}/{}", self.path, f.uid);
            let remote = format!("{}\n{}", self.path, f.uid);
            let sent = Sent { key: &key, remote, raw, seen: f.seen, flagged: f.flagged };
            let read = if self.filling { Read::First } else { read };
            done.fresh.extend(keep(app, account, self.role, sent, read)?);
            done.changed += 1;
        }
        let asked: Vec<(String, Asked)> = uids
            .iter()
            .map(|uid| {
                let how = match (left.contains(uid), alone.contains(uid)) {
                    (false, _) => Asked::Done,
                    (true, true) => Asked::Failed,
                    (true, false) => Asked::NotYet,
                };
                (uid.to_string(), how)
            })
            .collect();
        missed::keep(app, &self.missed, asked.iter().map(|(uid, how)| (uid.as_str(), *how)))
    }

    /// Reads again what earlier syncs did not get: `late`, and, once, what versions before
    /// 1.1.0-beta.9 went past. A refusal here does not fail the folder's sync.
    async fn late(
        &mut self,
        app: &AppHandle,
        account: &Account,
        conn: &mut Conn,
        mut late: Vec<u32>,
        check: Option<(&str, u32)>,
        done: &mut Progress,
    ) -> Result<(), String> {
        let checked_key = format!("imap-checked:{}:{}", account.id, self.path);
        if with_store(app, |s| s.meta(&checked_key))?.is_none() {
            let all = match check {
                Some((since, _)) => conn.uids_since(since).await,
                None => Ok(Vec::new()),
            };
            match all {
                Ok(mut all) => {
                    // Those after the place are not skipped: the next sync reads them.
                    all.retain(|uid| check.is_some_and(|(_, last)| *uid <= last));
                    let skipped = with_store(app, |s| self.not_here(s, account, &all))?;
                    let ids: Vec<String> = skipped.iter().map(u32::to_string).collect();
                    missed::keep(app, &self.missed, ids.iter().map(|id| (id.as_str(), Asked::NotYet)))?;
                    with_store(app, |s| s.set_meta(&checked_key, Some("1")))?;
                    late.extend(skipped);
                }
                Err(e) if conn.lost() => return Err(e.to_string()),
                Err(e) => tracing::warn!(folder = %self.path, "mail sync: looking for skipped emails: {e}"),
            }
        }
        late.sort_unstable();
        late.dedup();
        let there = match conn.still_there(&late).await {
            Ok(there) => there,
            Err(e) if conn.lost() => return Err(e.to_string()),
            Err(e) => {
                tracing::warn!(folder = %self.path, "mail sync: looking for missed emails: {e}");
                return Ok(());
            }
        };
        let gone: Vec<String> = late.iter().filter(|uid| !there.contains(uid)).map(u32::to_string).collect();
        missed::keep(app, &self.missed, gone.iter().map(|id| (id.as_str(), Asked::Done)))?;
        for chunk in there.chunks(20) {
            self.batch(app, account, conn, chunk, Read::Late, done).await?;
        }
        Ok(())
    }
}

/// Where the emails an IMAP folder's server did not send are kept.
pub(crate) fn missed_key(account: &Account, path: &str) -> String {
    format!("imap-missed:{}:{path}", account.id)
}

/// Reads what is new, changed and gone in a folder, and the emails that
/// earlier syncs did not get. Its place is kept after each batch, so a sync
/// that ends early goes on from there.
pub(super) async fn sync_folder(
    app: &AppHandle,
    account: &Account,
    conn: &mut Conn,
    path: &str,
    role: &str,
    since: &str,
    done: &mut Progress,
) -> Result<(), String> {
    let key = place_key(account, path);
    // Until all of it is read, its mail is not new, so it is not announced,
    // and only recent mail is asked for.
    let filling_key = filling_key(account, path);
    let validity = conn.select(path).await.map_err(|e| e.to_string())?;
    let (stored, unfinished) = with_store(app, |s| Ok((s.meta(&key)?, s.meta(&filling_key)?.is_some())))?;
    let rebuilt = !same_uids(stored.as_deref(), validity);
    let stored = stored.as_deref().and_then(place_of);
    let filling = unfinished || rebuilt || stored.is_none();
    if filling && !unfinished {
        with_store(app, |s| s.set_meta(&filling_key, Some("1")))?;
    }
    if rebuilt {
        // The folder was rebuilt on the server: read it again.
        done.changed += with_store(app, |s| {
            // Mail kept only on this PC (imports, drafts) has no place on the server and stays.
            let places: Vec<_> = s.message_places(&account.id, role)?.into_iter().filter(|p| !p.remote.is_empty()).collect();
            for p in &places {
                s.delete_message(&p.id)?;
            }
            // Their UIDs now name other emails.
            s.set_meta(&missed_key(account, path), None)?;
            // Only recent mail is read again here.
            crate::older::again(s, &account.id)?;
            Ok(places.len())
        })?;
    }
    let mut last = stored.filter(|_| !rebuilt).map_or(0, |(_, l)| l);
    let mut folder = Reading { path, role, missed: missed_key(account, path), filling, one_by_one: ONE_BY_ONE };
    let late: Vec<u32> = missed::due(app, &folder.missed)?.iter().filter_map(|uid| uid.parse().ok()).collect();
    // What was read before this sync is all there can be gaps in.
    let check = (last > 0).then_some((since, last));
    let uids = conn.new_uids(last, since, filling).await.map_err(|e| e.to_string())?;
    for chunk in uids.chunks(20) {
        folder.batch(app, account, conn, chunk, Read::New, done).await?;
        last = chunk.iter().copied().fold(last, u32::max);
        with_store(app, |s| s.set_meta(&key, Some(&format!("{validity}|{last}"))))?;
    }
    with_store(app, |s| {
        if uids.is_empty() && stored != Some((validity, last)) {
            s.set_meta(&key, Some(&format!("{validity}|{last}")))?;
        }
        if filling { s.set_meta(&filling_key, None) } else { Ok(()) }
    })?;
    folder.late(app, account, conn, late, check, done).await?;
    // Flags and removals for what is kept here.
    let places = with_store(app, |s| s.message_places(&account.id, role))?;
    let mut mine: Vec<(Place, u32, bool)> = places
        .into_iter()
        .filter_map(|p| {
            let (folder, uid) = p.remote.split_once('\n')?;
            let (uid, here) = (uid.parse().ok()?, folder == path);
            Some((p, uid, here))
        })
        .collect();
    let all = mine.len();
    let flags_key = format!("imap-flags:{}:{path}", account.id);
    let looked = with_store(app, |s| s.meta(&flags_key))?.and_then(|at| at.parse::<i64>().ok());
    let began = now_ms();
    if looked.is_some_and(|at| (began - OLD_FLAGS_MS..=began).contains(&at)) {
        newest_only(&mut mine);
    }
    let every = mine.len() == all;
    // Flag changes and removals count as changes too, so the window
    // refreshes when mail is read or moved on another device.
    if let Some(min) = mine.iter().filter(|(_, _, here)| *here).map(|(_, u, _)| *u).min() {
        // Flags read now are older than a star or read mark you set from here on.
        let read_at = now_ms();
        let now: HashMap<u32, imap::Fetched> =
            conn.flags_from(min).await.map_err(|e| e.to_string())?.into_iter().map(|f| (f.uid, f)).collect();
        done.changed += with_store(app, |s| {
            let mut n = 0;
            for (p, uid, here) in &mine {
                match (here, now.get(uid)) {
                    (false, _) | (true, None) if moving(&p.id) => {}
                    (false, _) | (true, None) => {
                        s.delete_message(&p.id)?;
                        n += 1;
                    }
                    // The flags are the server's: nothing to read or write, as for nearly all mail.
                    (true, Some(f)) if p.unread != f.seen && p.starred == f.flagged => {}
                    // Changed here while these flags were on their way: the server has the new ones already.
                    (true, Some(_)) if touched_since(&p.id, read_at) => {}
                    (true, Some(f)) => {
                        n += s.change_messages(std::slice::from_ref(&p.id), |m| {
                            m.unread = !f.seen;
                            m.starred = f.flagged;
                        })?;
                    }
                }
            }
            Ok(n)
        })?;
    }
    if every && all > NEW_FLAGS {
        with_store(app, |s| s.set_meta(&flags_key, Some(&began.to_string())))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use timestack_core::Id;
    use timestack_mail::MailError;
    use timestack_store::Place;

    use super::{Asked, DAY_MS, Moving, NEW_FLAGS, Read, Touched, answered, moving, newest_only};

    #[test]
    fn only_the_newest_emails_of_a_large_folder_are_looked_at_each_time() {
        let place = |uid: u32, here| {
            (Place { id: Id::from_string(uid.to_string()), remote: String::new(), unread: false, starred: false }, uid, here)
        };
        let count = u32::try_from(NEW_FLAGS).unwrap();
        let mut few: Vec<_> = (1..=count).map(|uid| place(uid, true)).collect();
        newest_only(&mut few);
        assert_eq!(few.len(), NEW_FLAGS, "all of a smaller folder");
        let mut many: Vec<_> = (1..=count + 5).map(|uid| place(uid, true)).chain([place(1, false)]).collect();
        newest_only(&mut many);
        assert_eq!(many.len(), NEW_FLAGS + 1, "the newest, and one that is now in another folder");
        assert!(many.iter().all(|(_, uid, here)| !here || *uid > 5), "not the oldest");
    }

    #[test]
    fn older_email_is_never_news() {
        assert!(!Read::Older.is_news(10 * DAY_MS, 10 * DAY_MS), "not even from today");
    }

    #[test]
    fn an_email_read_late_is_news_for_a_day() {
        let now = 10 * DAY_MS;
        for read in [Read::First, Read::New] {
            assert!(read.is_news(0, now), "its age does not matter ({read:?})");
        }
        assert!(Read::Late.is_news(now - DAY_MS + 1, now), "read a little late");
        assert!(!Read::Late.is_news(now - DAY_MS, now), "too old to announce or answer");
    }

    #[test]
    fn only_an_email_that_is_gone_is_not_asked_for_again() {
        let mut failed = 0;
        for e in [MailError::Token, MailError::Api("the server answered 429".into())] {
            assert_eq!(answered::<()>(&Err(e), &mut failed), Asked::Failed, "busy or refused");
        }
        assert_eq!(failed, 2, "failures in a row");
        assert_eq!(answered::<()>(&Err(MailError::Gone), &mut failed), Asked::Done, "gone from the server");
        assert_eq!(failed, 0, "which is an answer");
    }

    #[test]
    fn an_email_is_being_moved_until_every_move_of_it_ends() {
        let id = Id::from_string("being-moved");
        let first = Moving::start(&id);
        let second = Moving::start(&id);
        drop(first);
        assert!(moving(&id), "the second move is still on its way");
        drop(second);
        assert!(!moving(&id), "both have ended");
    }

    #[test]
    fn a_change_here_wins_over_older_server_flags() {
        let mut t = Touched::default();
        t.touch(["m1", "m4"], 1_000);
        assert!(t.since("m4", 1_000), "each email of a batch");
        assert!(t.since("m1", 900), "flags read before the change are older");
        assert!(t.since("m1", 1_000), "read at the same moment");
        assert!(!t.since("m1", 1_001), "flags read after the change are current");
        assert!(!t.since("m2", 0), "another message");
        t.touch(["m3"], 1_000 + Touched::KEEP_MS);
        assert!(!t.since("m1", 0), "forgotten after ten minutes");
    }
}
