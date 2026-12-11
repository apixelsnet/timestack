//! Gmail and Outlook mail sync over their web APIs.
//!
//! Feature doc: docs/features/14-mail-accounts-and-reading.md

use super::*;

/// Which of these server IDs are not kept here.
pub(crate) fn not_here(s: &Store, account: &Account, ids: &[String]) -> timestack_store::Result<Vec<String>> {
    let mut out = Vec::new();
    for id in ids {
        if s.message(&local_id(account, id))?.is_none() {
            out.push(id.clone());
        }
    }
    Ok(out)
}

/// Reads an email's labels again and keeps what they say.
pub(super) async fn relabel(
    app: &AppHandle,
    account: &Account,
    c: &gmail::Client,
    gid: &str,
) -> Result<Result<(), MailError>, String> {
    let (id, read_at) = (local_id(account, gid), now_ms());
    let g = match c.labels(gid).await {
        Ok(g) => g,
        Err(e) => return Ok(Err(e)),
    };
    with_store(app, |s| {
        // Changed here while its labels were on their way: that change comes with the next sync.
        if touched_since(&id, read_at) {
            return Ok(0);
        }
        s.change_messages(std::slice::from_ref(&id), |m| {
            m.folder = g.folder();
            m.unread = g.unread();
            m.starred = g.starred();
        })
    })?;
    Ok(Ok(()))
}

/// One sync of a Gmail mailbox: everything from the offline period the first
/// time, then the changes since the last history ID, and the emails that
/// earlier syncs did not get.
pub async fn sync_gmail(app: &AppHandle, account: &Account) -> Result<usize, String> {
    let token = crate::providers::access_token(app, account).await?;
    let c = gmail::Client::with_http(crate::net::mail(app), &token, &crate::providers::mail_base(account.kind));
    if let Err(e) = folders::keep_gmail(app, account, &c).await {
        tracing::warn!(account = %account.id, "mail sync: listing labels: {e}");
    }
    let key = format!("gmail:{}", account.id);
    let stored = with_store(app, |s| s.meta(&key))?;
    let changes = match &stored {
        Some(h) => c.history(h).await.map_err(|e| e.to_string())?,
        None => None,
    };
    let (ids, deleted, relabeled, next, first) = match changes {
        Some(ch) => (ch.added, ch.deleted, ch.relabeled, ch.history_id, false),
        None => {
            let (_, hid) = c.profile().await.map_err(|e| e.to_string())?;
            (
                c.list(&offline(app).synced().gmail(), 2000).await.map_err(|e| e.to_string())?,
                Vec::new(),
                Vec::new(),
                hid,
                stored.is_none(),
            )
        }
    };
    let missed_key = format!("gmail-missed:{}", account.id);
    let mut late = missed::due(app, &missed_key)?;
    // Once: versions before 1.1.0-beta.9 went past emails Gmail did not send.
    let checked_key = format!("gmail-checked:{}", account.id);
    if with_store(app, |s| s.meta(&checked_key))?.is_none() {
        let all = if first { Ok(Vec::new()) } else { c.list(&offline(app).synced().gmail(), 2000).await };
        match all {
            Ok(all) => {
                let skipped = with_store(app, |s| not_here(s, account, &all))?;
                missed::keep(app, &missed_key, skipped.iter().map(|id| (id.as_str(), Asked::NotYet)))?;
                with_store(app, |s| s.set_meta(&checked_key, Some("1")))?;
                late.extend(skipped);
            }
            Err(e) => tracing::warn!(account = %account.id, "mail sync: looking for skipped emails: {e}"),
        }
    }
    let mut seen: HashSet<&str> = HashSet::new();
    let mut asked: Vec<(&str, Asked)> = Vec::new();
    let (mut fresh, mut failed, mut read_late) = (Vec::new(), 0, 0);
    let when = if first { Read::First } else { Read::New };
    for (gid, read) in ids.iter().map(|id| (id, when)).chain(late.iter().map(|id| (id, Read::Late))) {
        if !seen.insert(gid) {
            continue;
        }
        if failed >= STOP_AFTER {
            asked.push((gid, Asked::NotYet));
            continue;
        }
        // Kept here already: its labels are what was not read.
        if read == Read::Late && with_store(app, |s| s.message(&local_id(account, gid)))?.is_some() {
            asked.push((gid, answered(&relabel(app, account, &c, gid).await?, &mut failed)));
            continue;
        }
        let got = c.get_raw(gid).await;
        asked.push((gid, answered(&got, &mut failed)));
        if let Ok((g, raw)) = got {
            let sent = Sent { key: gid, remote: gid.clone(), raw: &raw, seen: !g.unread(), flagged: g.starred() };
            fresh.extend(keep(app, account, &g.folder(), sent, read)?);
            read_late += usize::from(read == Read::Late);
        }
    }
    for gid in &deleted {
        with_store(app, |s| s.delete_message(&local_id(account, gid)))?;
    }
    for gid in &relabeled {
        let how =
            if failed >= STOP_AFTER { Asked::NotYet } else { answered(&relabel(app, account, &c, gid).await?, &mut failed) };
        // Done says nothing about the email itself, which can still be missing.
        if how != Asked::Done {
            asked.push((gid, how));
        }
    }
    missed::keep(app, &missed_key, asked)?;
    if !next.is_empty() {
        with_store(app, |s| s.set_meta(&key, Some(&next)))?;
    }
    notify_new(app, account, &fresh);
    run_pending(app, &account.id).await;
    Ok(ids.len() + deleted.len() + relabeled.len() + read_late)
}

