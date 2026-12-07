//! Folders of your own: IMAP folders, Gmail labels and Outlook folders. They
//! are listed with each sync, synced with the standard folders, shown in the
//! folder pane, and made, renamed and deleted from there.
//!
//! An email in one has `f:<place>` as its folder: the IMAP path, the Gmail
//! label ID or the Outlook folder ID.
//!
//! Feature doc: docs/features/16-mail-organizing.md

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};
use timestack_core::{Account, AccountKind, Id};
use timestack_mail::{gmail, graph, imap};

use crate::sync::with_store;

/// What starts the folder of an email in a folder of your own.
pub const OWN: &str = "f:";
/// The longest name a folder can get here.
const LONGEST: usize = 200;

/// A folder of your own, as the folder pane lists it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnFolder {
    /// The account it is in.
    pub account: Id,
    /// `f:` and its place on the server.
    pub id: String,
    /// Its name, without those of the folders it is in.
    pub name: String,
    /// The folder of your own it is in.
    pub parent: Option<String>,
    /// How many folders of your own it is in.
    pub depth: u8,
}

/// An account's own folders, kept with what separates their names (IMAP).
#[derive(Default, Serialize, Deserialize)]
struct Kept {
    folders: Vec<OwnFolder>,
    sep: Option<char>,
}

fn key(account: &Id) -> String {
    format!("own-folders:{account}")
}

fn kept(app: &AppHandle, account: &Id) -> Kept {
    with_store(app, |s| s.meta(&key(account))).ok().flatten().and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default()
}

fn keep(app: &AppHandle, account: &Id, folders: Vec<OwnFolder>, sep: Option<char>) -> Result<(), String> {
    let v = serde_json::to_string(&Kept { folders, sep }).map_err(|e| e.to_string())?;
    with_store(app, |s| s.set_meta(&key(account), Some(&v)))
}

/// The own folders of these accounts, as the last sync found them.
pub fn listed(app: &AppHandle, accounts: &[Id]) -> Vec<OwnFolder> {
    accounts.iter().flat_map(|a| kept(app, a).folders).collect()
}

/// Own folders by the names an `in:` search word takes, in lower case: each
/// folder's name and its path, such as `projects/office`.
pub fn named(app: &AppHandle, accounts: &[Id]) -> HashMap<String, Vec<String>> {
    names(&listed(app, accounts))
}

fn names(list: &[OwnFolder]) -> HashMap<String, Vec<String>> {
    let by_id: HashMap<&str, &OwnFolder> = list.iter().map(|f| (f.id.as_str(), f)).collect();
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    for f in list {
        let mut path = vec![f.name.to_lowercase()];
        let mut up = f.parent.as_deref();
        // Folders are at most a few levels deep; the bound keeps a bad list from looping.
        while let Some(p) = up.and_then(|id| by_id.get(id)).filter(|_| path.len() < 64) {
            path.push(p.name.to_lowercase());
            up = p.parent.as_deref();
        }
        path.reverse();
        for key in [f.name.to_lowercase(), path.join("/")] {
            let ids = out.entry(key).or_default();
            if !ids.contains(&f.id) {
                ids.push(f.id.clone());
            }
        }
    }
    out
}

/// Whether `folder` is one of the account's own folders.
pub fn is_listed(app: &AppHandle, account: &Id, folder: &str) -> bool {
    kept(app, account).folders.iter().any(|f| f.id == folder)
}

