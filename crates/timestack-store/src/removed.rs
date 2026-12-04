//! The email of removed accounts, and deleting it from this PC a little at a
//! time.
//!
//! An account counts as removed only when its own record says so. That it is
//! not among the accounts is not enough: a record that cannot be read would
//! then take its email with it. Only what was asked for is deleted: the order
//! is kept when an account is removed, or when its email is chosen later.
//!
//! Feature doc: docs/features/14-mail-accounts-and-reading.md

use std::path::Path;
use std::time::{Duration, Instant};

use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use serde::Serialize;
use timestack_core::Id;

use crate::{DbKey, Result, Store, crypt};

/// The start of the name of the value that orders the email of a removed
/// account to be deleted. Its ID follows.
const ERASE: &str = "erase-mail:";

/// A condition on `messages m`: leaves out the email of removed accounts.
pub(crate) const KEPT: &str = "NOT EXISTS (SELECT 1 FROM records r WHERE r.kind='account' AND r.id=m.account AND r.deleted=1)";

/// A removed account with email on this PC.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemovedMail {
    /// The account's ID.
    pub account: Id,
    /// Its name; empty when its record cannot be read.
    pub name: String,
    /// Its address, the same.
    pub address: String,
    /// Its emails, with those that wait to be sent.
    pub emails: u64,
    /// Whether they are being deleted. If not, no one asked for it.
    pub deleting: bool,
}

/// Removes what TimeStack keeps for itself about an account, such as how far
/// its folders are read: `<what>:<account>`, or `<what>:<account>:<more>`.
/// Should the account come back, it syncs from the start.
fn forget(conn: &Connection, account: &str) -> Result<()> {
    conn.execute(
        "DELETE FROM meta WHERE substr(key, instr(key, ':') + 1) = ?1
           OR substr(key, instr(key, ':') + 1, length(?1) + 1) = ?1 || ':'",
        [account],
    )?;
    Ok(())
}

/// Orders the email of an account removed in the same transaction, or before,
/// to be deleted. What waits to be sent goes at once, so it is not sent.
pub(crate) fn order(conn: &Connection, account: &str) -> Result<()> {
    conn.execute("DELETE FROM outbox WHERE account=?1", [account])?;
    forget(conn, account)?;
    conn.execute("INSERT INTO meta(key,value) VALUES(?1||?2,'1')", [ERASE, account])?;
    Ok(())
}

/// Takes the order back, for an account that is added again.
pub(crate) fn cancel(conn: &Connection, account: &str) -> Result<()> {
    conn.execute("DELETE FROM meta WHERE key=?1||?2", [ERASE, account])?;
    Ok(())
}

/// The removed account whose email is deleted next: one with an order, whose
/// record says it is removed.
fn next_ordered(conn: &Connection) -> Result<Option<String>> {
    Ok(conn
        .prepare_cached(
            "SELECT r.id FROM records r JOIN meta k ON k.key=?1||r.id WHERE r.kind='account' AND r.deleted=1 LIMIT 1",
        )?
        .query_row([ERASE], |r| r.get(0))
        .optional()?)
}

/// Copies what the write-ahead log holds into the database file, on a
/// connection of its own. Reads and writes go on meanwhile.
///
/// A connection does this itself after a write, once the log has 1,000
/// pages, and whoever waits for that connection waits for the disk too: on a
/// slow disk, up to 4 seconds at a time while email was deleted.
///
/// The log only starts over with a write that comes when all of it is copied
/// ([`Store::touch_log`]). When others wrote during the copy, it takes another
/// try. The last copy is never made with the database held: however little is
/// left, it waits for the disk, 2 to 4 seconds on that one.
pub struct LogCopier(Connection);

/// The pages (4 KB each) from which a connection copies the log itself in any
/// case, so that it cannot fill the disk: 256 MB.
const LOG_FULL: i64 = 64_000;

/// The write-ahead log after a copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Log {
    /// Its pages (4 KB each).
    pub pages: i64,
    /// Those that are only there still. With 0, and no write since, the next
    /// write starts it over.
    pub left: i64,
}