/// One sync of an Outlook mailbox: each well-known folder through its delta
/// link, and the emails that earlier syncs did not get.
pub async fn sync_graph(app: &AppHandle, account: &Account) -> Result<usize, String> {
    let token = crate::providers::access_token(app, account).await?;
    let c = graph::Client::with_http(crate::net::mail(app), &token, &crate::providers::mail_base(account.kind));
    // What syncs read on their own (90 days), or the older email downloaded. The
    // link for the next sync tells only of changes to what the first round took in.
    let since = graph_since(app, account)?;
    let mut total = 0;
    let mut fresh = Vec::new();
    let own = folders::keep_graph(app, account, &c).await.unwrap_or_else(|e| {
        tracing::warn!(account = %account.id, "outlook mail: listing folders: {e}");
        Vec::new()
    });
    let standard = graph::FOLDERS.iter().map(|&(wk, role)| (wk.to_owned(), role.to_owned()));
    let places: Vec<(String, String)> = standard.chain(own.into_iter().map(|id| (id.clone(), format!("{OWN}{id}")))).collect();
    for (wk, role) in &places {
        let (wk, role) = (wk.as_str(), role.as_str());
        let key = format!("graphmail:{}:{wk}", account.id);
        // A download of older email leaves a link that also covers what it got (`older`).
        let next = graph_next_key(account, wk);
        let link = with_store(app, |s| {
            let adopted = s.meta(&next)?;
            if adopted.is_some() {
                s.set_meta(&next, None)?;
            }
            Ok(adopted.or(s.meta(&key)?))
        })?;
        let first = link.is_none();
        // Changes read from here on are older than what you change meanwhile. Those are left
        // alone, and the same changes are read again next time, so none is missed.
        let (read_at, mut again) = (now_ms(), false);
        let delta = match c.delta(wk, &since, link.as_deref()).await {
            Ok(d) => d,
            Err(e) if e.to_string() == "410" => c.delta(wk, &since, None).await.map_err(|e| e.to_string())?,
            Err(e) => {
                tracing::warn!(folder = wk, "outlook mail: {e}");
                continue;
            }
        };
        total += delta.changed.len() + delta.removed.len();
        let missed_key = format!("graphmail-missed:{}:{wk}", account.id);
        let mut late = missed::due(app, &missed_key)?;
        for oid in &delta.removed {
            let id = local_id(account, oid);
            with_store(app, |s| {
                // Being moved here: it gets its new ID as soon as Outlook has said it.
                if moving(&id) {
                    again = true;
                    return Ok(());
                }
                s.delete_message(&id)
            })?;
        }
        // Once: versions before 1.1.0-beta.9 went past emails Outlook did not send. The
        // link for the next sync stays the one above: only that one tells what was removed.
        let checked_key = format!("graphmail-checked:{}:{wk}", account.id);
        if with_store(app, |s| s.meta(&checked_key))?.is_none() {
            let all = if first { Ok(graph::Delta::default()) } else { c.delta(wk, &since, None).await };
            match all {
                Ok(all) => {
                    let all: Vec<String> = all.changed.into_iter().map(|m| m.id).collect();
                    let skipped = with_store(app, |s| not_here(s, account, &all))?;
                    missed::keep(app, &missed_key, skipped.iter().map(|id| (id.as_str(), Asked::NotYet)))?;
                    with_store(app, |s| s.set_meta(&checked_key, Some("1")))?;
                    late.extend(skipped);
                }
                Err(e) => tracing::warn!(folder = wk, "outlook mail: looking for skipped emails: {e}"),
            }
        }
        let mut seen: HashSet<&str> = HashSet::new();
        let mut asked: Vec<(&str, Asked)> = delta.removed.iter().map(|oid| (oid.as_str(), Asked::Done)).collect();
        let mut failed = 0;
        let when = if first { Read::First } else { Read::New };
        for ms in &delta.changed {
            seen.insert(&ms.id);
            let id = local_id(account, &ms.id);
            let known = with_store(app, |s| {
                if s.message(&id)?.is_none() {
                    return Ok(false);
                }
                if touched_since(&id, read_at) {
                    again = true;
                    return Ok(true);
                }
                s.change_messages(std::slice::from_ref(&id), |m| {
                    m.unread = !ms.is_read;
                    m.starred = ms.flagged();
                    role.clone_into(&mut m.folder);
                })?;
                Ok(true)
            })?;
            if known {
                asked.push((&ms.id, Asked::Done));
                continue;
            }
            if failed >= STOP_AFTER {
                asked.push((&ms.id, Asked::NotYet));
                continue;
            }
            let got = c.mime(&ms.id).await;
            asked.push((&ms.id, answered(&got, &mut failed)));
            if let Ok(raw) = got {
                let sent = Sent { key: &ms.id, remote: ms.id.clone(), raw: &raw, seen: ms.is_read, flagged: ms.flagged() };
                fresh.extend(keep(app, account, role, sent, when)?);
            }
        }
        for oid in &late {
            if failed >= STOP_AFTER {
                break;
            }
            if !seen.insert(oid) {
                continue;
            }
            if with_store(app, |s| s.message(&local_id(account, oid)))?.is_some() {
                asked.push((oid, Asked::Done));
                continue;
            }
            // Its flags can have changed since the sync that did not get it.
            let got = match c.state(oid).await {
                Ok(state) => c.mime(oid).await.map(|raw| (state, raw)),
                Err(e) => Err(e),
            };
            asked.push((oid, answered(&got, &mut failed)));
            if let Ok((state, raw)) = got {
                let sent = Sent { key: oid, remote: oid.clone(), raw: &raw, seen: state.is_read, flagged: state.flagged() };
                fresh.extend(keep(app, account, role, sent, Read::Late)?);
                total += 1;
            }
        }
        missed::keep(app, &missed_key, asked)?;
        if !again {
            with_store(app, |s| s.set_meta(&key, Some(&delta.link)))?;
        }
    }
    notify_new(app, account, &fresh);
    run_pending(app, &account.id).await;
    Ok(total)
}

/// Where a download of older email leaves the link the next sync of an
/// Outlook folder goes on from: it also covers the older email.
pub(crate) fn graph_next_key(account: &Account, wk: &str) -> String {
    format!("graphmail-next:{}:{wk}", account.id)
}

/// How far back an Outlook sync reads when it has no link: what syncs read on
/// their own, or the older email downloaded for the mailbox once that is all
/// here.
pub(super) fn graph_since(app: &AppHandle, account: &Account) -> Result<String, String> {
    let (got, wanted) =
        with_store(app, |s| Ok((s.meta(&format!("older-got:{}", account.id))?, s.meta(&format!("older:{}", account.id))?)))?;
    let period = match got {
        Some(p) if wanted.is_none() => Period::named(Some(&p)).shorter(offline(app)),
        _ => offline(app).synced(),
    };
    Ok(period.graph())
}
