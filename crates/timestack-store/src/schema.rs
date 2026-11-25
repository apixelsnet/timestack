//! Numbered migrations, tracked with SQLite's `user_version`.
//!
//! Feature doc: docs/features/01-foundation.md

use rusqlite::Connection;

use crate::{Result, StoreError};

/// Migrations in order; index + 1 is the schema version they lead to.
const MIGRATIONS: &[&str] = &[
    r"
CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT NOT NULL);

CREATE TABLE records(
  kind TEXT NOT NULL,
  id TEXT NOT NULL,
  data TEXT NOT NULL,
  position INTEGER NOT NULL DEFAULT 0,
  updated INTEGER NOT NULL,
  device TEXT NOT NULL,
  deleted INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY(kind, id)
);

CREATE TABLE items(
  id TEXT PRIMARY KEY,
  date TEXT NOT NULL,
  end_date TEXT,
  start INTEGER,
  calendar TEXT NOT NULL,
  space TEXT,
  kind TEXT NOT NULL,
  title TEXT NOT NULL,
  notes TEXT NOT NULL DEFAULT '',
  location TEXT NOT NULL DEFAULT '',
  data TEXT NOT NULL,
  updated INTEGER NOT NULL,
  device TEXT NOT NULL,
  deleted INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX items_by_date ON items(date, end_date) WHERE deleted=0;
CREATE INDEX items_by_kind ON items(kind, date) WHERE deleted=0;

CREATE VIRTUAL TABLE items_fts USING fts5(title, notes, location, content='items', content_rowid='rowid', tokenize='unicode61 remove_diacritics 2');
CREATE TRIGGER items_ai AFTER INSERT ON items BEGIN
  INSERT INTO items_fts(rowid,title,notes,location) VALUES(new.rowid,new.title,new.notes,new.location);
END;
CREATE TRIGGER items_ad AFTER DELETE ON items BEGIN
  INSERT INTO items_fts(items_fts,rowid,title,notes,location) VALUES('delete',old.rowid,old.title,old.notes,old.location);
END;
CREATE TRIGGER items_au AFTER UPDATE ON items BEGIN
  INSERT INTO items_fts(items_fts,rowid,title,notes,location) VALUES('delete',old.rowid,old.title,old.notes,old.location);
  INSERT INTO items_fts(rowid,title,notes,location) VALUES(new.rowid,new.title,new.notes,new.location);
END;

CREATE TABLE change_log(
  seq INTEGER PRIMARY KEY AUTOINCREMENT,
  entity TEXT NOT NULL,
  id TEXT NOT NULL,
  op TEXT NOT NULL CHECK(op IN ('put','delete')),
  at INTEGER NOT NULL,
  device TEXT NOT NULL,
  data TEXT
);
",
    r"
ALTER TABLE items ADD COLUMN recurring INTEGER NOT NULL DEFAULT 0;
CREATE INDEX items_recurring ON items(recurring, date) WHERE deleted=0 AND recurring=1;
",
];

/// Brings the schema up to date. Returns whether the database was new.
pub(crate) fn migrate(conn: &mut Connection) -> Result<bool> {
    let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    let latest = i64::try_from(MIGRATIONS.len()).unwrap_or(i64::MAX);
    if version > latest {
        return Err(StoreError::TooNew(version));
    }
    let start = usize::try_from(version).unwrap_or(0);
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(start) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", i64::try_from(i + 1).unwrap_or(i64::MAX))?;
        tx.commit()?;
    }
    Ok(version == 0)
}
