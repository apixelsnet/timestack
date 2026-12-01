//! Encrypted backups of what only this PC has: settings, spaces, TimeStack's
//! own calendars and items, habits, countdowns and focus sessions. Calendars and mail from
//! accounts come back from the accounts themselves.
//!
//! A backup file is `TSBK`, a format byte, a 16-byte salt and a 24-byte
//! nonce, then the JSON sealed with XChaCha20-Poly1305 under a key derived
//! from the password with Argon2id. The header is authenticated too.
//!
//! Feature doc: docs/features/29-storage-backup-and-import.md

use argon2::Argon2;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use timestack_core::{Calendar, CalendarId, Countdown, FocusSession, Habit, Item, Person, Space};

use crate::{Result, Store, StoreError, read_all};

const MAGIC: &[u8; 4] = b"TSBK";
const FORMAT: u8 = 1;
const HEADER: usize = 4 + 1 + 16 + 24;

/// Everything a backup holds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Backup {
    /// When it was made (Unix ms).
    pub made: i64,
    /// The device that made it.
    pub device: String,
    /// The window's settings.
    pub settings: serde_json::Value,
    /// Spaces, in order.
    pub spaces: Vec<Space>,
    /// TimeStack's own calendars.
    pub calendars: Vec<Calendar>,
    /// Habits.
    pub habits: Vec<Habit>,
    /// Countdowns.
    pub countdowns: Vec<Countdown>,
    /// TimeStack's own events and tasks (repeating ones once, as the series).
    pub items: Vec<Item>,
    /// Focus sessions; backups made before they were kept have none.
    #[serde(default)]
    pub focus: Vec<FocusSession>,
    /// Contacts (docs/features/38-contacts.md); backups made before them have none.
    #[serde(default)]
    pub people: Vec<Person>,
}

impl Backup {
    /// Whether nothing in it was made by the person: only settings, spaces
    /// and TimeStack's own calendar, which every new copy has.
    #[must_use]
    pub fn is_blank(&self) -> bool {
        self.items.is_empty()
            && self.habits.is_empty()
            && self.countdowns.is_empty()
            && self.focus.is_empty()
            && self.people.is_empty()
    }
}

/// What a restore brought back.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Restored {
    /// Spaces.
    pub spaces: usize,
    /// Events and tasks.
    pub items: usize,
    /// Habits, countdowns and focus sessions.
    pub others: usize,
}

fn key(password: &str, salt: &[u8]) -> Result<[u8; 32]> {
    let mut out = [0u8; 32];
    Argon2::default().hash_password_into(password.as_bytes(), salt, &mut out).map_err(|e| StoreError::Backup(e.to_string()))?;
    Ok(out)
}

/// Seals `plain` with `password`.
///
/// # Errors
/// When there is no random source.
pub fn seal(plain: &[u8], password: &str) -> Result<Vec<u8>> {
    let mut salt = [0u8; 16];
    let mut nonce = [0u8; 24];
    getrandom::fill(&mut salt)?;
    getrandom::fill(&mut nonce)?;
    let mut out = Vec::with_capacity(HEADER + plain.len() + 16);
    out.extend_from_slice(MAGIC);
    out.push(FORMAT);
    out.extend_from_slice(&salt);
    out.extend_from_slice(&nonce);
    let cipher = XChaCha20Poly1305::new(&key(password, &salt)?.into());
    let sealed = cipher
        .encrypt(XNonce::from_slice(&nonce), Payload { msg: plain, aad: &out[..HEADER] })
        .map_err(|_| StoreError::Backup("The backup could not be sealed.".to_owned()))?;
    out.extend_from_slice(&sealed);
    Ok(out)
}

/// Opens a sealed backup.
///
/// # Errors
/// [`StoreError::Backup`] for a wrong password, a changed file, or a file
/// that is not a TimeStack backup.
pub fn open(sealed: &[u8], password: &str) -> Result<Vec<u8>> {
    if sealed.len() < HEADER + 16 || &sealed[..4] != MAGIC {
        return Err(StoreError::Backup("This file is not a TimeStack backup.".to_owned()));
    }
    if sealed[4] != FORMAT {
        return Err(StoreError::Backup("This backup is from a newer TimeStack.".to_owned()));
    }
    let (header, body) = sealed.split_at(HEADER);
    let cipher = XChaCha20Poly1305::new(&key(password, &header[5..21])?.into());
    cipher
        .decrypt(XNonce::from_slice(&header[21..HEADER]), Payload { msg: body, aad: header })
        .map_err(|_| StoreError::Backup("The password is wrong, or the backup was changed.".to_owned()))
}

impl Store {
    /// TimeStack's own items, repeating ones once (the series), not deleted.
    ///
    /// # Errors
    /// When SQLite fails or a record cannot be read.
    pub fn own_items(&self) -> Result<Vec<Item>> {
        let mut stmt = self.conn.prepare_cached("SELECT data FROM items WHERE deleted=0 AND calendar=?1 ORDER BY date")?;
        let rows = stmt.query_map(params![CalendarId::LOCAL], |r| r.get::<_, String>(0))?;
        read_all(rows)
    }