/// Folders named by path, such as `Projects/2026`: `(place, path)` pairs,
/// in the order of a tree, each with the folder it is in when that one is
/// listed too.
fn nested(account: &Id, mut places: Vec<(String, String)>, sep: Option<char>, name: impl Fn(&str) -> String) -> Vec<OwnFolder> {
    let parts = |path: &str| -> Vec<String> {
        match sep {
            Some(c) => path.split(c).map(str::to_lowercase).collect(),
            None => vec![path.to_lowercase()],
        }
    };
    places.sort_by_cached_key(|(_, path)| parts(path));
    let mut seen: HashMap<String, (String, u8)> = HashMap::new();
    let mut out = Vec::new();
    for (place, path) in places {
        let (above, last) = match sep.and_then(|c| path.rsplit_once(c)) {
            Some((above, last)) => (Some(above), last),
            None => (None, path.as_str()),
        };
        let parent = above.and_then(|a| seen.get(a)).cloned();
        let depth = parent.as_ref().map_or(0, |(_, d)| d.saturating_add(1));
        let id = format!("{OWN}{place}");
        out.push(OwnFolder { account: account.clone(), id: id.clone(), name: name(last), parent: parent.map(|p| p.0), depth });
        seen.insert(path, (id, depth));
    }
    out
}

/// Keeps an IMAP account's own folders from its folder list: those that are
/// none of the standard ones.
pub fn keep_imap(app: &AppHandle, account: &Account, all: &[imap::Folder], standard: &[&str]) -> Result<(), String> {
    let sep = all.iter().find_map(|f| f.sep);
    let own = all.iter().filter(|f| !standard.contains(&f.role.as_str())).map(|f| (f.path.clone(), f.path.clone())).collect();
    keep(app, &account.id, nested(&account.id, own, sep, imap::decode_name), sep)
}

/// Lists and keeps a Gmail account's own labels.
pub async fn keep_gmail(app: &AppHandle, account: &Account, c: &gmail::Client) -> Result<(), String> {
    let labels = c.own_labels().await.map_err(|e| e.to_string())?;
    let own = labels.into_iter().map(|l| (l.id, l.name)).collect();
    keep(app, &account.id, nested(&account.id, own, Some('/'), str::to_owned), Some('/'))
}

/// What a sync of an Outlook account needs to tell its own folders: the IDs
/// of the well-known ones, found once.
#[derive(Default, Serialize, Deserialize)]
struct Known {
    known: Vec<String>,
    skip: Vec<String>,
}

/// Lists and keeps an Outlook account's own folders; returns their IDs.
pub async fn keep_graph(app: &AppHandle, account: &Account, c: &graph::Client) -> Result<Vec<String>, String> {
    let known_key = format!("graph-known:{}", account.id);
    let stored: Option<Known> = with_store(app, |s| s.meta(&known_key))?.and_then(|v| serde_json::from_str(&v).ok());
    let known = match stored {
        Some(k) => k,
        None => {
            let mut k = Known::default();
            for (wk, _) in graph::FOLDERS {
                k.known.extend(c.folder_id(wk).await.map_err(|e| e.to_string())?);
            }
            for wk in graph::NOT_MAIL {
                k.skip.extend(c.folder_id(wk).await.map_err(|e| e.to_string())?);
            }
            let v = serde_json::to_string(&k).map_err(|e| e.to_string())?;
            with_store(app, |s| s.set_meta(&known_key, Some(&v)))?;
            k
        }
    };
    let own = c.own_folders(&known.known, &known.skip).await.map_err(|e| e.to_string())?;
    let ids = own.iter().map(|o| o.folder.id.clone()).collect();
    let folders = own
        .into_iter()
        .map(|o| OwnFolder {
            account: account.id.clone(),
            id: format!("{OWN}{}", o.folder.id),
            name: o.folder.display_name,
            parent: o.parent.map(|p| format!("{OWN}{p}")),
            depth: o.depth,
        })
        .collect();
    keep(app, &account.id, folders, None)?;
    Ok(ids)
}

/// A name a folder can have: not empty, on one line, not too long, and
/// without what separates folders on its server.
fn checked(name: &str, sep: Option<char>) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Type a name for the folder.".to_owned());
    }
    if name.chars().count() > LONGEST {
        return Err(format!("A folder name can have up to {LONGEST} characters."));
    }
    if name.contains(['\r', '\n', '\0']) {
        return Err("A folder name has to be on one line.".to_owned());
    }
    if let Some(c) = sep.filter(|&c| name.contains(c)) {
        return Err(format!("A folder name on this server cannot have “{c}” in it."));
    }
    Ok(name.to_owned())
}

