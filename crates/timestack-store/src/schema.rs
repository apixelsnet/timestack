//! Numbered migrations, tracked with SQLite's `user_version`.
//!
//! Feature doc: docs/features/01-foundation.md

use rusqlite::Connection;

use crate::{Result, StoreError};

/// Migrations in order; index + 1 is the schema version they lead to.
pub(crate) const MIGRATIONS: &[&str] = &[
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
    r"
CREATE TABLE messages(
  id TEXT PRIMARY KEY,
  account TEXT NOT NULL,
  folder TEXT NOT NULL,
  date INTEGER NOT NULL,
  thread TEXT NOT NULL DEFAULT '',
  unread INTEGER NOT NULL DEFAULT 0,
  starred INTEGER NOT NULL DEFAULT 0,
  pinned INTEGER NOT NULL DEFAULT 0,
  muted INTEGER NOT NULL DEFAULT 0,
  stack TEXT NOT NULL DEFAULT 'people',
  screened INTEGER NOT NULL DEFAULT 0,
  snoozed INTEGER,
  has_files INTEGER NOT NULL DEFAULT 0,
  needs_reply INTEGER NOT NULL DEFAULT 0,
  subject TEXT NOT NULL DEFAULT '',
  people TEXT NOT NULL DEFAULT '',
  body_text TEXT NOT NULL DEFAULT '',
  body_html TEXT NOT NULL DEFAULT '',
  raw BLOB,
  data TEXT NOT NULL
);
CREATE INDEX messages_by_folder ON messages(folder, date DESC);
CREATE INDEX messages_by_account ON messages(account, folder, date DESC);
CREATE INDEX messages_by_thread ON messages(thread);
CREATE VIRTUAL TABLE messages_fts USING fts5(subject, people, body_text, content='messages', content_rowid='rowid', tokenize='unicode61 remove_diacritics 2');
CREATE TRIGGER messages_ai AFTER INSERT ON messages BEGIN
  INSERT INTO messages_fts(rowid,subject,people,body_text) VALUES(new.rowid,new.subject,new.people,new.body_text);
END;
CREATE TRIGGER messages_ad AFTER DELETE ON messages BEGIN
  INSERT INTO messages_fts(messages_fts,rowid,subject,people,body_text) VALUES('delete',old.rowid,old.subject,old.people,old.body_text);
END;
CREATE TRIGGER messages_au AFTER UPDATE OF subject, people, body_text ON messages BEGIN
  INSERT INTO messages_fts(messages_fts,rowid,subject,people,body_text) VALUES('delete',old.rowid,old.subject,old.people,old.body_text);
  INSERT INTO messages_fts(rowid,subject,people,body_text) VALUES(new.rowid,new.subject,new.people,new.body_text);
END;
CREATE TABLE outbox(
  id TEXT PRIMARY KEY,
  account TEXT NOT NULL,
  send_at INTEGER NOT NULL,
  raw BLOB NOT NULL,
  sender TEXT NOT NULL,
  recipients TEXT NOT NULL,
  draft TEXT NOT NULL
);
CREATE TABLE senders(
  address TEXT PRIMARY KEY,
  verdict TEXT NOT NULL CHECK(verdict IN ('allow','block')),
  at INTEGER NOT NULL
);
",
    // Search text is copied again only when it changes, not on every write
    // (a soft delete or a sync that rewrites a row left it the same). Mail
    // lists read pinned-first pages straight from an index, unread counts
    // read only unread rows, and a day range of items starts from the end
    // of the range rather than from the oldest item. A sync reads one
    // calendar's items through an index instead of the whole table.
    r"
DROP TRIGGER items_au;
CREATE TRIGGER items_au AFTER UPDATE OF title, notes, location ON items BEGIN
  INSERT INTO items_fts(items_fts,rowid,title,notes,location) VALUES('delete',old.rowid,old.title,old.notes,old.location);
  INSERT INTO items_fts(rowid,title,notes,location) VALUES(new.rowid,new.title,new.notes,new.location);
END;
CREATE INDEX items_by_end ON items(COALESCE(end_date, date)) WHERE deleted=0 AND recurring=0;
CREATE INDEX items_by_calendar ON items(calendar) WHERE deleted=0;
DROP INDEX messages_by_folder;
CREATE INDEX messages_list ON messages(folder, pinned, date);
CREATE INDEX messages_unread ON messages(account, folder, stack, screened, muted, snoozed) WHERE unread=1;
",
    // The same email delivered more than once (one Message-ID, several copies in one
    // mailbox) is listed once: the Message-ID gets its own indexed column, filled from
    // each message's data.
    r"
ALTER TABLE messages ADD COLUMN message_id TEXT NOT NULL DEFAULT '';
UPDATE messages SET message_id = COALESCE(json_extract(data, '$.messageId'), '');
CREATE INDEX messages_by_mid ON messages(account, message_id) WHERE message_id<>'';
",
    // Large emails no longer slow every list. SQLite reads a row's columns in order, so a
    // list reading `data` (and the copy check reading `message_id`) read through the raw
    // email and its attachments first. The table is rebuilt with the small columns first
    // and the bodies and raw form last; row IDs stay, so the search index stays valid.
    // The copy check and the unread counts read only their indexes. The emails are copied
    // in batches after this, with progress (`copy_mail`), then `MAIL_SWAP` runs, all in
    // this migration's one transaction.
    r"
CREATE TABLE messages_new(
  id TEXT PRIMARY KEY,
  account TEXT NOT NULL,
  folder TEXT NOT NULL,
  date INTEGER NOT NULL,
  thread TEXT NOT NULL DEFAULT '',
  unread INTEGER NOT NULL DEFAULT 0,
  starred INTEGER NOT NULL DEFAULT 0,
  pinned INTEGER NOT NULL DEFAULT 0,
  muted INTEGER NOT NULL DEFAULT 0,
  stack TEXT NOT NULL DEFAULT 'people',
  screened INTEGER NOT NULL DEFAULT 0,
  snoozed INTEGER,
  has_files INTEGER NOT NULL DEFAULT 0,
  needs_reply INTEGER NOT NULL DEFAULT 0,
  message_id TEXT NOT NULL DEFAULT '',
  subject TEXT NOT NULL DEFAULT '',
  people TEXT NOT NULL DEFAULT '',
  data TEXT NOT NULL,
  body_text TEXT NOT NULL DEFAULT '',
  body_html TEXT NOT NULL DEFAULT '',
  raw BLOB
);
",
    // Removing old bodies (after every round of syncs) and the Starred and Files lists
    // read only the rows they are about, instead of the whole mail table.
    r"
CREATE INDEX messages_prune ON messages(date) WHERE raw IS NOT NULL AND pinned=0;
CREATE INDEX messages_starred ON messages(pinned, date) WHERE starred=1;
CREATE INDEX messages_files ON messages(pinned, date) WHERE has_files=1;
",
];