    /// Everything a backup holds, now.
    ///
    /// # Errors
    /// When SQLite fails or a record cannot be read.
    pub fn backup(&self, made: i64) -> Result<Backup> {
        Ok(Backup {
            made,
            device: self.device().to_owned(),
            settings: self.settings()?,
            spaces: self.spaces()?,
            calendars: self.calendars()?.into_iter().filter(|c| c.id.as_str() == CalendarId::LOCAL).collect(),
            habits: self.habits()?,
            countdowns: self.countdowns()?,
            items: self.own_items()?,
            focus: self.focus_sessions()?,
            people: self.people()?,
        })
    }

    /// Puts a backup's records in place, over the ones with the same IDs.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn restore(&mut self, b: &Backup) -> Result<Restored> {
        self.put_settings(&b.settings)?;
        for s in &b.spaces {
            self.put_space(s)?;
        }
        self.reorder_spaces(&b.spaces.iter().map(|s| s.id.clone()).collect::<Vec<_>>())?;
        for c in &b.calendars {
            self.put_calendar(c)?;
        }
        for h in &b.habits {
            self.put_habit(h)?;
        }
        for c in &b.countdowns {
            self.put_countdown(c)?;
        }
        for it in &b.items {
            self.put_item(it)?;
        }
        for f in &b.focus {
            self.put_focus(f)?;
        }
        for p in &b.people {
            self.put_person(p)?;
        }
        Ok(Restored {
            spaces: b.spaces.len(),
            items: b.items.len(),
            others: b.habits.len() + b.countdowns.len() + b.focus.len() + b.people.len(),
        })
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;
    use timestack_core::Id;

    use super::*;

    #[test]
    fn seals_restores_and_refuses() {
        let mut s = Store::open_in_memory().unwrap();
        s.put_settings(&serde_json::json!({ "theme": "dark", "focusMin": 50 })).unwrap();
        assert!(s.backup(1).unwrap().is_blank(), "a new copy has only settings and what every copy has");
        let mut it = Item::new(Id::generate().unwrap(), "Pottery class", CalendarId::local(), date(2026, 11, 26));
        it.repeat = Some("FREQ=WEEKLY".to_owned());
        s.put_item(&it).unwrap();
        s.put_person(&Person {
            id: Id::generate().unwrap(),
            name: "Sam Lee".into(),
            emails: vec!["sam@example.com".into()],
            birthday: timestack_core::Birthday::parse("1990-11-27"),
            ..Person::default()
        })
        .unwrap();
        let mut other = Item::new(Id::generate().unwrap(), "From Google", CalendarId::new("acct:cal"), date(2026, 11, 26));
        other.start = Some(600);
        s.put_item(&other).unwrap();

        let b = s.backup(1).unwrap();
        assert_eq!(b.items.len(), 1, "only TimeStack's own items, the series once");
        assert!(!b.is_blank(), "an event and a contact");
        assert!(!Backup { items: Vec::new(), ..b.clone() }.is_blank(), "a contact is enough");
        let plain = serde_json::to_vec(&b).unwrap();
        let sealed = seal(&plain, "correct horse").unwrap();
        assert!(!sealed.windows(7).any(|w| w == b"Pottery"), "nothing readable in the file");

        assert!(matches!(open(&sealed, "wrong"), Err(StoreError::Backup(_))), "wrong password");
        let mut changed = sealed.clone();
        let last = changed.len() - 1;
        changed[last] ^= 1;
        assert!(open(&changed, "correct horse").is_err(), "a changed file");
        assert!(open(b"not a backup at all, really not", "x").is_err(), "not a backup");

        let back: Backup = serde_json::from_slice(&open(&sealed, "correct horse").unwrap()).unwrap();
        let mut fresh = Store::open_in_memory().unwrap();
        let r = fresh.restore(&back).unwrap();
        assert_eq!(r.items, 1, "restored");
        assert_eq!(fresh.settings().unwrap().get("focusMin").and_then(serde_json::Value::as_u64), Some(50), "settings");
        let week = fresh.items_between(date(2026, 11, 23), date(2026, 12, 6)).unwrap();
        assert_eq!(week.iter().filter(|i| i.title == "Pottery class").count(), 2, "the series repeats again");
        assert_eq!(fresh.spaces().unwrap().len(), s.spaces().unwrap().len(), "spaces");
        assert_eq!(fresh.people().unwrap().len(), 1, "contacts");
        assert!(week.iter().any(|i| i.title == "Sam Lee turns 36"), "the birthday is back on the calendar");
        assert!(
            fresh.calendars().unwrap().iter().any(|c| c.id.as_str() == crate::BIRTHDAYS && c.read_only),
            "the Birthdays calendar"
        );
    }
}