fn find(app: &AppHandle, account: &Id, id: &str) -> Result<(OwnFolder, Kept), String> {
    let k = kept(app, account);
    let f = k.folders.iter().find(|f| f.id == id).cloned().ok_or_else(|| "That folder is no longer here.".to_owned())?;
    Ok((f, k))
}

/// The folder and every folder in it.
fn with_inner(k: &Kept, id: &str) -> Vec<OwnFolder> {
    let mut out: Vec<OwnFolder> = k.folders.iter().filter(|f| f.id == id).cloned().collect();
    let mut i = 0;
    while i < out.len() {
        let above = out[i].id.clone();
        out.extend(k.folders.iter().filter(|f| f.parent.as_deref() == Some(above.as_str())).cloned());
        i += 1;
    }
    out
}

fn place(id: &str) -> &str {
    id.strip_prefix(OWN).unwrap_or(id)
}

/// Lists an account's own folders again, after a change made here.
async fn relist(app: &AppHandle, account: &Account, conn: Option<&mut imap::Conn>) -> Result<(), String> {
    match account.kind {
        AccountKind::Google => {
            let token = crate::providers::access_token(app, account).await?;
            let c = gmail::Client::with_http(crate::net::mail(app), &token, &crate::providers::mail_base(account.kind));
            keep_gmail(app, account, &c).await
        }
        AccountKind::Microsoft => {
            let token = crate::providers::access_token(app, account).await?;
            let c = graph::Client::with_http(crate::net::mail(app), &token, &crate::providers::mail_base(account.kind));
            keep_graph(app, account, &c).await.map(|_| ())
        }
        _ => {
            let Some(conn) = conn else { return Ok(()) };
            let all = conn.folders().await.map_err(|e| e.to_string())?;
            crate::mail::keep_folder_list(app, account, &all)
        }
    }
}

/// Makes a folder, at the top of the account's own folders or in `parent`.
pub async fn create(app: &AppHandle, account: &Account, name: &str, parent: Option<&str>) -> Result<(), String> {
    let k = kept(app, &account.id);
    let above = match parent {
        Some(p) => Some(find(app, &account.id, p)?.0),
        None => None,
    };
    match account.kind {
        AccountKind::Google => {
            let name = checked(name, None)?;
            let full = match &above {
                // A label in another is named after it.
                Some(a) => format!("{}/{name}", gmail_name(&k, a)),
                None => name,
            };
            let token = crate::providers::access_token(app, account).await?;
            let c = gmail::Client::with_http(crate::net::mail(app), &token, &crate::providers::mail_base(account.kind));
            c.create_label(&full).await.map_err(|e| e.to_string())?;
            keep_gmail(app, account, &c).await?;
        }
        AccountKind::Microsoft => {
            let name = checked(name, None)?;
            let token = crate::providers::access_token(app, account).await?;
            let c = graph::Client::with_http(crate::net::mail(app), &token, &crate::providers::mail_base(account.kind));
            c.create_folder(above.as_ref().map(|a| place(&a.id)), &name).await.map_err(|e| e.to_string())?;
            keep_graph(app, account, &c).await?;
        }
        _ => {
            let name = imap::encode_name(&checked(name, k.sep)?);
            let path = match (&above, k.sep) {
                (Some(a), Some(sep)) => format!("{}{sep}{name}", place(&a.id)),
                (Some(_), None) => return Err("This server does not keep folders in other folders.".to_owned()),
                (None, _) => name,
            };
            let mut conn = crate::mail::connect(app, account).await?;
            conn.create(&path).await.map_err(|e| e.to_string())?;
            relist(app, account, Some(&mut conn)).await?;
            conn.logout().await;
        }
    }
    changed(app, account);
    Ok(())
}

