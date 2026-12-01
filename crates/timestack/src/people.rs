//! The address book in the app: people, suggestions while typing an
//! address, vCard files, and follow-up reminders for email sent.
//!
//! Feature doc: docs/features/38-contacts.md, docs/features/39-follow-ups.md

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use timestack_core::contact::{self, Person};
use timestack_core::followup::{self, FollowState, FollowUp};
use timestack_core::{Id, now_ms};

use crate::sync::with_store;

/// Writes a text file to Downloads (or the temporary folder); returns its path.
pub fn to_downloads(name: &str, text: &str) -> Result<std::path::PathBuf, String> {
    let dir = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(|h| std::path::PathBuf::from(h).join("Downloads"))
        .filter(|d| d.is_dir())
        .unwrap_or_else(std::env::temp_dir);
    // One plain file name: no folder separators or other characters Windows treats specially.
    let safe: String = name.chars().map(|c| if c.is_alphanumeric() || " @._-".contains(c) { c } else { '_' }).collect();
    let path = dir.join(safe.trim_start_matches(['.', ' ']));
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    Ok(path)
}

/// Saves a person after checking what they hold; a new one gets an ID.
pub fn save(app: &AppHandle, mut p: Person) -> Result<Person, String> {
    if p.id.as_str().is_empty() {
        p.id = Id::generate().map_err(|e| e.to_string())?;
    }
    if !p.key.trim().is_empty() {
        timestack_mail::pgp::public_key(&p.key).map_err(|e| e.to_string())?;
    }
    let p = p.checked().map_err(|e| e.to_string())?;
    with_store(app, |s| s.put_person(&p))
}

/// Reads a vCard file's people: someone with an address already in the
/// address book is filled in rather than added twice. Returns how many were
/// added and how many updated.
pub fn import(app: &AppHandle, text: &str) -> Result<(usize, usize), String> {
    let found = contact::read_vcards(text);
    if found.is_empty() {
        return Err("No contacts were found in the file.".to_owned());
    }
    let mut people = with_store(app, |s| s.people())?;
    let (mut added, mut updated) = (0, 0);
    for mut p in found {
        // A key from a file is kept only when it holds.
        if !p.key.is_empty() && timestack_mail::pgp::public_key(&p.key).is_err() {
            p.key.clear();
        }
        if let Some(old) = people.iter_mut().find(|o| p.emails.iter().any(|e| o.has_address(e))) {
            let mut merged = old.clone();
            for e in p.emails {
                if !merged.has_address(&e) {
                    merged.emails.push(e);
                }
            }
            for t in p.phones {
                if !merged.phones.contains(&t) {
                    merged.phones.push(t);
                }
            }
            let fill = |a: &mut String, b: String| {
                if a.is_empty() {
                    *a = b;
                }
            };
            fill(&mut merged.company, p.company);
            fill(&mut merged.title, p.title);
            fill(&mut merged.address, p.address);
            fill(&mut merged.notes, p.notes);
            fill(&mut merged.key, p.key);
            merged.birthday = merged.birthday.or(p.birthday);
            let Ok(merged) = merged.checked() else { continue };
            *old = with_store(app, |s| s.put_person(&merged))?;
            updated += 1;
        } else {
            p.id = Id::generate().map_err(|e| e.to_string())?;
            people.push(with_store(app, |s| s.put_person(&p))?);
            added += 1;
        }
    }
    Ok((added, updated))
}

/// Writes everyone to a vCard file in Downloads; returns its path.
pub fn export(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    let people = with_store(app, |s| s.people())?;
    if people.is_empty() {
        return Err("There is no one in Contacts yet.".to_owned());
    }
    let today = jiff::ZonedDateTime::now().date();
    to_downloads(&format!("TimeStack contacts {today}.vcf"), &contact::write_vcards(&people))
}

/// A suggestion for an address field.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    /// The name.
    pub name: String,
    /// The address.
    pub address: String,
    /// The person in Contacts, when it is one.
    pub person: Option<Id>,
}