impl LogCopier {
    /// Opens it for the database at `path`, which is open and has this key.
    ///
    /// # Errors
    /// When there is no database, the key does not open it, or SQLite fails.
    pub fn open(path: &Path, key: Option<&DbKey>) -> Result<Self> {
        let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
        if let Some(key) = key {
            crypt::apply_key(&conn, key)?;
        }
        // The log is found by the first read: before it, nothing would be copied.
        conn.query_row("SELECT count(*) FROM sqlite_master", [], |_| Ok(()))?;
        Ok(Self(conn))
    }

    /// Copies what can be without making anyone wait.
    ///
    /// # Errors
    /// When SQLite fails; the log keeps what was not copied.
    pub fn copy(&self) -> Result<Log> {
        let (pages, copied): (i64, i64) =
            self.0.query_row("PRAGMA wal_checkpoint(PASSIVE)", [], |r| Ok((r.get(1)?, r.get(2)?)))?;
        Ok(Log { pages: pages.max(0), left: (pages - copied).max(0) })
    }
}

impl Store {
    /// Whether this connection copies the write-ahead log itself from 1,000
    /// pages on, as it does at first. Otherwise a [`LogCopier`] has to, and
    /// this connection does so only from 256 MB on.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn copy_log_itself(&self, on: bool) -> Result<()> {
        Ok(self.conn.pragma_update(None, "wal_autocheckpoint", if on { 1000 } else { LOG_FULL })?)
    }

    /// Writes next to nothing, without waiting for the disk. The write-ahead
    /// log starts over with it when all of it was copied and nothing was
    /// written since.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn touch_log(&mut self) -> Result<()> {
        // Another value each time: SQLite does not write what stays the same.
        self.set_meta("log-touched", Some(&Id::generate()?.to_string()))
    }

    /// Whether [`Store::erase_some`] has something to do.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn has_ordered(&self) -> Result<bool> {
        Ok(next_ordered(&self.conn)?.is_some())
    }

    /// Whether an account was removed. Nothing more is kept for it, so what
    /// still runs for it (a sync, a download, an import) cannot bring email back.
    pub(crate) fn is_removed(&self, account: &str) -> Result<bool> {
        Ok(self
            .conn
            .prepare_cached("SELECT EXISTS(SELECT 1 FROM records WHERE kind='account' AND id=?1 AND deleted=1)")?
            .query_row([account], |r| r.get(0))?)
    }

    /// The removed accounts with email on this PC, the first removed first.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn removed_mail(&self) -> Result<Vec<RemovedMail>> {
        // The names are read even when the rest of the record is from another version.
        let mut stmt = self.conn.prepare_cached(
            "SELECT id, name, address, emails, deleting FROM (
               SELECT r.id AS id, r.updated AS updated,
                 COALESCE(CAST(CASE WHEN json_valid(r.data) THEN json_extract(r.data,'$.name') END AS TEXT), '') AS name,
                 COALESCE(CAST(CASE WHEN json_valid(r.data) THEN json_extract(r.data,'$.user') END AS TEXT), '') AS address,
                 (SELECT COUNT(*) FROM messages m WHERE m.account=r.id) + (SELECT COUNT(*) FROM outbox o WHERE o.account=r.id) AS emails,
                 EXISTS(SELECT 1 FROM meta k WHERE k.key=?1||r.id) AS deleting
               FROM records r WHERE r.kind='account' AND r.deleted=1)
             WHERE emails>0 ORDER BY updated, id",
        )?;
        let rows = stmt.query_map([ERASE], |r| {
            Ok(RemovedMail {
                account: Id::from_string(r.get::<_, String>(0)?),
                name: r.get(1)?,
                address: r.get(2)?,
                emails: r.get::<_, i64>(3)?.unsigned_abs(),
                deleting: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Orders the email of these removed accounts to be deleted by
    /// [`Store::erase_some`]. Accounts that are not removed are left alone.
    ///
    /// # Errors
    /// When SQLite fails; nothing is ordered then.
    pub fn erase_removed(&mut self, accounts: &[Id]) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        for account in accounts {
            if self.is_removed(account.as_str())? {
                order(&tx, account.as_str())?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Deletes ordered email for about `time`, and at least one email, all in
    /// one transaction. SQLite is built to write zeros over what it deletes. Whether the account is still removed is looked up
    /// each time. Returns false once there is nothing left to do.
    ///
    /// The file keeps its size: the space is used again. Giving it back
    /// would copy the whole database, with everything waiting.
    ///
    /// # Errors
    /// When SQLite fails; the next call goes on from where the last one ended.
    pub fn erase_some(&mut self, time: Duration) -> Result<bool> {
        let began = Instant::now();
        let tx = self.conn.transaction()?;
        let Some(account) = next_ordered(&tx)? else { return Ok(false) };
        loop {
            let next: Option<(i64, String)> = tx
                .prepare_cached("SELECT rowid, id FROM messages WHERE account=?1 LIMIT 1")?
                .query_row([&account], |r| Ok((r.get(0)?, r.get(1)?)))
                .optional()?;
            let Some((row, id)) = next else {
                // The order is one of these: it ends with the last email.
                forget(&tx, &account)?;
                break;
            };
            tx.prepare_cached("DELETE FROM messages WHERE rowid=?1")?.execute([row])?;
            // What was written of a draft.
            tx.prepare_cached("DELETE FROM meta WHERE key='draft:'||?1")?.execute(params![id])?;
            if began.elapsed() >= time {
                break;
            }
        }
        tx.commit()?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use timestack_core::followup::{FollowState, FollowUp};
    use timestack_core::mail::{Contact, Message, Protection, Stack};
    use timestack_core::{Account, AccountKind};

    use super::*;
    use crate::{MailQuery, Outgoing, StoreError};

    fn account(id: &str) -> Account {
        Account {
            id: Id::from_string(id),
            kind: AccountKind::Imap,
            name: format!("Box {id}"),
            url: String::new(),
            user: format!("{}@x.com", id.to_lowercase()),
            space: None,
            synced: 1,
            error: None,
            mail: true,
            smtp: String::new(),
            login: String::new(),
            aliases: vec![],
            manual: false,
        }
    }

    fn email(id: &str, account: &str) -> Message {
        Message {
            id: Id::from_string(id),
            account: Id::from_string(account),
            folder: "inbox".into(),
            remote: String::new(),
            thread: "together".into(),
            message_id: format!("{id}@x.com"),
            from: Contact { name: String::new(), address: format!("from-{}@x.com", account.to_lowercase()) },
            to: vec![],
            cc: vec![],
            subject: format!("Subject {id}"),
            snippet: String::new(),
            date: 1,
            unread: true,
            starred: false,
            pinned: false,
            muted: false,
            stack: Stack::People,
            snoozed: None,
            tasked: false,
            attachments: vec![],
            unsubscribe: None,
            images: false,
            suggestion: None,
            needs_reply: false,
            in_reply_to: String::new(),
            protection: Protection::Plain,
        }
    }

    fn waiting(id: &str, account: &str) -> Outgoing {
        Outgoing {
            id: id.into(),
            account: account.into(),
            send_at: 5,
            sender: "me@x.com".into(),
            recipients: vec!["you@x.com".into()],
            draft: "{}".into(),
            raw: b"raw".to_vec(),
        }
    }

    /// Two mailboxes, A and B, with three emails, one to be sent, a follow-up and sync positions each.
    fn two() -> Store {
        let mut s = Store::open_in_memory().unwrap();
        for a in ["A", "B"] {
            s.put_account(&account(a)).unwrap();
            for n in 1..=3 {
                s.put_message(&email(&format!("{a}{n}"), a), "<p>Body</p>", &format!("body{a}"), Some(b"raw")).unwrap();
            }
            s.set_meta(&format!("draft:{a}3"), Some("{}")).unwrap();
            s.set_meta(&format!("folders:{a}"), Some("[]")).unwrap();
            s.set_meta(&format!("imap:{a}:INBOX"), Some("7|45")).unwrap();
            s.queue_mail(&waiting(&format!("out{a}"), a)).unwrap();
            let f = FollowUp {
                id: Id::from_string(format!("f{a}")),
                account: Id::from_string(a),
                message_id: String::new(),
                subject: String::new(),
                to: vec![],
                sent: 1,
                due: 2,
                state: FollowState::Waiting,
                notified: false,
            };
            s.put_follow_up(&f).unwrap();
        }
        s.set_meta("update:checked", Some("1")).unwrap();
        s
    }

    fn emails(s: &Store, account: &str) -> i64 {
        s.conn.query_row("SELECT COUNT(*) FROM messages WHERE account=?1", [account], |r| r.get(0)).unwrap()
    }

    fn keys(s: &Store) -> Vec<String> {
        let mut stmt = s.conn.prepare("SELECT key FROM meta WHERE key LIKE '%:%' ORDER BY key").unwrap();
        stmt.query_map([], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap()
    }

    /// Removes an account as versions before this one did.
    fn removed_before(s: &Store, account: &str) {
        s.conn.execute("UPDATE records SET deleted=1 WHERE kind='account' AND id=?1", [account]).unwrap();
    }

    #[test]
    fn removing_an_account_deletes_its_email_and_no_other() {
        let mut s = two();
        s.delete_account(&Id::from_string("A")).unwrap();
        // At once: it is in no list, nothing more is sent, and its follow-up is gone.
        let any = s.messages(&MailQuery { folder: "inbox".into(), limit: 50, ..MailQuery::default() }).unwrap();
        assert!(any.len() == 3 && any.iter().all(|m| m.account.as_str() == "B"), "every mailbox there is");
        assert_eq!(s.mail_counts(&[]).unwrap().get("inbox"), Some(&3), "counts");
        assert!(s.thread("together").unwrap().iter().all(|m| m.account.as_str() == "B"), "its conversations");
        assert!(s.mail_people("from-a", 8).unwrap().is_empty(), "address suggestions");
        assert_eq!(s.mail_people("from-b", 8).unwrap().len(), 1, "those of the other mailbox");
        assert_eq!(s.outbox().unwrap().iter().map(|o| o.id.as_str()).collect::<Vec<_>>(), ["outB"], "to be sent");
        assert_eq!(s.follow_ups().unwrap().iter().map(|f| f.id.as_str()).collect::<Vec<_>>(), ["fB"], "follow-ups");
        let left = s.removed_mail().unwrap();
        assert_eq!(
            left,
            [RemovedMail {
                account: Id::from_string("A"),
                name: "Box A".into(),
                address: "a@x.com".into(),
                emails: 3,
                deleting: true
            }],
            "what is left to delete"
        );

        // A little at a time: one email when there is no time for more.
        for n in (0..3).rev() {
            assert!(s.erase_some(Duration::ZERO).unwrap(), "more to do");
            assert_eq!((emails(&s, "A"), emails(&s, "B")), (n, 3), "one email each time");
        }
        assert!(s.erase_some(Duration::ZERO).unwrap(), "the order itself");
        assert!(!s.erase_some(Duration::ZERO).unwrap(), "done");
        assert!(s.removed_mail().unwrap().is_empty(), "nothing left");
        assert_eq!(keys(&s), ["draft:B3", "folders:B", "imap:B:INBOX", "update:checked"], "only what is not its own");
        let found = |q: &str| s.messages(&MailQuery { query: q.into(), limit: 50, ..MailQuery::default() }).unwrap().len();
        assert_eq!((found("bodyA"), found("bodyB")), (0, 3), "the search index");
        s.conn.execute("INSERT INTO messages_fts(messages_fts) VALUES('integrity-check')", []).unwrap();
    }

    #[test]
    fn nothing_comes_back_while_it_is_deleted() {
        let mut s = two();
        s.delete_account(&Id::from_string("A")).unwrap();
        s.erase_some(Duration::ZERO).unwrap();
        // A sync that still runs, its new email and one it has; and an email to send.
        for id in ["A2", "A9"] {
            let again = s.put_message(&email(id, "A"), "", "", None);
            assert!(matches!(again, Err(StoreError::Removed)), "{id}");
        }
        assert!(matches!(s.queue_mail(&waiting("late", "A")), Err(StoreError::Removed)), "to be sent");
        assert!(!s.reschedule_mail("outA", 9).unwrap(), "a try that failed does not bring it back");
        assert!(s.reschedule_mail("outB", 9).unwrap(), "that of another mailbox stays");
        assert_eq!(
            s.outbox().unwrap().iter().map(|o| (o.id.as_str(), o.send_at, o.raw.len())).collect::<Vec<_>>(),
            [("outB", 9, 3)]
        );
        s.set_meta("imap:A:INBOX", Some("7|46")).unwrap();
        while s.erase_some(Duration::from_secs(1)).unwrap() {}
        assert_eq!((emails(&s, "A"), emails(&s, "B")), (0, 3), "its email only");
        assert!(!keys(&s).iter().any(|k| k.contains(":A")), "and where its sync was");
        s.put_message(&email("B4", "B"), "", "", None).unwrap();
    }

    #[test]
    fn email_left_by_an_earlier_version_is_deleted_only_when_asked() {
        let mut s = two();
        removed_before(&s, "A");
        assert!(!s.erase_some(Duration::from_secs(1)).unwrap(), "no one asked");
        let left = s.removed_mail().unwrap();
        assert!(left.len() == 1 && left[0].emails == 4 && !left[0].deleting, "{left:?}");
        assert!(s.reschedule_mail("outA", 9).unwrap(), "trying to send it again does not delete it");
        assert_eq!(emails(&s, "A"), 3, "all there");
        // Only that of removed accounts, whatever is asked for.
        s.erase_removed(&[Id::from_string("A"), Id::from_string("B"), Id::from_string(""), Id::from_string("C")]).unwrap();
        s.erase_removed(&[Id::from_string("A")]).unwrap();
        while s.erase_some(Duration::from_secs(1)).unwrap() {}
        assert_eq!((emails(&s, "A"), emails(&s, "B")), (0, 3), "A only");
        assert_eq!(s.outbox().unwrap().len(), 1, "with what it had to send");
        assert_eq!(keys(&s), ["draft:B3", "folders:B", "imap:B:INBOX", "update:checked"], "nothing else");
    }

    #[test]
    fn an_account_that_is_there_keeps_its_email() {
        let mut s = two();
        // A record that cannot be read, so that no account can, is not a removed account.
        s.conn.execute("UPDATE records SET data='not json' WHERE kind='account' AND id='B'", []).unwrap();
        assert!(s.accounts().is_err(), "the accounts cannot be read");
        s.erase_removed(&[Id::from_string("B")]).unwrap();
        assert!(!s.erase_some(Duration::from_secs(1)).unwrap(), "nothing to do");
        assert_eq!(emails(&s, "B"), 3, "all there");
        // Not even with an order, and an account that comes back takes its order with it.
        s.conn.execute("INSERT INTO meta(key,value) VALUES('erase-mail:B','1')", []).unwrap();
        assert!(!s.erase_some(Duration::from_secs(1)).unwrap(), "an order is not enough");
        s.put_account(&account("B")).unwrap();
        s.delete_account(&Id::from_string("A")).unwrap();
        s.erase_some(Duration::ZERO).unwrap();
        s.put_account(&account("A")).unwrap();
        assert!(!s.erase_some(Duration::from_secs(1)).unwrap(), "it stops");
        assert_eq!((emails(&s, "A"), emails(&s, "B")), (2, 3), "what was left stays");
        assert_eq!(s.meta("imap:A:INBOX").unwrap(), None, "and it syncs from the start");
        assert!(!keys(&s).iter().any(|k| k.starts_with(ERASE)), "no order is left");
        // A removed account whose record cannot be read is still one.
        removed_before(&s, "A");
        s.conn.execute("UPDATE records SET data='not json' WHERE kind='account' AND id='A'", []).unwrap();
        let left = s.removed_mail().unwrap();
        assert!(left.len() == 1 && left[0].emails == 2 && left[0].name.is_empty(), "{left:?}");
    }

    #[test]
    fn it_goes_on_after_a_restart() {
        let dir = std::env::temp_dir().join(format!("timestack-removed-{}", Id::generate().unwrap()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("timestack.db");
        {
            let mut s = Store::open(&path).unwrap();
            s.put_account(&account("A")).unwrap();
            for n in 0..5 {
                s.put_message(&email(&format!("A{n}"), "A"), "", "", None).unwrap();
            }
            s.delete_account(&Id::from_string("A")).unwrap();
            s.erase_some(Duration::ZERO).unwrap();
        }
        let mut s = Store::open(&path).unwrap();
        assert_eq!(s.removed_mail().unwrap().iter().map(|r| (r.emails, r.deleting)).collect::<Vec<_>>(), [(4, true)]);
        while s.erase_some(Duration::from_secs(1)).unwrap() {}
        assert_eq!(emails(&s, "A"), 0, "done");
        drop(s);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_log_is_copied_on_another_connection() {
        let dir = std::env::temp_dir().join(format!("timestack-log-{}", Id::generate().unwrap()));
        std::fs::create_dir_all(&dir).unwrap();
        let key = DbKey::generate().unwrap();
        for key in [None, Some(&key)] {
            let path = dir.join(if key.is_some() { "encrypted.db" } else { "plain.db" });
            let open = || Store::open_watched(&path, key, &mut |_| {}).unwrap();
            assert!(LogCopier::open(&path, key).is_err(), "no database, and none is made");
            let mut s = open();
            let log = LogCopier::open(&path, key).unwrap();
            let file = || std::fs::metadata(&path).unwrap().len();
            s.copy_log_itself(false).unwrap();
            assert_eq!(log.copy().unwrap().left, 0, "the schema");
            let before = file();
            s.put_account(&account("A")).unwrap();
            s.put_account(&account("B")).unwrap();
            for n in 0..60 {
                let a = if n % 2 == 0 { "A" } else { "B" };
                s.put_message(&email(&format!("{a}{n}"), a), "", &format!("word{n}"), Some(&[7; 100_000])).unwrap();
            }
            assert_eq!(file(), before, "nothing is copied on its own");
            let after = log.copy().unwrap();
            assert!(after.left == 0 && after.pages > 1_000, "all of it: {after:?}");
            assert_eq!(log.copy().unwrap(), after, "it does not start over without a write");
            for _ in 0..2 {
                s.touch_log().unwrap();
                let after = log.copy().unwrap();
                assert!(after.left == 0 && (1..20).contains(&after.pages), "it starts over with a small one: {after:?}");
            }
            assert!(file() > before + 5_000_000, "it is in the file");
            s.delete_account(&Id::from_string("A")).unwrap();
            while s.erase_some(Duration::ZERO).unwrap() {
                // Between two turns, as someone else writes.
                let after = log.copy().unwrap();
                assert!(after.left == 0 && after.pages < 500, "it started over with the last write: {after:?}");
                s.set_meta("update:checked", Some("2")).unwrap();
            }
            assert!(!s.has_ordered().unwrap(), "done");
            let zeros: i64 = s.conn.pragma_query_value(None, "secure_delete", |r| r.get(0)).unwrap();
            assert_eq!(zeros, 1, "what is deleted is written over");
            s.copy_log_itself(true).unwrap();
            drop((s, log));
            let s = open();
            assert_eq!((emails(&s, "A"), emails(&s, "B")), (0, 30), "after it is opened again");
            let ok: String = s.conn.query_row("PRAGMA integrity_check", [], |r| r.get(0)).unwrap();
            assert_eq!(ok, "ok");
            s.conn.execute("INSERT INTO messages_fts(messages_fts) VALUES('integrity-check')", []).unwrap();
        }
        let wrong = DbKey::generate().unwrap();
        assert!(LogCopier::open(&dir.join("encrypted.db"), Some(&wrong)).is_err(), "another key");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
