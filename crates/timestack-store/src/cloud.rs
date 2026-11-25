//! Device sync on the store's side: which logged changes leave this PC, and
//! applying changes from other devices without logging them again (so they
//! never echo). The newest change wins (last writer, by time).
//!
//! Feature doc: docs/features/32-accounts-and-devices.md

use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use timestack_core::{CalendarId, Id, Item};

use crate::{Result, Store};

/// One change as devices exchange it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shared {
    /// `item`, `space`, `space-order`, `habit`, `countdown` or `settings`.
    pub entity: String,
    /// The record's ID.
    pub id: String,
    /// `put` or `delete`.
    pub op: String,
    /// The record (JSON) for `put`.
    pub data: Option<String>,
    /// When it changed (Unix ms).
    pub at: i64,
}

/// Records that sync between devices; everything else (accounts, provider
/// calendars and their events, mail) comes from its own provider.
const SHARED: [&str; 6] = ["item", "space", "space-order", "habit", "countdown", "settings"];

impl Store {
    /// This device's changes after `seq` that other devices get, and the
    /// last sequence number read.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn shared_since(&self, seq: i64, limit: u32) -> Result<(Vec<Shared>, i64)> {
        let mut stmt =
            self.conn.prepare_cached("SELECT seq,entity,id,op,at,data FROM change_log WHERE seq>?1 ORDER BY seq LIMIT ?2")?;
        let rows = stmt.query_map(params![seq, limit], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, Option<String>>(5)?,
            ))
        })?;
        let mut out = Vec::new();
        let mut last = seq;
        for row in rows {
            let (s, entity, id, op, at, data) = row?;
            last = s;
            if !SHARED.contains(&entity.as_str()) {
                continue;
            }
            // Events from providers sync from the provider itself.
            if entity == "item" && op == "put" {
                let own = data
                    .as_deref()
                    .and_then(|d| serde_json::from_str::<Item>(d).ok())
                    .is_some_and(|it| it.calendar.as_str() == CalendarId::LOCAL);
                if !own {
                    continue;
                }
            }
            if entity == "item" && op == "delete" {
                let own: Option<String> =
                    self.conn.query_row("SELECT calendar FROM items WHERE id=?1", [&id], |r| r.get(0)).optional()?;
                if own.is_some_and(|c| c != CalendarId::LOCAL) {
                    continue;
                }
            }
            out.push(Shared { entity, id, op, data, at });
        }
        Ok((out, last))
    }

    /// Applies a change from another device, unless this PC has a newer one.
    /// Not logged. Returns whether anything changed.
    ///
    /// # Errors
    /// When SQLite fails or the record cannot be read.
    pub fn apply_remote(&mut self, c: &Shared, device: &str) -> Result<bool> {
        match c.entity.as_str() {
            "item" => {
                let id = Id::from_string(c.id.clone());
                let local: Option<i64> =
                    self.conn.query_row("SELECT updated FROM items WHERE id=?1", [&c.id], |r| r.get(0)).optional()?;
                if local.is_some_and(|u| u > c.at) {
                    return Ok(false);
                }
                match (c.op.as_str(), &c.data) {
                    ("put", Some(d)) => {
                        let mut it: Item = serde_json::from_str(d)?;
                        if it.calendar.as_str() != CalendarId::LOCAL {
                            return Ok(false);
                        }
                        it.updated = c.at;
                        self.put_item_quiet(&it)?;
                    }
                    _ if local.is_some() => self.delete_item_quiet(&id)?,
                    _ => return Ok(false),
                }
                Ok(true)
            }
            "space" | "habit" | "countdown" => {
                let local: Option<i64> = self
                    .conn
                    .query_row("SELECT updated FROM records WHERE kind=?1 AND id=?2", params![c.entity, c.id], |r| r.get(0))
                    .optional()?;
                if local.is_some_and(|u| u > c.at) {
                    return Ok(false);
                }
                match (c.op.as_str(), &c.data) {
                    ("put", Some(d)) => {
                        let next: i64 = self.conn.query_row(
                            "SELECT COALESCE(MAX(position),-1)+1 FROM records WHERE kind=?1",
                            [&c.entity],
                            |r| r.get(0),
                        )?;
                        self.conn.execute(
                            "INSERT INTO records(kind,id,data,position,updated,device,deleted) VALUES(?1,?2,?3,?4,?5,?6,0)
                             ON CONFLICT(kind,id) DO UPDATE SET data=excluded.data, updated=excluded.updated, device=excluded.device, deleted=0",
                            params![c.entity, c.id, d, next, c.at, device],
                        )?;
                    }
                    _ => {
                        self.conn.execute(
                            "UPDATE records SET deleted=1, updated=?3, device=?4 WHERE kind=?1 AND id=?2",
                            params![c.entity, c.id, c.at, device],
                        )?;
                    }
                }
                Ok(true)
            }
            "space-order" => {
                let ids: Vec<String> = c.data.as_deref().map(serde_json::from_str).transpose()?.unwrap_or_default();
                for (i, id) in ids.iter().enumerate() {
                    self.conn.execute(
                        "UPDATE records SET position=?3 WHERE kind=?1 AND id=?2",
                        params!["space", id, i64::try_from(i).unwrap_or(0)],
                    )?;
                }
                Ok(true)
            }
            "settings" => {
                let local: Option<i64> = self
                    .conn
                    .query_row("SELECT value FROM meta WHERE key='settings-at'", [], |r| r.get::<_, String>(0))
                    .optional()?
                    .and_then(|v| v.parse().ok());
                if local.is_some_and(|u| u > c.at) {
                    return Ok(false);
                }
                match &c.data {
                    Some(d) if c.op == "put" => {
                        self.conn.execute("INSERT INTO meta(key,value) VALUES('settings',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value", [d])?;
                    }
                    _ => {
                        self.conn.execute("DELETE FROM meta WHERE key='settings'", [])?;
                    }
                }
                self.conn.execute(
                    "INSERT INTO meta(key,value) VALUES('settings-at',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
                    [c.at.to_string()],
                )?;
                Ok(true)
            }
            _ => Ok(false),
        }
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;
    use timestack_core::{Countdown, SpaceId};

    use super::*;

    #[test]
    fn two_devices_share_own_records_only() {
        let mut a = Store::open_in_memory().unwrap();
        let mut b = Store::open_in_memory().unwrap();
        let mut task = Item::new(Id::generate().unwrap(), "Renew passport", CalendarId::local(), date(2026, 11, 27));
        task.kind = timestack_core::ItemKind::Task;
        let task = a.put_item(&task).unwrap();
        let google = Item::new(Id::generate().unwrap(), "From Google", CalendarId::new("acct:cal"), date(2026, 11, 27));
        a.put_item(&google).unwrap();
        a.put_countdown(&Countdown {
            id: Id::generate().unwrap(),
            title: "Tokyo".into(),
            date: date(2026, 12, 3),
            space: SpaceId::new("life"),
        })
        .unwrap();
        a.put_settings(&serde_json::json!({ "focusMin": 50 })).unwrap();

        let (out, last) = a.shared_since(0, 1000).unwrap();
        assert!(last > 0, "read to the end");
        assert!(out.iter().all(|c| c.data.as_deref().is_none_or(|d| !d.contains("From Google"))), "provider events stay");
        for c in &out {
            b.apply_remote(c, "pc-a").unwrap();
        }
        assert_eq!(b.open_tasks().unwrap().iter().filter(|t| t.title == "Renew passport").count(), 1, "the task arrived");
        assert_eq!(b.countdowns().unwrap().len(), 1, "the countdown arrived");
        assert_eq!(b.settings().unwrap().get("focusMin").and_then(serde_json::Value::as_u64), Some(50), "settings arrived");
        let (echo, _) = b.shared_since(0, 1000).unwrap();
        assert!(echo.iter().all(|c| c.id != task.id.as_str()), "applied changes are not sent back");

        let mut older = out.iter().find(|c| c.id == task.id.as_str()).unwrap().clone();
        older.at -= 1_000_000;
        older.data = older.data.map(|d| d.replace("Renew passport", "Old title"));
        assert!(!b.apply_remote(&older, "pc-a").unwrap(), "an older change loses");
        let del = Shared { entity: "item".into(), id: task.id.to_string(), op: "delete".into(), data: None, at: i64::MAX / 2 };
        assert!(b.apply_remote(&del, "pc-a").unwrap(), "a newer delete wins");
        assert!(b.open_tasks().unwrap().iter().all(|t| t.title != "Renew passport"), "deleted");
    }
}