/// People for an address being typed: Contacts first (favorites first),
/// then people from mail, never your own addresses; at most `limit`.
pub fn suggest(app: &AppHandle, query: &str, limit: usize) -> Result<Vec<Suggestion>, String> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let (people, from_mail, accounts) = with_store(app, |s| Ok((s.people()?, s.mail_people(&q, limit * 3)?, s.accounts()?)))?;
    let mine = |a: &str| accounts.iter().any(|acc| acc.sends_from(a));
    let mut out: Vec<Suggestion> = Vec::new();
    for p in people.iter().filter(|p| p.matches(&q)) {
        for e in &p.emails {
            if out.len() < limit && !mine(e) {
                out.push(Suggestion { name: p.name.clone(), address: e.clone(), person: Some(p.id.clone()) });
            }
        }
    }
    for (name, address, _) in from_mail {
        if out.len() >= limit {
            break;
        }
        if mine(&address) || out.iter().any(|s| s.address == address) || !contact::is_address(&address) {
            continue;
        }
        out.push(Suggestion { name, address, person: None });
    }
    Ok(out)
}

// ------------------------------------------------------------ follow-ups

/// Starts watching an email for a reply.
pub fn follow(app: &AppHandle, f: &FollowUp) -> Result<(), String> {
    with_store(app, |s| s.put_follow_up(f))
}

/// The follow-ups to show: waiting and due ones, and those that got a reply
/// in the last week.
pub fn list(app: &AppHandle) -> Result<Vec<FollowUp>, String> {
    let week = now_ms() - 7 * 86_400_000;
    Ok(with_store(app, |s| s.follow_ups())?
        .into_iter()
        .filter(|f| f.open() || (f.state == FollowState::Replied && f.due >= week))
        .collect())
}

/// Puts a follow-up away (Done), or stops it when its email was not sent.
pub fn done(app: &AppHandle, id: &str) -> Result<(), String> {
    with_store(app, |s| {
        if let Some(mut f) = s.follow_ups()?.into_iter().find(|f| f.id.as_str() == id) {
            f.state = FollowState::Done;
            s.put_follow_up(&f)?;
        }
        Ok(())
    })
}

/// When the follow-ups were last checked, Unix milliseconds.
static LAST_CHECK: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

/// Moves follow-ups on: a reply closes one, and one whose time is up is
/// notified once. Runs with the reminders, at most once a minute.
pub fn check(app: &AppHandle, quiet: bool) {
    let now = now_ms();
    if now - LAST_CHECK.load(std::sync::atomic::Ordering::Relaxed) < 55_000 {
        return;
    }
    LAST_CHECK.store(now, std::sync::atomic::Ordering::Relaxed);
    let Ok(open) = with_store(app, |s| s.follow_ups()).map(|all| all.into_iter().filter(FollowUp::open).collect::<Vec<_>>())
    else {
        return;
    };
    let mut changed = false;
    for mut f in open {
        let replied = with_store(app, |s| s.has_reply(&f.account, &f.message_id, f.sent)).unwrap_or(false);
        let next = f.next_state(now, replied);
        // In the Do not disturb hours it waits until they end.
        let notify = !quiet && next == FollowState::Due && !f.notified;
        if next == f.state && !notify {
            continue;
        }
        f.state = next;
        if notify {
            f.notified = true;
            let to = f.to.first().cloned().unwrap_or_default();
            let notice = crate::notices::Notice {
                event: timestack_core::sounds::Event::FollowUp,
                title: "No reply yet",
                line: &format!("{} · to {to}", f.subject),
                open: "timestack://followups",
                actions: &[],
            };
            crate::notices::show(app, &notice);
        }
        if with_store(app, |s| s.put_follow_up(&f)).is_ok() {
            changed = true;
        }
    }
    if changed {
        let _ = app.emit("data-changed", ());
    }
}

/// A follow-up for an email just queued, when one was asked for (`days` > 0).
#[must_use]
pub fn follow_up_for(id: &str, account: &Id, message_id: &str, subject: &str, to: &[String], days: u16) -> Option<FollowUp> {
    (days > 0).then(|| {
        let now = now_ms();
        FollowUp {
            id: Id::from_string(id),
            account: account.clone(),
            message_id: message_id.to_owned(),
            subject: subject.chars().take(300).collect(),
            to: to.to_vec(),
            sent: now,
            due: followup::due_after(now, days),
            state: FollowState::Waiting,
            notified: false,
        }
    })
}