/// A Gmail label's whole name: those of the labels it is in, then its own.
fn gmail_name(k: &Kept, f: &OwnFolder) -> String {
    let mut names = vec![f.name.clone()];
    let mut above = f.parent.clone();
    while let Some(p) = above {
        match k.folders.iter().find(|x| x.id == p) {
            Some(x) => {
                names.push(x.name.clone());
                above = x.parent.clone();
            }
            None => break,
        }
    }
    names.reverse();
    names.join("/")
}

/// Renames a folder. The folders in it keep their place in it.
pub async fn rename(app: &AppHandle, account: &Account, id: &str, name: &str) -> Result<(), String> {
    let (f, k) = find(app, &account.id, id)?;
    match account.kind {
        AccountKind::Google => {
            let name = checked(name, None)?;
            let old = gmail_name(&k, &f);
            let new = match old.rsplit_once('/') {
                Some((above, _)) => format!("{above}/{name}"),
                None => name,
            };
            let token = crate::providers::access_token(app, account).await?;
            let c = gmail::Client::with_http(crate::net::mail(app), &token, &crate::providers::mail_base(account.kind));
            // Gmail keeps labels in a label by their names, so theirs change too.
            for inner in with_inner(&k, id) {
                let whole = gmail_name(&k, &inner);
                let renamed = format!("{new}{}", &whole[old.len()..]);
                c.rename_label(place(&inner.id), &renamed).await.map_err(|e| e.to_string())?;
            }
            keep_gmail(app, account, &c).await?;
        }
        AccountKind::Microsoft => {
            let name = checked(name, None)?;
            let token = crate::providers::access_token(app, account).await?;
            let c = graph::Client::with_http(crate::net::mail(app), &token, &crate::providers::mail_base(account.kind));
            c.rename_folder(place(id), &name).await.map_err(|e| e.to_string())?;
            keep_graph(app, account, &c).await?;
        }
        _ => {
            let name = imap::encode_name(&checked(name, k.sep)?);
            let from = place(id).to_owned();
            let to = match k.sep.and_then(|c| from.rsplit_once(c).map(|(above, _)| (above, c))) {
                Some((above, sep)) => format!("{above}{sep}{name}"),
                None => name,
            };
            let mut conn = crate::mail::connect(app, account).await?;
            conn.rename(&from, &to).await.map_err(|e| e.to_string())?;
            // The emails have another place now: the next sync reads them there.
            forget_emails(app, account, &with_inner(&k, id))?;
            relist(app, account, Some(&mut conn)).await?;
            conn.logout().await;
        }
    }
    changed(app, account);
    Ok(())
}

/// Deletes a folder and the folders in it. On IMAP the server deletes their
/// emails; Outlook moves them to Deleted Items; Gmail keeps the emails,
/// without the labels.
pub async fn delete(app: &AppHandle, account: &Account, id: &str) -> Result<(), String> {
    let (_, k) = find(app, &account.id, id)?;
    let gone = with_inner(&k, id);
    match account.kind {
        AccountKind::Google => {
            let token = crate::providers::access_token(app, account).await?;
            let c = gmail::Client::with_http(crate::net::mail(app), &token, &crate::providers::mail_base(account.kind));
            for f in gone.iter().rev() {
                c.delete_label(place(&f.id)).await.map_err(|e| e.to_string())?;
            }
            // Out of the inbox and without the label, they are in Archive.
            with_store(app, |s| {
                for f in &gone {
                    let ids: Vec<Id> = s.message_places(&account.id, &f.id)?.into_iter().map(|p| p.id).collect();
                    s.change_messages(&ids, |m| "archive".clone_into(&mut m.folder))?;
                }
                Ok(())
            })?;
            keep_gmail(app, account, &c).await?;
        }
        AccountKind::Microsoft => {
            let token = crate::providers::access_token(app, account).await?;
            let c = graph::Client::with_http(crate::net::mail(app), &token, &crate::providers::mail_base(account.kind));
            c.delete_folder(place(id)).await.map_err(|e| e.to_string())?;
            // The next sync of Deleted Items reads them there.
            forget_emails(app, account, &gone)?;
            keep_graph(app, account, &c).await?;
        }
        _ => {
            let mut conn = crate::mail::connect(app, account).await?;
            // The folders in it first: a server keeps a folder that has others in it.
            for f in gone.iter().rev() {
                conn.delete(place(&f.id)).await.map_err(|e| e.to_string())?;
            }
            forget_emails(app, account, &gone)?;
            relist(app, account, Some(&mut conn)).await?;
            conn.logout().await;
        }
    }
    changed(app, account);
    Ok(())
}