/// The migration that rebuilds the mail table. The file is compacted after it, since
/// the old table's pages are left free (a file of twice the size otherwise).
pub(crate) const MAIL_REBUILD: usize = 5;

/// Emails copied per step of the rebuild: a progress report after each.
const MAIL_BATCH: i64 = 100;

/// After the copy: the new table takes the old one's place, with its indexes and the
/// search triggers.
const MAIL_SWAP: &str = r"
DROP TABLE messages;
ALTER TABLE messages_new RENAME TO messages;
CREATE INDEX messages_by_account ON messages(account, folder, date DESC);
CREATE INDEX messages_by_thread ON messages(thread);
CREATE INDEX messages_list ON messages(folder, pinned, date);
CREATE INDEX messages_unread ON messages(account, folder, stack, screened, muted, snoozed, message_id, id) WHERE unread=1;
CREATE INDEX messages_by_mid ON messages(account, message_id, folder, id) WHERE message_id<>'';
CREATE TRIGGER messages_ai AFTER INSERT ON messages BEGIN
  INSERT INTO messages_fts(rowid,subject,people,body_text) VALUES(new.rowid,new.subject,new.people,new.body_text);
END;
CREATE TRIGGER messages_ad AFTER DELETE ON messages BEGIN
  INSERT INTO messages_fts(messages_fts,rowid,subject,people,body_text) VALUES('delete',old.rowid,old.subject,old.people,old.body_text);
