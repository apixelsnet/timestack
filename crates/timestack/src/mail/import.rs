//! Importing email from files and Thunderbird (feature 29).
//!
//! Feature doc: docs/features/29-storage-backup-and-import.md

use super::*;

pub(super) fn fnv(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3))
}

/// Adds raw messages (from .eml or mbox files) to a mailbox's Archive, on
/// this PC only. Returns how many were added and how many were there already.
pub fn import_raw(app: &AppHandle, account: &Id, raws: Vec<Vec<u8>>) -> Result<(usize, usize), String> {
    let account = with_store(app, |s| s.accounts())?
        .into_iter()
        .find(|a| &a.id == account)
        .ok_or_else(|| "Choose a mailbox to import into.".to_owned())?;
    let (mut added, mut skipped) = (0, 0);
    for raw in raws {
        let Some(p) = parse::parse(&raw) else { continue };
        let key =
            format!("import/{}", if p.message_id.is_empty() { format!("{:016x}", fnv(&raw)) } else { p.message_id.clone() });
        let id = Id::from_string(item_id(&CalendarId::new(account.id.as_str()), &key));
        if with_store(app, |s| s.message(&id))?.is_some() {
            skipped += 1;
            continue;
        }
        let (m, html) = message_from(&account, "archive", &key, String::new(), &p, true, false);
        with_store(app, |s| s.put_message(&m, &html, &p.text, Some(&raw)))?;
        added += 1;
    }
    Ok((added, skipped))
}

/// Splits an .eml (one message) or mbox file (many) into messages.
pub fn messages_in(name: &str, data: Vec<u8>) -> Vec<Vec<u8>> {
    if name.to_ascii_lowercase().ends_with(".eml") || !data.starts_with(b"From ") {
        vec![data]
    } else {
        timestack_mail::import::split_mbox(&data)
    }
}

/// A Thunderbird profile: its IMAP accounts and Local Folders.
#[derive(Clone, Debug, Serialize)]
pub struct TbProfile {
    /// The profile folder's name.
    pub name: String,
    /// IMAP accounts to add.
    pub accounts: Vec<timestack_mail::import::TbAccount>,
    /// Local Folders mbox files: name, path, size.
    pub folders: Vec<(String, String, u64)>,
}

/// Thunderbird profiles on this PC (`%APPDATA%\Thunderbird\Profiles`).
pub fn thunderbird() -> Vec<TbProfile> {
    let root = std::env::var_os("TIMESTACK_THUNDERBIRD_DIR")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("APPDATA").map(|a| std::path::PathBuf::from(a).join("Thunderbird").join("Profiles")));
    let Some(root) = root else { return Vec::new() };
    let mut out = Vec::new();
    for dir in std::fs::read_dir(&root).into_iter().flatten().flatten().filter(|e| e.path().is_dir()) {
        let prefs = std::fs::read_to_string(dir.path().join("prefs.js")).unwrap_or_default();
        let local = dir.path().join("Mail").join("Local Folders");
        let folders = std::fs::read_dir(&local)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().is_file() && e.path().extension().is_none())
            .filter_map(|e| {
                let len = e.metadata().ok()?.len();
                (len > 0).then(|| (e.file_name().to_string_lossy().into_owned(), e.path().display().to_string(), len))
            })
            .collect();
        out.push(TbProfile {
            name: dir.file_name().to_string_lossy().into_owned(),
            accounts: timestack_mail::import::thunderbird_accounts(&prefs),
            folders,
        });
    }
    out
}