/// Tells the window, and syncs the account: emails that have another place
/// now are read there.
fn changed(app: &AppHandle, account: &Account) {
    let _ = app.emit("data-changed", ());
    let (app, account) = (app.clone(), account.clone());
    tauri::async_runtime::spawn(async move {
        let _ = crate::sync::sync_account(&app, account).await;
    });
}

/// Removes the emails of these folders from this PC.
fn forget_emails(app: &AppHandle, account: &Account, folders: &[OwnFolder]) -> Result<(), String> {
    with_store(app, |s| {
        for f in folders {
            for p in s.message_places(&account.id, &f.id)? {
                s.delete_message(&p.id)?;
            }
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_in_folders() {
        let a = Id::from_string("a".to_owned());
        let places = ["Projects/2026", "Receipts", "Projects", "Projects/2026/Q1", "Projects B"]
            .map(|p| (p.to_owned(), p.to_owned()))
            .to_vec();
        let got = nested(&a, places, Some('/'), str::to_owned);
        let rows: Vec<(&str, &str, Option<&str>, u8)> =
            got.iter().map(|f| (f.id.as_str(), f.name.as_str(), f.parent.as_deref(), f.depth)).collect();
        assert_eq!(
            rows,
            [
                ("f:Projects", "Projects", None, 0),
                ("f:Projects/2026", "2026", Some("f:Projects"), 1),
                ("f:Projects/2026/Q1", "Q1", Some("f:Projects/2026"), 2),
                ("f:Projects B", "Projects B", None, 0),
                ("f:Receipts", "Receipts", None, 0),
            ],
            "a tree, each under the one it is in"
        );
        let lone = nested(&a, vec![("INBOX.Work".to_owned(), "INBOX.Work".to_owned())], Some('.'), str::to_owned);
        assert_eq!((lone[0].name.as_str(), lone[0].parent.as_deref(), lone[0].depth), ("Work", None, 0), "in a standard folder");
        let k = Kept { folders: got, sep: Some('/') };
        let inner: Vec<String> = with_inner(&k, "f:Projects").into_iter().map(|f| f.id).collect();
        assert_eq!(inner, ["f:Projects", "f:Projects/2026", "f:Projects/2026/Q1"], "a folder and those in it");
        assert_eq!(gmail_name(&k, &k.folders[2]), "Projects/2026/Q1", "a label's whole name");
    }

    #[test]
    fn folders_by_name_and_path() {
        let f = |id: &str, name: &str, parent: Option<&str>| OwnFolder {
            account: Id::from_string("A"),
            id: id.into(),
            name: name.into(),
            parent: parent.map(Into::into),
            depth: u8::from(parent.is_some()),
        };
        let list = [f("f:P", "Projects", None), f("f:P/O", "Office", Some("f:P")), f("f:O", "Office", None)];
        let n = names(&list);
        assert_eq!(n["projects/office"], ["f:P/O"], "by path");
        assert_eq!(n["office"], ["f:P/O", "f:O"], "a name two folders have");
        assert_eq!(n["projects"], ["f:P"]);
    }

    #[test]
    fn names_a_folder_can_have() {
        assert_eq!(checked("  Trips ", Some('/')).unwrap(), "Trips");
        assert!(checked("", None).is_err(), "empty");
        assert!(checked("a/b", Some('/')).is_err(), "the separator");
        assert!(checked("a\r\nb", None).is_err(), "a line break");
        assert!(checked(&"x".repeat(LONGEST + 1), None).is_err(), "too long");
    }
}