END;
CREATE TRIGGER messages_au AFTER UPDATE OF subject, people, body_text ON messages BEGIN
  INSERT INTO messages_fts(messages_fts,rowid,subject,people,body_text) VALUES('delete',old.rowid,old.subject,old.people,old.body_text);
  INSERT INTO messages_fts(rowid,subject,people,body_text) VALUES(new.rowid,new.subject,new.people,new.body_text);
END;
";

/// What a long schema upgrade is doing, for an indicator while the database opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Upgrade {
    /// Copying the emails into the rearranged mail table: `done` of `total`.
    Mail {
        /// Emails copied so far.
        done: u64,
        /// Emails to copy.
        total: u64,
    },
    /// Building the new table's indexes, after the copy.
    Indexing,
    /// Compacting the file after the rebuild.
    Compacting,
}

/// Copies every email into `messages_new` in row ID order, a batch at a time, keeping
/// row IDs, and reports after each batch.
fn copy_mail(tx: &rusqlite::Transaction<'_>, watch: &mut dyn FnMut(Upgrade)) -> Result<()> {
    let total: i64 = tx.query_row("SELECT count(*) FROM messages", [], |r| r.get(0))?;
    let total = u64::try_from(total).unwrap_or(0);
    let mut copy = tx.prepare(
        "INSERT INTO messages_new(rowid,id,account,folder,date,thread,unread,starred,pinned,muted,stack,screened,snoozed,has_files,needs_reply,message_id,subject,people,data,body_text,body_html,raw)
         SELECT rowid,id,account,folder,date,thread,unread,starred,pinned,muted,stack,screened,snoozed,has_files,needs_reply,message_id,subject,people,data,body_text,body_html,raw
         FROM messages WHERE rowid>?1 ORDER BY rowid LIMIT ?2",
    )?;
    let (mut last, mut done) = (i64::MIN, 0u64);
    watch(Upgrade::Mail { done, total });
    loop {
        let n = copy.execute(rusqlite::params![last, MAIL_BATCH])?;
        if n == 0 {
            break;
        }
        done += u64::try_from(n).unwrap_or(0);
        last = tx.query_row("SELECT max(rowid) FROM messages_new", [], |r| r.get(0))?;
        watch(Upgrade::Mail { done: done.min(total), total });
    }
    Ok(())
}

/// Brings the schema up to date, telling `watch` how a long upgrade goes. Returns
/// whether the database was new.
pub(crate) fn migrate(conn: &mut Connection, watch: &mut dyn FnMut(Upgrade)) -> Result<bool> {
    let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    let latest = i64::try_from(MIGRATIONS.len()).unwrap_or(i64::MAX);
    if version > latest {
        return Err(StoreError::TooNew(version));
    }
    let start = usize::try_from(version).unwrap_or(0);
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(start) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        if i == MAIL_REBUILD {
            copy_mail(&tx, watch)?;
            watch(Upgrade::Indexing);
            tx.execute_batch(MAIL_SWAP)?;
        }
        tx.pragma_update(None, "user_version", i64::try_from(i + 1).unwrap_or(i64::MAX))?;
        tx.commit()?;
    }
    if version > 0 && start <= MAIL_REBUILD {
        // Only space comes back; the data is whole without it, so a failure is no reason not to open.
        // The rebuild and the compaction went through the write-ahead log, which keeps its size
        // (twice the database) until it is truncated.
        watch(Upgrade::Compacting);
        let _ = conn.execute_batch("VACUUM");
        let _ = conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()));
    }
    Ok(version == 0)
}
