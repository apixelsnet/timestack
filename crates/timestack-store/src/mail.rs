//! Mail in the database: messages with their cleaned bodies and raw form,
//! and the outbox (for Undo send and Send later).
//! Messages belong to their provider and are not written to the change log.
//!
//! Feature doc: docs/features/14-mail-accounts-and-reading.md

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension, Row, params, params_from_iter};
use serde::Serialize;
use timestack_core::mail::Message;
use timestack_core::mailsearch;
use timestack_core::{Id, now_ms};

/// A message is listed and counted only when no copy of it with the same Message-ID came
/// first in its mailbox and folder (the copies of an email delivered more than once).
///
/// `d.message_id<>''` lets SQLite use the partial index `messages_by_mid`, which holds
/// every column the check reads: without it each row read its whole folder, and a list
/// or a count took minutes in a large mailbox (docs/features/16-mail-organizing.md).
const ONE_COPY: &str = "NOT EXISTS (SELECT 1 FROM messages d WHERE m.message_id<>'' AND d.account=m.account AND d.message_id=m.message_id AND d.message_id<>'' AND d.folder=m.folder AND d.id<m.id)";

/// The copies of an email, itself included. As in [`ONE_COPY`], `d.message_id<>''` lets
/// SQLite use `messages_by_mid`: without it, each email read its whole mailbox.
const COPIES: &str = "SELECT d.id FROM messages m JOIN messages d ON d.account=m.account AND d.message_id=m.message_id AND d.message_id<>'' WHERE m.id=?1 AND m.message_id<>'' ORDER BY d.id";

use crate::removed::KEPT;
use crate::{Result, Store, StoreError, read_all};

/// The unread and total emails of one account's list, for the folder pane.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderCount {
    /// The account's ID.
    pub account: String,
    /// A folder, `stack:<name>` or `starred`.
    pub folder: String,
    /// Unread emails, as the list counts them.
    pub unread: i64,
    /// Every email the list shows; 0 for a list without a total.
    pub total: i64,
}

/// What a mail list shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MailQuery {
    /// `inbox`, `stack:<name>`, `starred`, `snoozed`, `files`, `all` (every
    /// folder but Spam and Trash, for saved searches), or a folder; every
    /// folder when empty.
    pub folder: String,
    /// Only these accounts; all when empty.
    pub accounts: Vec<String>,
    /// Only unread.
    pub unread: bool,
    /// Only starred.
    pub starred: bool,
    /// Only with attachments.
    pub files: bool,
    /// Only with a date found in them (Has a date).
    pub plan: bool,
    /// Words to search for, search words among them (`timestack_core::mailsearch`).
    pub query: String,
    /// At most this many.
    pub limit: u32,
    /// Skip this many.
    pub offset: u32,
    /// The folders an `in:` name that is not a standard folder means, by
    /// the name in lower case: folders of your own, found by the caller.
    pub named: HashMap<String, Vec<String>>,
    /// The accounts of the space a `space:` word names; `Some(empty)` when
    /// it names none.
    pub space_accounts: Option<Vec<String>>,
}

/// A value for `LIKE … ESCAPE '\'` that contains `v`.
fn contains(v: &str) -> rusqlite::types::Value {
    let mut out = String::from("%");
    for c in v.chars() {
        if matches!(c, '%' | '_' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('%');
    rusqlite::types::Value::Text(out)
}

/// The start of a day on this PC's clock, in milliseconds.
fn day_start(d: jiff::civil::Date) -> i64 {
    jiff::tz::TimeZone::system().to_timestamp(d.at(0, 0, 0, 0)).map_or(0, |t| t.as_millisecond())
}

/// What the search words of a query add to its `WHERE`, and the text left
/// for the full-text index.
fn search_words(q: &MailQuery, now: i64) -> (Vec<String>, Vec<rusqlite::types::Value>, String) {
    use mailsearch::{State, Word};
    use rusqlite::types::Value as V;
    let (mut w, mut p, mut text) = (Vec::new(), Vec::new(), Vec::new());
    let person = |field: &str| {
        format!(
            "(json_extract(m.data,'$.{field}.address') LIKE ? ESCAPE '\\' OR json_extract(m.data,'$.{field}.name') LIKE ? ESCAPE '\\')"
        )
    };
    let any = |list: &str| {
        format!(
            "EXISTS (SELECT 1 FROM json_each(m.data,'$.{list}') j WHERE json_extract(j.value,'$.address') LIKE ? ESCAPE '\\' OR json_extract(j.value,'$.name') LIKE ? ESCAPE '\\')"
        )
    };
    for word in mailsearch::parse(&q.query) {
        match word {
            Word::Text(t) => text.push(t),
            Word::From(v) => {
                w.push(person("from"));
                p.extend([contains(&v), contains(&v)]);
            }
            Word::To(v) => {
                w.push(format!("({} OR {})", any("to"), any("cc")));
                p.extend([contains(&v), contains(&v), contains(&v), contains(&v)]);
            }
            Word::With(list) => {
                let people: Vec<&str> = list.split(',').map(str::trim).filter(|v| !v.is_empty()).collect();
                let one = format!("({} OR {} OR {})", person("from"), any("to"), any("cc"));
                w.push(format!("({})", vec![one; people.len().max(1)].join(" OR ")));
                for v in if people.is_empty() { vec![""] } else { people } {
                    p.extend((0..6).map(|_| contains(v)));
                }
            }
            Word::Subject(v) => {
                w.push("m.subject LIKE ? ESCAPE '\\'".into());
                p.push(contains(&v));
            }
            Word::HasFile => w.push("m.has_files=1".into()),
            Word::HasLink => {
                let hosts = timestack_core::meeting::HOSTS;
                w.push(format!("({})", vec!["m.body_text LIKE ? ESCAPE '\\'"; hosts.len()].join(" OR ")));
                p.extend(hosts.iter().map(|h| contains(h)));
            }
            Word::Is(s) => w.push(
                match s {
                    State::Unread => "m.unread=1",
                    State::Read => "m.unread=0",
                    State::Starred => "m.starred=1",
                    State::Pinned => "m.pinned=1",
                    State::Muted => "m.muted=1",
                }
                .into(),
            ),
            Word::In(name) => match mailsearch::standard_folder(&name) {
                Some("inbox") => {
                    w.push("m.folder='inbox' AND (m.snoozed IS NULL OR m.snoozed<=?)".into());
                    p.push(V::Integer(now));
                }
                Some("starred") => w.push("m.starred=1 AND m.folder<>'trash'".into()),
                Some("snoozed") => {
                    w.push("m.snoozed>?".into());
                    p.push(V::Integer(now));
                }
                Some(folder) => {
                    w.push("m.folder=?".into());
                    p.push(V::Text(folder.to_owned()));
                }
                None => match q.named.get(&name.to_lowercase()).filter(|ids| !ids.is_empty()) {
                    Some(ids) => {
                        w.push(format!("m.folder IN ({})", vec!["?"; ids.len()].join(",")));
                        p.extend(ids.iter().map(|id| V::Text(id.clone())));
                    }
                    // No folder has that name: no email is in it.
                    None => w.push("0".into()),
                },
            },
            Word::After(d) => {
                w.push("m.date>=?".into());
                p.push(V::Integer(day_start(d)));
            }
            Word::Before(d) => {
                w.push("m.date<?".into());
                p.push(V::Integer(day_start(d)));
            }
            // The caller turns the space into its accounts.
            Word::Space(_) => {}
            Word::Stack(s) => {
                w.push("m.stack=?".into());
                p.push(V::Text(s));
            }
        }
    }
    if let Some(accounts) = &q.space_accounts {
        if accounts.is_empty() {
            w.push("0".into());
        } else {
            w.push(format!("m.account IN ({})", vec!["?"; accounts.len()].join(",")));
            p.extend(accounts.iter().map(|a| V::Text(a.clone())));
        }
    }
    (w, p, text.join(" "))
}

/// A message waiting in the outbox.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outgoing {
    /// Its ID.
    pub id: String,
    /// The account it goes from.
    pub account: String,
    /// When it is sent, Unix milliseconds.
    pub send_at: i64,
    /// The sender's address.
    pub sender: String,
    /// Every recipient's address.
    pub recipients: Vec<String>,
    /// The draft as the window wrote it, for Undo.
    pub draft: String,
    /// The raw message.
    #[serde(skip)]
    pub raw: Vec<u8>,
}

/// Where a message is at its provider, and its flags here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    /// Its ID.
    pub id: Id,
    /// The provider's place; empty for mail kept only on this PC.
    pub remote: String,
    /// Not read.
    pub unread: bool,
    /// Starred.
    pub starred: bool,
}

/// The columns [`stored`] reads. Read and starred come from their own columns, never
/// from `data`: see [`write_change`].
const STORED: &str = "m.data, m.unread, m.starred";

/// A message's record, and whether it is unread and starred.
type Stored = (String, bool, bool);

fn stored(r: &Row<'_>) -> rusqlite::Result<Stored> {
    Ok((r.get(0)?, r.get(1)?, r.get(2)?))
}

fn message_of((data, unread, starred): Stored) -> Result<Message> {
    let mut m: Message = serde_json::from_str(&data)?;
    (m.unread, m.starred) = (unread, starred);
    Ok(m)
}

fn read_message(conn: &Connection, id: &Id) -> Result<Option<Message>> {
    let row = conn
        .prepare_cached(&format!("SELECT {STORED} FROM messages m WHERE m.id=?1"))?
        .query_row([id.as_str()], stored)
        .optional()?;
    row.map(message_of).transpose()
}

/// Writes what changed on a message.
///
/// Read and starred alone are written to their columns only. That leaves the row as
/// long as it was, so SQLite changes the one page they are on. Written to `data` too,
/// "true" became "false", the row one byte longer, and SQLite wrote all of it again:
/// the bodies, the raw form and its attachments, for each email marked.
fn write_change(conn: &Connection, old: &Message, new: &Message) -> Result<()> {
    let marks_only = Message { unread: new.unread, starred: new.starred, ..old.clone() } == *new;
    if !marks_only {
        return write_flags(conn, new);
    }
    conn.prepare_cached("UPDATE messages SET unread=?2, starred=?3 WHERE id=?1")?.execute(params![
        new.id.as_str(),
        new.unread,
        new.starred
    ])?;
    Ok(())
}

/// Writes a message's flags and folder.
fn write_flags(conn: &Connection, m: &Message) -> Result<()> {
    let data = serde_json::to_string(m)?;
    conn.prepare_cached(
        "UPDATE messages SET folder=?2, unread=?3, starred=?4, pinned=?5, muted=?6, stack=?7, screened=?8, snoozed=?9, needs_reply=?10, data=?11 WHERE id=?1",
    )?
    .execute(params![
        m.id.as_str(),
        m.folder,
        m.unread,
        m.starred,
        m.pinned,
        m.muted,
        m.stack.name(),
        false,
        m.snoozed,
        m.needs_reply,
        data
    ])?;
    Ok(())
}

fn people(m: &Message) -> String {
    std::iter::once(&m.from).chain(&m.to).chain(&m.cc).map(|c| format!("{} {}", c.name, c.address)).collect::<Vec<_>>().join(" ")
}

impl Store {
    /// Adds a message, or changes one, keeping what the person set on it in
    /// TimeStack (pinned, muted, snoozed, task made).
    ///
    /// # Errors
    /// When its account was removed or SQLite fails.
    pub fn put_message(&mut self, m: &Message, html: &str, text: &str, raw: Option<&[u8]>) -> Result<Message> {
        if self.is_removed(m.account.as_str())? {
            return Err(StoreError::Removed);
        }
        let mut m = m.clone();
        if let Some(old) = self.message(&m.id)? {
            m.pinned = old.pinned;
            m.muted = old.muted;
            m.snoozed = old.snoozed;
            m.tasked = old.tasked;
        }
        let data = serde_json::to_string(&m)?;
        self.conn.execute(
            "INSERT INTO messages(id,account,folder,date,thread,unread,starred,pinned,muted,stack,screened,snoozed,has_files,needs_reply,subject,people,body_text,body_html,raw,data,message_id)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21)
             ON CONFLICT(id) DO UPDATE SET folder=excluded.folder, date=excluded.date, thread=excluded.thread, unread=excluded.unread,
               starred=excluded.starred, pinned=excluded.pinned, muted=excluded.muted, stack=excluded.stack, screened=excluded.screened,
               snoozed=excluded.snoozed, has_files=excluded.has_files, needs_reply=excluded.needs_reply, subject=excluded.subject,
               people=excluded.people, body_text=excluded.body_text, body_html=excluded.body_html, raw=COALESCE(excluded.raw, raw), data=excluded.data, message_id=excluded.message_id",
            params![
                m.id.as_str(),
                m.account.as_str(),
                m.folder,
                m.date,
                m.thread,
                m.unread,
                m.starred,
                m.pinned,
                m.muted,
                m.stack.name(),
                false,
                m.snoozed,
                !m.attachments.is_empty(),
                m.needs_reply,
                m.subject,
                people(&m),
                text,
                html,
                raw,
                data,
                m.message_id,
            ],
        )?;
        Ok(m)
    }

    /// The messages with the same Message-ID as these, in the same mailbox: the copies
    /// of an email delivered more than once. Each id comes back once, its copies after it.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn with_copies(&self, ids: &[Id]) -> Result<Vec<Id>> {
        let mut out: Vec<Id> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        let mut stmt = self.conn.prepare_cached(COPIES)?;
        for id in ids {
            if seen.insert(id.to_string()) {
                out.push(id.clone());
            }
            for copy in stmt.query_map([id.as_str()], |r| r.get::<_, String>(0))? {
                let copy = copy?;
                if seen.insert(copy.clone()) {
                    out.push(Id::from_string(copy));
                }
            }
        }
        Ok(out)
    }

    /// Writes a message's flags and folder (not its body). The message must have been
    /// read in the same call on the store: after waiting on anything else, use
    /// [`Store::change_messages`], which keeps what changed meanwhile.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn update_message(&mut self, m: &Message) -> Result<()> {
        write_flags(&self.conn, m)
    }

    /// Changes the flags or folder of messages, each as it is now, in one transaction:
    /// all of them or none. Those that are gone, or stay the same, are left alone.
    /// Returns how many changed.
    ///
    /// # Errors
    /// When SQLite fails or a record cannot be read.
    pub fn change_messages(&mut self, ids: &[Id], change: impl Fn(&mut Message)) -> Result<usize> {
        let tx = self.conn.transaction()?;
        let mut n = 0;
        for id in ids {
            let Some(old) = read_message(&tx, id)? else { continue };
            let mut new = old.clone();
            change(&mut new);
            if new != old {
                write_change(&tx, &old, &new)?;
                n += 1;
            }
        }
        tx.commit()?;
        Ok(n)
    }

    /// Gives a message that was moved its new folder and place at the provider, and the
    /// ID a sync gives an email at that place, so the next sync knows it there. When a
    /// sync has already read it there, that record stays, with what the person set on
    /// either (pinned, muted, snoozed, task made). One that is gone is left alone.
    ///
    /// # Errors
    /// When SQLite fails or a record cannot be read.
    pub fn move_message(&mut self, old: &Id, new: &Id, remote: &str, folder: &str) -> Result<()> {
        let tx = self.conn.transaction()?;
        let Some(mut m) = read_message(&tx, old)? else { return Ok(()) };
        if new != old {
            if let Some(there) = read_message(&tx, new)? {
                tx.execute("DELETE FROM messages WHERE id=?1", [old.as_str()])?;
                m = Message {
                    pinned: there.pinned || m.pinned,
                    muted: there.muted || m.muted,
                    snoozed: there.snoozed.or(m.snoozed),
                    tasked: there.tasked || m.tasked,
                    ..there
                };
            } else {
                tx.execute("UPDATE messages SET id=?2 WHERE id=?1", [old.as_str(), new.as_str()])?;
            }
        }
        m.id = new.clone();
        remote.clone_into(&mut m.remote);
        folder.clone_into(&mut m.folder);
        write_flags(&tx, &m)?;
        tx.commit()?;
        Ok(())
    }

    /// One message.
    ///
    /// # Errors
    /// When SQLite fails or the record cannot be read.
    pub fn message(&self, id: &Id) -> Result<Option<Message>> {
        read_message(&self.conn, id)
    }

    /// Whether you wrote in an email's conversation after it.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn answered(&self, m: &Message) -> Result<bool> {
        Ok(self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM messages WHERE thread=?1 AND account=?2 AND folder='sent' AND date>?3)",
            params![m.thread, m.account.as_str(), m.date],
            |r| r.get(0),
        )?)
    }

    /// A message's cleaned HTML and text.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn message_body(&self, id: &Id) -> Result<Option<(String, String)>> {
        Ok(self
            .conn
            .query_row("SELECT body_html, body_text FROM messages WHERE id=?1", [id.as_str()], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?)
    }

    /// A message's raw form, when kept.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn message_raw(&self, id: &Id) -> Result<Option<Vec<u8>>> {
        Ok(self
            .conn
            .query_row("SELECT raw FROM messages WHERE id=?1", [id.as_str()], |r| r.get::<_, Option<Vec<u8>>>(0))
            .optional()?
            .flatten())
    }

    /// Removes a message from this PC (it is gone at the provider).
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn delete_message(&mut self, id: &Id) -> Result<()> {
        self.conn.execute("DELETE FROM messages WHERE id=?1", [id.as_str()])?;
        Ok(())
    }

    /// An account's messages in a folder: their provider places and flags,
    /// so a sync reads a whole message only when its flags changed.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn message_places(&self, account: &Id, folder: &str) -> Result<Vec<Place>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT id, json_extract(data,'$.remote'), unread, starred FROM messages WHERE account=?1 AND folder=?2",
        )?;
        let rows = stmt.query_map(params![account.as_str(), folder], |r| {
            Ok(Place { id: Id::from_string(r.get::<_, String>(0)?), remote: r.get(1)?, unread: r.get(2)?, starred: r.get(3)? })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn where_clause(q: &MailQuery, now: i64) -> (String, Vec<rusqlite::types::Value>) {
        use rusqlite::types::Value as V;
        let mut w: Vec<String> = Vec::new();
        let mut p: Vec<V> = Vec::new();
        let f = q.folder.as_str();
        let visible_inbox = "m.folder='inbox' AND (m.snoozed IS NULL OR m.snoozed<=?)";
        if f == "inbox" {
            w.push(visible_inbox.to_owned());
            p.push(V::Integer(now));
        } else if let Some(stack) = f.strip_prefix("stack:") {
            w.push(format!("{visible_inbox} AND m.stack=?"));
            p.push(V::Integer(now));
            p.push(V::Text(stack.to_owned()));
        } else if f == "starred" {
            w.push("m.starred=1 AND m.folder<>'trash'".into());
        } else if f == "snoozed" {
            w.push("m.snoozed>?".into());
            p.push(V::Integer(now));
        } else if f == "files" {
            w.push("m.has_files=1 AND m.folder NOT IN ('trash','spam')".into());
        } else if f == "all" {
            w.push("m.folder NOT IN ('trash','spam')".into());
        } else if !f.is_empty() {
            w.push("m.folder=?".into());
            p.push(V::Text(f.to_owned()));
        }
        if !q.accounts.is_empty() {
            // `+` keeps SQLite on the short indexes of Starred and Files, in the list's order,
            // rather than reading and sorting every email of the accounts.
            let account = if matches!(f, "starred" | "files") { "+m.account" } else { "m.account" };
            w.push(format!("{account} IN ({})", vec!["?"; q.accounts.len()].join(",")));
            p.extend(q.accounts.iter().map(|a| V::Text(a.clone())));
        } else {
            w.push(KEPT.to_owned());
        }
        if q.unread {
            w.push("m.unread=1".into());
        }
        if q.starred {
            w.push("m.starred=1".into());
        }
        if q.files {
            w.push("m.has_files=1".into());
        }
        if q.plan {
            w.push("json_extract(m.data,'$.suggestion') IS NOT NULL".into());
        }
        // One email per Message-ID in a mailbox and folder: the copies of an email delivered more than once.
        w.push(ONE_COPY.to_owned());
        (w.join(" AND "), p)
    }

    /// Messages for a list, pinned first, newest first.
    ///
    /// # Errors
    /// When SQLite fails or a record cannot be read.
    pub fn messages(&self, q: &MailQuery) -> Result<Vec<Message>> {
        self.list(q, STORED, stored)?.into_iter().map(message_of).collect()
    }

    /// The IDs of a list's messages, in its order: the same emails as
    /// [`Store::messages`], without reading them.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn message_ids(&self, q: &MailQuery) -> Result<Vec<Id>> {
        Ok(self.list(q, "m.id", |r| r.get::<_, String>(0))?.into_iter().map(Id::from_string).collect())
    }

    /// Some columns of a list's messages: every caller gets the same emails.
    fn list<T>(&self, q: &MailQuery, columns: &str, read: impl FnMut(&Row<'_>) -> rusqlite::Result<T>) -> Result<Vec<T>> {
        let now = now_ms();
        // `in:` chooses the folder: the one shown no longer counts.
        let elsewhere = mailsearch::parse(&q.query).iter().any(|w| matches!(w, mailsearch::Word::In(_)));
        let (mut clause, mut p) = if elsewhere {
            Self::where_clause(&MailQuery { folder: String::new(), ..q.clone() }, now)
        } else {
            Self::where_clause(q, now)
        };
        let (words, values, text) = search_words(q, now);
        for w in words {
            clause.push_str(" AND ");
            clause.push_str(&w);
        }
        p.extend(values);
        let terms: Vec<String> = text
            .split_whitespace()
            .map(|w| w.chars().filter(|c| c.is_alphanumeric() || *c == '@' || *c == '.').collect::<String>())
            .filter(|w| !w.is_empty())
            .map(|w| format!("\"{}\"*", w.replace('"', "")))
            .collect();
        let from = if terms.is_empty() {
            "messages m".to_owned()
        } else {
            clause = format!("messages_fts MATCH ? AND {clause}");
            p.insert(0, rusqlite::types::Value::Text(terms.join(" ")));
            "messages_fts f JOIN messages m ON m.rowid=f.rowid".to_owned()
        };
        let sql = format!(
            "SELECT {columns} FROM {from} WHERE {clause} ORDER BY m.pinned DESC, m.date DESC LIMIT {} OFFSET {}",
            q.limit.max(1),
            q.offset
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params_from_iter(p.iter()), read)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Unread counts by list: `inbox`, `stack:<name>`, and every folder.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn mail_counts(&self, accounts: &[String]) -> Result<HashMap<String, i64>> {
        let mut out = HashMap::new();
        let filter = if accounts.is_empty() {
            format!(" AND {KEPT}")
        } else {
            format!(" AND account IN ({})", vec!["?"; accounts.len()].join(","))
        };
        let now = now_ms();
        let sql = format!(
            "SELECT folder, stack, COUNT(*) FROM messages m INDEXED BY messages_unread
             WHERE unread=1 AND muted=0 AND (snoozed IS NULL OR snoozed<={now}){filter} AND {ONE_COPY} GROUP BY 1, 2"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params_from_iter(accounts.iter()), |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?))
        })?;
        for row in rows {
            let (folder, stack, n) = row?;
            if folder == "inbox" {
                *out.entry(format!("stack:{stack}")).or_insert(0) += n;
            }
            *out.entry(folder).or_insert(0) += n;
        }
        Ok(out)
    }

    /// Unread and total emails by account and list, for the folder pane
    /// (docs/features/14-mail-accounts-and-reading.md): every folder, the
    /// inbox's stacks (`stack:<name>`) and `starred`.
    ///
    /// Unread is counted as in [`Store::mail_counts`]. A total counts the
    /// emails its list shows, copies of an email delivered twice included, as
    /// leaving them out would read every email of the mailbox. Snoozed has no
    /// total for the same reason: no index holds when an email is snoozed to.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn folder_counts(&self, accounts: &[String]) -> Result<Vec<FolderCount>> {
        let now = now_ms();
        let filter =
            if accounts.is_empty() { KEPT.to_owned() } else { format!("m.account IN ({})", vec!["?"; accounts.len()].join(",")) };
        let mut out: HashMap<(String, String), (i64, i64)> = HashMap::new();
        // Unread, by folder and by the inbox's stacks.
        for (account, folder, stack, n) in self.tally(
            &format!(
                "SELECT m.account, m.folder, m.stack, COUNT(*) FROM messages m INDEXED BY messages_unread
                 WHERE m.unread=1 AND m.muted=0 AND (m.snoozed IS NULL OR m.snoozed<={now}) AND {filter} AND {ONE_COPY}
                 GROUP BY 1, 2, 3"
            ),
            accounts,
        )? {
            if folder == "inbox" {
                out.entry((account.clone(), format!("stack:{stack}"))).or_default().0 += n;
            }
            out.entry((account, folder)).or_default().0 += n;
        }
        // Totals of every folder but the inbox, from the account index alone.
        for (account, folder, _, n) in self.tally(
            &format!(
                "SELECT m.account, m.folder, '', COUNT(*) FROM messages m INDEXED BY messages_by_account
                 WHERE m.folder<>'inbox' AND {filter} GROUP BY 1, 2"
            ),
            accounts,
        )? {
            out.entry((account, folder)).or_default().1 += n;
        }
        // The inbox and its stacks, without the emails snoozed until later.
        for (account, _, stack, n) in self.tally(
            &format!(
                "SELECT m.account, 'inbox', m.stack, COUNT(*) FROM messages m INDEXED BY messages_by_account
                 WHERE m.folder='inbox' AND (m.snoozed IS NULL OR m.snoozed<={now}) AND {filter} GROUP BY 1, 3"
            ),
            accounts,
        )? {
            out.entry((account.clone(), format!("stack:{stack}"))).or_default().1 += n;
            out.entry((account, "inbox".to_owned())).or_default().1 += n;
        }
        for (account, _, _, n) in self.tally(
            &format!(
                "SELECT m.account, 'starred', '', COUNT(*) FROM messages m INDEXED BY messages_starred
                 WHERE m.starred=1 AND m.folder<>'trash' AND {filter} GROUP BY 1"
            ),
            accounts,
        )? {
            out.entry((account, "starred".to_owned())).or_default().1 += n;
        }
        let mut list: Vec<FolderCount> =
            out.into_iter().map(|((account, folder), (unread, total))| FolderCount { account, folder, unread, total }).collect();
        list.sort_by(|a, b| a.account.cmp(&b.account).then_with(|| a.folder.cmp(&b.folder)));
        Ok(list)
    }

    /// Rows of account, folder, stack and a count.
    fn tally(&self, sql: &str, accounts: &[String]) -> Result<Vec<(String, String, String, i64)>> {
        let mut stmt = self.conn.prepare(sql)?;
        let rows = stmt.query_map(params_from_iter(accounts.iter()), |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// People in mail whose name or address has `query` in it: who wrote,
    /// and who was written to, most often first, from the newest 2000
    /// emails that match. Each address comes once, with the name it had last.
    ///
    /// # Errors
    /// When SQLite fails or a record cannot be read.
    pub fn mail_people(&self, query: &str, limit: usize) -> Result<Vec<(String, String, usize)>> {
        let q = query.trim().to_lowercase();
        let like = format!("%{}%", q.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"));
        let mut stmt = self.conn.prepare_cached(&format!(
            "SELECT m.data FROM messages m WHERE m.people LIKE ?1 ESCAPE '\\' AND {KEPT} ORDER BY m.date DESC LIMIT 2000"
        ))?;
        let rows = stmt.query_map([like], |r| r.get::<_, String>(0))?;
        let msgs: Vec<Message> = read_all(rows)?;
        let mut seen: HashMap<String, (String, usize)> = HashMap::new();
        for m in &msgs {
            for c in std::iter::once(&m.from).chain(&m.to).chain(&m.cc) {
                if c.address.is_empty() || !(c.address.contains(&q) || c.name.to_lowercase().contains(&q)) {
                    continue;
                }
                let e = seen.entry(c.address.clone()).or_insert_with(|| (c.name.clone(), 0));
                if e.0.is_empty() {
                    e.0.clone_from(&c.name);
                }
                e.1 += 1;
            }
        }
        let mut out: Vec<(String, String, usize)> = seen.into_iter().map(|(a, (n, c))| (n, a, c)).collect();
        out.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.1.cmp(&b.1)));
        out.truncate(limit);
        Ok(out)
    }

    /// Messages of a conversation, oldest first.
    ///
    /// # Errors
    /// When SQLite fails or a record cannot be read.
    pub fn thread(&self, thread: &str) -> Result<Vec<Message>> {
        let mut stmt = self.conn.prepare_cached(&format!("SELECT m.data, m.unread, m.starred FROM messages m WHERE thread=?1 AND NOT EXISTS (SELECT 1 FROM messages d WHERE m.message_id<>'' AND d.account=m.account AND d.message_id=m.message_id AND d.message_id<>'' AND d.thread=m.thread AND d.id<m.id) AND {KEPT} ORDER BY date"))?;
        let rows = stmt.query_map([thread], stored)?.collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter().map(message_of).collect()
    }

    /// Removes the bodies and raw form of mail older than `before` (Unix ms),
    /// keeping the list. Returns how many.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn prune_mail(&mut self, before: i64) -> Result<usize> {
        Ok(self.conn.execute(
            "UPDATE messages SET raw=NULL, body_html='', body_text='' WHERE date<?1 AND raw IS NOT NULL AND pinned=0",
            [before],
        )?)
    }

    /// How many emails are kept, and the bytes of their bodies and raw form.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn mail_size(&self) -> Result<(u64, u64)> {
        // OCTET_LENGTH counts bytes without reading the text; LENGTH reads it all to count characters.
        Ok(self.conn.query_row(
            "SELECT COUNT(*), COALESCE(SUM(OCTET_LENGTH(raw)),0) + COALESCE(SUM(OCTET_LENGTH(body_html)),0) + COALESCE(SUM(OCTET_LENGTH(body_text)),0) FROM messages",
            [],
            |r| Ok((r.get::<_, i64>(0)?.unsigned_abs(), r.get::<_, i64>(1)?.unsigned_abs())),
        )?)
    }

    /// The average bytes an email takes whose raw form is kept, in one
    /// mailbox or in all; `None` when there is none.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn mail_average(&self, account: Option<&Id>) -> Result<Option<u64>> {
        let average: Option<i64> = self.conn.query_row(
            "SELECT CAST(AVG(OCTET_LENGTH(raw) + OCTET_LENGTH(body_html) + OCTET_LENGTH(body_text)) AS INTEGER)
             FROM messages WHERE raw IS NOT NULL AND (?1 IS NULL OR account=?1)",
            [account.map(Id::as_str)],
            |r| r.get(0),
        )?;
        Ok(average.map(i64::unsigned_abs))
    }

    // ------------------------------------------------------------ outbox

    /// Puts a message in the outbox.
    ///
    /// # Errors
    /// When its account was removed or SQLite fails.
    pub fn queue_mail(&mut self, o: &Outgoing) -> Result<()> {
        if self.is_removed(&o.account)? {
            return Err(StoreError::Removed);
        }
        self.conn.execute(
            "INSERT INTO outbox(id,account,send_at,raw,sender,recipients,draft) VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![o.id, o.account, o.send_at, o.raw, o.sender, o.recipients.join("\n"), o.draft],
        )?;
        Ok(())
    }

    fn outgoing(r: &rusqlite::Row<'_>) -> rusqlite::Result<Outgoing> {
        let recipients: String = r.get(5)?;
        Ok(Outgoing {
            id: r.get(0)?,
            account: r.get(1)?,
            send_at: r.get(2)?,
            raw: r.get(3)?,
            sender: r.get(4)?,
            recipients: recipients.split('\n').filter(|s| !s.is_empty()).map(str::to_owned).collect(),
            draft: r.get(6)?,
        })
    }

    /// Messages due to be sent at `now`.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn due_mail(&self, now: i64) -> Result<Vec<Outgoing>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT id,account,send_at,raw,sender,recipients,draft FROM outbox WHERE send_at<=?1 ORDER BY send_at",
        )?;
        let rows = stmt.query_map([now], Self::outgoing)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Everything in the outbox, soonest first.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn outbox(&self) -> Result<Vec<Outgoing>> {
        let mut stmt =
            self.conn.prepare_cached("SELECT id,account,send_at,raw,sender,recipients,draft FROM outbox ORDER BY send_at")?;
        let rows = stmt.query_map([], Self::outgoing)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Sets when a message in the outbox is sent. Returns whether it was still
    /// there: one that was taken out meanwhile does not come back.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn reschedule_mail(&mut self, id: &str, at: i64) -> Result<bool> {
        Ok(self.conn.execute("UPDATE outbox SET send_at=?2 WHERE id=?1", params![id, at])? > 0)
    }

    /// Takes a message out of the outbox; returns it when it was still there.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn unqueue_mail(&mut self, id: &str) -> Result<Option<Outgoing>> {
        let o = self
            .conn
            .query_row("SELECT id,account,send_at,raw,sender,recipients,draft FROM outbox WHERE id=?1", [id], Self::outgoing)
            .optional()?;
        self.conn.execute("DELETE FROM outbox WHERE id=?1", [id])?;
        Ok(o)
    }
}

#[cfg(test)]
mod tests {
    use timestack_core::mail::{Attachment, Contact, Stack};

    use super::*;

    fn msg(id: &str, folder: &str, subject: &str, date: i64) -> Message {
        Message {
            id: Id::from_string(id),
            account: Id::from_string("A"),
            folder: folder.into(),
            remote: format!("INBOX\n{id}"),
            thread: format!("t-{id}"),
            message_id: String::new(),
            from: Contact { name: "Sam".into(), address: "sam@x.com".into() },
            to: vec![],
            cc: vec![],
            subject: subject.into(),
            snippet: String::new(),
            date,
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
            protection: timestack_core::mail::Protection::Plain,
        }
    }

    #[test]
    fn people_in_mail_and_replies() {
        let mut s = Store::open_in_memory().unwrap();
        let mut a = msg("1", "inbox", "Plans", 10);
        a.from = Contact { name: "Priya Shah".into(), address: "priya@contoso.com".into() };
        a.to = vec![Contact { name: String::new(), address: "ana@x.com".into() }];
        s.put_message(&a, "", "", None).unwrap();
        let mut b = msg("2", "inbox", "More", 11);
        b.from = Contact { name: String::new(), address: "priya@contoso.com".into() };
        s.put_message(&b, "", "", None).unwrap();
        let found = s.mail_people("pri", 8).unwrap();
        assert_eq!(found, vec![("Priya Shah".to_owned(), "priya@contoso.com".to_owned(), 2)], "once, with its name, counted");
        assert!(s.mail_people("100%_", 8).unwrap().is_empty(), "LIKE wildcards are plain text");

        // A follow-up: the email sent is the root of the conversation its replies are in.
        let mut sent = msg("3", "sent", "Slide 3", 20);
        sent.thread = "sent-1@x.com".into();
        sent.message_id = "sent-1@x.com".into();
        s.put_message(&sent, "", "", None).unwrap();
        let account = Id::from_string("A");
        assert!(!s.has_reply(&account, "sent-1@x.com", 15).unwrap(), "the email sent is not a reply");
        let mut copy = msg("5", "inbox", "Slide 3", 21);
        copy.thread = "sent-1@x.com".into();
        copy.message_id = "sent-1@x.com".into();
        s.put_message(&copy, "", "", None).unwrap();
        assert!(!s.has_reply(&account, "sent-1@x.com", 15).unwrap(), "a copy of it in the inbox is not a reply");
        let mut reply = msg("4", "inbox", "Re: Slide 3", 30);
        reply.thread = "sent-1@x.com".into();
        s.put_message(&reply, "", "", None).unwrap();
        assert!(s.has_reply(&account, "sent-1@x.com", 15).unwrap(), "a reply in the conversation");
        assert!(!s.has_reply(&account, "sent-1@x.com", 40).unwrap(), "not one from before it was sent");
        assert!(!s.has_reply(&Id::from_string("B"), "sent-1@x.com", 15).unwrap(), "another mailbox");
        assert!(!s.has_reply(&account, "", 0).unwrap(), "no Message-ID");
    }

    #[test]
    fn search_words_narrow_the_list() {
        let at = |m, d| day_start(jiff::civil::date(2026, m, d)) + 12 * 3_600_000;
        let mut s = Store::open_in_memory().unwrap();
        let mut a = msg("1", "inbox", "Q4 numbers", at(11, 15));
        a.from = Contact { name: "Priya Shah".into(), address: "priya@contoso.com".into() };
        a.cc = vec![Contact { name: "Kim".into(), address: "kim@x.com".into() }];
        s.put_message(&a, "", "Join at https://meet.google.com/abc-defg", None).unwrap();
        let mut b = msg("2", "archive", "Lunch", at(10, 1));
        b.attachments = vec![Attachment { index: 0, name: "menu.pdf".into(), mime: "application/pdf".into(), size: 3 }];
        b.unread = false;
        s.put_message(&b, "", "", None).unwrap();
        s.put_message(&msg("3", "f:Label_7", "Receipt 100%", at(11, 20)), "", "", None).unwrap();

        let ids = |s: &Store, q: &str, folder: &str, named: &[(&str, &str)], space: Option<Vec<String>>| {
            let q = MailQuery {
                folder: folder.into(),
                query: q.into(),
                limit: 50,
                named: named.iter().map(|(n, f)| ((*n).to_owned(), vec![(*f).to_owned()])).collect(),
                space_accounts: space,
                ..MailQuery::default()
            };
            s.messages(&q).unwrap().into_iter().map(|m| m.id.to_string()).collect::<Vec<_>>()
        };
        assert_eq!(ids(&s, "from:priya", "", &[], None), ["1"], "from, by address or name");
        assert_eq!(ids(&s, "to:kim", "", &[], None), ["1"], "to takes cc");
        assert_eq!(ids(&s, "with:kim", "", &[], None), ["1"], "with: from or to");
        assert_eq!(ids(&s, "with:nobody@x.com,priya@contoso.com", "", &[], None), ["1"], "with: any of several");
        assert_eq!(ids(&s, "with:sam@x.com", "", &[], None), ["3", "2"], "with: the sender");
        assert_eq!(ids(&s, "subject:lunch", "", &[], None), ["2"], "subject");
        assert_eq!(ids(&s, "has:file", "", &[], None), ["2"], "files");
        assert_eq!(ids(&s, "has:link", "", &[], None), ["1"], "a meeting link");
        assert_eq!(ids(&s, "is:read", "", &[], None), ["2"], "read");
        assert_eq!(ids(&s, "in:archive", "inbox", &[], None), ["2"], "in: chooses the folder");
        assert_eq!(ids(&s, "in:Receipts", "inbox", &[("receipts", "f:Label_7")], None), ["3"], "a folder of your own");
        assert!(ids(&s, "in:nowhere", "", &[], None).is_empty(), "a folder no account has");
        assert_eq!(ids(&s, "after:2026-11-10", "", &[], None), ["3", "1"], "after");
        assert_eq!(ids(&s, "before:2026-11-10", "", &[], None), ["2"], "before");
        assert_eq!(ids(&s, "from:priya numbers", "", &[], None), ["1"], "a search word and text");
        assert!(ids(&s, "from:priya lunch", "", &[], None).is_empty(), "both must match");
        assert_eq!(ids(&s, "subject:100%", "", &[], None), ["3"], "% is plain text");
        assert!(ids(&s, "subject:1_0", "", &[], None).is_empty(), "_ is plain text");
        assert!(ids(&s, "", "", &[], Some(vec![])).is_empty(), "a space with no mailbox");
        s.put_message(&msg("4", "trash", "Old numbers", at(11, 2)), "", "", None).unwrap();
        assert_eq!(ids(&s, "numbers", "all", &[], None), ["1"], "all: not Spam or Trash");
        assert_eq!(ids(&s, "numbers in:trash", "all", &[], None), ["4"], "unless in: names one");
        assert_eq!(ids(&s, "", "", &[], Some(vec!["A".into()])).len(), 4, "a space's mailboxes");
    }

    #[test]
    fn lists_search_counts_and_outbox() {
        let mut s = Store::open_in_memory().unwrap();
        s.put_message(&msg("1", "inbox", "Lunch on Friday", 3), "<p>hi</p>", "pasta place", None).unwrap();
        let mut news = msg("2", "inbox", "Weekly digest", 2);
        news.stack = Stack::Newsletters;
        s.put_message(&news, "", "", None).unwrap();
        s.put_message(&msg("3", "inbox", "Hello there", 1), "", "", None).unwrap();
        let mut file = msg("4", "archive", "Invoice", 0);
        file.attachments = vec![Attachment { index: 0, name: "a.pdf".into(), mime: "application/pdf".into(), size: 3 }];
        file.unread = false;
        s.put_message(&file, "", "", Some(b"raw")).unwrap();

        let q = |folder: &str| MailQuery { folder: folder.into(), limit: 50, ..MailQuery::default() };
        let ids = |v: Vec<Message>| v.into_iter().map(|m| m.id.to_string()).collect::<Vec<_>>();
        assert_eq!(ids(s.messages(&q("inbox")).unwrap()), ["1", "2", "3"], "inbox, newest first");
        assert_eq!(ids(s.messages(&q("stack:newsletters")).unwrap()), ["2"], "stack");
        assert_eq!(ids(s.messages(&q("files")).unwrap()), ["4"], "files");
        assert_eq!(ids(s.messages(&MailQuery { query: "pasta".into(), ..q("inbox") }).unwrap()), ["1"], "body search");
        let counts = s.mail_counts(&[]).unwrap();
        assert_eq!((counts["inbox"], counts["stack:people"]), (3, 2), "counts");

        let mut pinned = s.message(&Id::from_string("2")).unwrap().unwrap();
        pinned.pinned = true;
        s.update_message(&pinned).unwrap();
        assert_eq!(ids(s.messages(&q("inbox")).unwrap()), ["2", "1", "3"], "pinned first");
        s.put_message(&msg("2", "inbox", "Weekly digest", 2), "", "", None).unwrap();
        assert!(s.message(&Id::from_string("2")).unwrap().unwrap().pinned, "a sync keeps the pin");

        let o = Outgoing {
            id: "o1".into(),
            account: "A".into(),
            send_at: 100,
            sender: "a@x.com".into(),
            recipients: vec!["b@x.com".into()],
            draft: "{}".into(),
            raw: b"raw".to_vec(),
        };
        s.queue_mail(&o).unwrap();
        assert!(s.due_mail(99).unwrap().is_empty(), "not yet");
        assert_eq!(s.due_mail(100).unwrap()[0].recipients, ["b@x.com"], "due");
        assert!(s.unqueue_mail("o1").unwrap().is_some(), "undo takes it back");
        assert!(s.outbox().unwrap().is_empty(), "outbox empty");
        assert_eq!(s.message_raw(&Id::from_string("4")).unwrap().as_deref(), Some(&b"raw"[..]), "raw kept");
    }

    #[test]
    fn folder_counts_give_unread_and_total_by_account() {
        let mut s = Store::open_in_memory().unwrap();
        s.put_message(&msg("1", "inbox", "Lunch", 3), "", "", None).unwrap();
        let mut read = msg("2", "inbox", "Digest", 2);
        read.unread = false;
        read.stack = Stack::Newsletters;
        read.starred = true;
        s.put_message(&read, "", "", None).unwrap();
        let mut later = msg("3", "inbox", "Later", 1);
        later.snoozed = Some(now_ms() + 3_600_000);
        s.put_message(&later, "", "", None).unwrap();
        let mut old = msg("4", "archive", "Invoice", 0);
        old.unread = false;
        s.put_message(&old, "", "", None).unwrap();
        let mut other = msg("5", "inbox", "Other mailbox", 4);
        other.account = Id::from_string("B");
        s.put_message(&other, "", "", None).unwrap();

        let counts = s.folder_counts(&["A".to_owned()]).unwrap();
        let get = |f: &str| counts.iter().find(|c| c.folder == f).map(|c| (c.unread, c.total));
        assert!(counts.iter().all(|c| c.account == "A"), "only the accounts asked for");
        assert_eq!(get("inbox"), Some((1, 2)), "the inbox without the snoozed email");
        assert_eq!(get("stack:people"), Some((1, 1)), "a stack");
        assert_eq!(get("stack:newsletters"), Some((0, 1)), "a stack with nothing unread");
        assert_eq!(get("archive"), Some((0, 1)), "another folder");
        assert_eq!(get("starred"), Some((0, 1)), "starred");
        let all = s.folder_counts(&[]).unwrap();
        assert_eq!(all.iter().filter(|c| c.folder == "inbox").count(), 2, "every kept account when none are named");
    }

    #[test]
    fn copies_of_one_email_are_listed_once() {
        let mut s = Store::open_in_memory().unwrap();
        for id in ["a", "b", "c"] {
            let mut m = msg(id, "inbox", "Report", 5);
            m.message_id = "report@example.com".into();
            m.thread = "report@example.com".into();
            s.put_message(&m, "", "", None).unwrap();
        }
        let q = MailQuery { folder: "inbox".into(), limit: 50, ..MailQuery::default() };
        let listed = s.messages(&q).unwrap();
        assert_eq!(listed.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["a"], "one row, the first copy");
        assert_eq!(s.thread("report@example.com").unwrap().len(), 1, "one email in the conversation");
        assert_eq!(s.mail_counts(&[]).unwrap()["inbox"], 1, "counted once");
        let all = s.with_copies(&[Id::from_string("b")]).unwrap();
        assert_eq!(all.iter().map(Id::as_str).collect::<Vec<_>>(), ["b", "a", "c"], "every copy");
    }

    fn plan(s: &Store, sql: &str) -> String {
        let mut stmt = s.conn.prepare(&format!("EXPLAIN QUERY PLAN {sql}")).unwrap();
        let rows = stmt.query_map([], |r| r.get::<_, String>(3)).unwrap();
        rows.collect::<rusqlite::Result<Vec<String>>>().unwrap().join("; ")
    }

    /// The copy check once read every email of the folder for each row: minutes for a
    /// list or a count in a large mailbox, on the window's thread.
    #[test]
    fn the_copy_check_reads_only_indexes() {
        let s = Store::open_in_memory().unwrap();
        let (clause, _) =
            Store::where_clause(&MailQuery { folder: "inbox".into(), accounts: vec!["A".into()], ..MailQuery::default() }, 0);
        let list = plan(
            &s,
            &format!(
                "SELECT m.data FROM messages m WHERE {} ORDER BY m.pinned DESC, m.date DESC LIMIT 50",
                clause.replace('?', "'x'")
            ),
        );
        assert!(
            list.contains("COVERING INDEX messages_by_mid (account=? AND message_id=? AND folder=? AND id<?)"),
            "list: {list}"
        );
        assert!(!list.contains("messages_by_account (account=? AND folder=?)"), "not the whole folder per row: {list}");
        let counts = plan(
            &s,
            &format!(
                "SELECT folder, stack, COUNT(*) FROM messages m INDEXED BY messages_unread WHERE unread=1 AND muted=0 AND account IN ('A') AND {ONE_COPY} GROUP BY 1, 2"
            ),
        );
        assert!(counts.contains("COVERING INDEX messages_unread"), "counts from the index alone: {counts}");
        assert!(counts.contains("COVERING INDEX messages_by_mid"), "copy check from the index alone: {counts}");
        let thread = plan(
            &s,
            "SELECT data FROM messages m WHERE thread='t' AND NOT EXISTS (SELECT 1 FROM messages d WHERE m.message_id<>'' AND d.account=m.account AND d.message_id=m.message_id AND d.message_id<>'' AND d.thread=m.thread AND d.id<m.id)",
        );
        assert!(thread.contains("messages_by_mid"), "conversation copy check by index: {thread}");
        let copies = plan(&s, &COPIES.replace("?1", "'x'"));
        assert!(copies.contains("messages_by_mid (account=? AND message_id=?)"), "an email's copies by index: {copies}");
    }

    #[test]
    fn pruning_and_the_starred_and_files_lists_use_their_indexes() {
        let s = Store::open_in_memory().unwrap();
        let prune =
            plan(&s, "UPDATE messages SET raw=NULL, body_html='', body_text='' WHERE date<5 AND raw IS NOT NULL AND pinned=0");
        assert!(prune.contains("messages_prune (date<?)"), "only old mail with a body: {prune}");
        for (folder, index) in [("starred", "messages_starred"), ("files", "messages_files")] {
            for mailboxes in [0, 2] {
                let accounts = (0..mailboxes).map(|i| format!("A{i}")).collect();
                let q = MailQuery { folder: folder.into(), accounts, ..MailQuery::default() };
                let (clause, _) = Store::where_clause(&q, 0);
                let list = plan(
                    &s,
                    &format!(
                        "SELECT m.data FROM messages m WHERE {} ORDER BY m.pinned DESC, m.date DESC LIMIT 50",
                        clause.replace('?', "'x'")
                    ),
                );
                assert!(list.contains(index) && !list.contains("TEMP B-TREE"), "{folder}, {mailboxes} mailboxes: {list}");
            }
        }
    }

    /// What Mark all as read takes in: the unread email of the list, and the copies of those.
    #[test]
    fn unread_newsletters_are_only_newsletters() {
        let mut s = Store::open_in_memory().unwrap();
        let mut put = |id: &str, stack: Stack, mid: &str, folder: &str, account: &str| {
            let mut m = msg(id, folder, "Weekly", 5);
            (m.stack, m.message_id, m.account) = (stack, mid.into(), Id::from_string(account));
            s.put_message(&m, "", "", None).unwrap();
        };
        put("n1", Stack::Newsletters, "n1@x", "inbox", "A");
        put("n2", Stack::Newsletters, "", "inbox", "B");
        put("p1", Stack::People, "p1@x", "inbox", "A");
        put("p2", Stack::People, "", "inbox", "B");
        put("u1", Stack::Updates, "u1@x", "inbox", "A");
        // Not in the list: the same stack in another folder, and the same email in another mailbox.
        put("n3", Stack::Newsletters, "n3@x", "archive", "A");
        put("n4", Stack::People, "n1@x", "inbox", "B");
        let q = MailQuery {
            folder: "stack:newsletters".into(),
            accounts: vec!["A".into(), "B".into()],
            unread: true,
            limit: 1000,
            ..MailQuery::default()
        };
        let mut ids: Vec<Id> = s.messages(&q).unwrap().into_iter().map(|m| m.id).collect();
        ids.sort();
        assert_eq!(ids.iter().map(Id::as_str).collect::<Vec<_>>(), ["n1", "n2"], "only the inbox's newsletters");
        let mut all = s.with_copies(&ids).unwrap();
        all.sort();
        assert_eq!(all, ids, "no email of another list or mailbox comes along");
    }

    #[test]
    fn the_average_size_is_of_emails_kept_whole() {
        let mut s = Store::open_in_memory().unwrap();
        assert_eq!(s.mail_average(None).unwrap(), None, "no email");
        for (id, account, raw) in [("1", "A", Some(100)), ("2", "A", Some(300)), ("3", "B", Some(800)), ("4", "B", None)] {
            let mut m = msg(id, "inbox", "Harbor", 5);
            m.account = Id::from_string(account);
            s.put_message(&m, "", "", raw.map(|n| vec![b'x'; n]).as_deref()).unwrap();
        }
        let of = |account: &str| s.mail_average(Some(&Id::from_string(account))).unwrap();
        assert_eq!((of("A"), of("B"), of("C")), (Some(200), Some(800), None), "one without its raw form is left out");
        assert_eq!(s.mail_average(None).unwrap(), Some(400), "all mailboxes");
    }

    /// Counts have no limit, unlike a page of a list, and leave out copies and other mailboxes.
    #[test]
    fn unread_counts_are_exact_past_a_thousand() {
        let mut s = Store::open_in_memory().unwrap();
        let mut put = |id: String, mid: String, account: &str, stack: Stack| {
            let mut m = msg(&id, "inbox", "Weekly", 5);
            (m.stack, m.message_id, m.account) = (stack, mid, Id::from_string(account));
            s.put_message(&m, "", "", None).unwrap();
        };
        for i in 0..1250 {
            put(format!("n{i}"), format!("n{i}@x"), "A", Stack::Newsletters);
        }
        for i in 0..1100 {
            put(format!("p{i}"), String::new(), "B", Stack::People);
        }
        put("n0-copy".into(), "n0@x".into(), "A", Stack::Newsletters);
        let count = |accounts: &[&str], list: &str| {
            let accounts: Vec<String> = accounts.iter().map(|a| (*a).to_owned()).collect();
            s.mail_counts(&accounts).unwrap().get(list).copied().unwrap_or_default()
        };
        assert_eq!(count(&[], "inbox"), 2350, "every mailbox, and the copy once");
        assert_eq!([count(&["A"], "inbox"), count(&["B"], "inbox")], [1250, 1100], "each mailbox alone");
        assert_eq!(count(&["A", "B"], "stack:newsletters"), 1250, "one stack");
    }

    /// A record read before a slow request and written back after it must not undo what
    /// happened meanwhile.
    #[test]
    fn a_late_write_keeps_changes_made_meanwhile() {
        let mut s = Store::open_in_memory().unwrap();
        let read_early = s.put_message(&msg("1", "inbox", "Harbor", 5), "", "", None).unwrap();
        let mut meanwhile = read_early.clone();
        (meanwhile.starred, meanwhile.folder) = (true, "archive".into());
        s.update_message(&meanwhile).unwrap();
        let ids = [read_early.id, Id::from_string("gone")];
        assert_eq!(s.change_messages(&ids, |m| m.unread = false).unwrap(), 1, "one changed, the one that is gone left alone");
        let now = s.message(&ids[0]).unwrap().unwrap();
        assert_eq!(
            (now.unread, now.starred, now.folder.as_str()),
            (false, true, "archive"),
            "read, and still starred and archived"
        );
        assert_eq!(s.change_messages(&ids, |m| m.unread = false).unwrap(), 0, "already read: nothing written");
        assert!(!s.mail_counts(&[]).unwrap().contains_key("archive"), "the indexed column changed too");
    }

    /// Marking an email writes its marks, not its attachments again; and every reader
    /// sees the marks, also after a later change that writes the whole record.
    #[test]
    fn marking_writes_little_and_every_reader_sees_it() {
        let dir = std::env::temp_dir().join(format!("timestack-test-{}", Id::generate().unwrap()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = Store::open(&dir.join("t.db")).unwrap();
        s.put_message(&msg("big", "inbox", "Scans", 5), "", "", Some(&vec![7u8; 4 * 1024 * 1024])).unwrap();
        s.conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(())).unwrap();
        let id = Id::from_string("big");
        s.change_messages(std::slice::from_ref(&id), |m| (m.unread, m.starred) = (false, true)).unwrap();
        let written = std::fs::metadata(dir.join("t.db-wal")).map_or(0, |m| m.len());
        assert!(written < 200_000, "{written} bytes written to mark an email of 4 MB");
        assert_eq!(s.message_raw(&id).unwrap().map(|r| r.len()), Some(4 * 1024 * 1024), "its raw form whole");
        let marks = |m: &Message| (m.unread, m.starred);
        let q = MailQuery { folder: "inbox".into(), limit: 50, ..MailQuery::default() };
        assert_eq!(s.message(&id).unwrap().as_ref().map(marks), Some((false, true)), "one email");
        assert_eq!(s.messages(&q).unwrap().iter().map(marks).collect::<Vec<_>>(), [(false, true)], "a list");
        assert_eq!(s.thread("t-big").unwrap().iter().map(marks).collect::<Vec<_>>(), [(false, true)], "a conversation");
        s.change_messages(std::slice::from_ref(&id), |m| m.pinned = true).unwrap();
        let now = s.message(&id).unwrap().unwrap();
        assert_eq!((now.pinned, now.unread, now.starred), (true, false, true), "marks kept by a later change");
        drop(s);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn has_a_date_is_a_filter_of_its_own() {
        let mut s = Store::open_in_memory().unwrap();
        let mut dated = msg("dated", "inbox", "Dinner on Friday", 5);
        dated.suggestion = Some(timestack_core::mail::Suggestion {
            kind: "due".into(),
            title: "Dinner".into(),
            date: "2026-12-04".into(),
            start: None,
            end: None,
            location: String::new(),
            uid: String::new(),
            organizer: String::new(),
        });
        s.put_message(&dated, "", "", None).unwrap();
        s.put_message(&msg("plain", "inbox", "Hello", 6), "", "", None).unwrap();
        let q = MailQuery { folder: "inbox".into(), plan: true, limit: 50, ..MailQuery::default() };
        let listed = s.messages(&q).unwrap();
        assert_eq!(listed.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["dated"], "only the one with a date");
    }

    #[test]
    fn a_moved_email_keeps_what_was_set_on_it_under_its_new_id() {
        let mut s = Store::open_in_memory().unwrap();
        let id = Id::from_string;
        let mut m = msg("old", "inbox", "Harbor", 5);
        (m.pinned, m.snoozed) = (true, Some(99));
        s.put_message(&m, "<p>boats</p>", "boats", Some(b"raw")).unwrap();
        s.move_message(&id("old"), &id("new"), "Archive\n9", "archive").unwrap();
        assert_eq!(s.message(&id("old")).unwrap(), None, "no longer under its old ID");
        let moved = Message { id: id("new"), folder: "archive".into(), remote: "Archive\n9".into(), ..m.clone() };
        assert_eq!(s.message(&id("new")).unwrap(), Some(moved.clone()), "all else is kept");
        assert_eq!(s.message_raw(&id("new")).unwrap().as_deref(), Some(&b"raw"[..]), "its raw form too");
        let search = MailQuery { query: "boats".into(), limit: 5, ..MailQuery::default() };
        assert_eq!(s.messages(&search).unwrap(), [moved], "the search still finds it");

        // A sync read it in the inbox, with newer flags, before the move back was kept here.
        let mut read = msg("again", "inbox", "Harbor", 5);
        (read.remote, read.unread) = ("INBOX\n12".into(), false);
        s.put_message(&read, "<p>boats</p>", "boats", Some(b"raw")).unwrap();
        s.move_message(&id("new"), &id("again"), "INBOX\n12", "inbox").unwrap();
        assert_eq!(s.message(&id("new")).unwrap(), None, "one record is left");
        let both = Message { pinned: true, snoozed: Some(99), ..read };
        assert_eq!(s.message(&id("again")).unwrap(), Some(both), "its flags, and what was set on the other");
        assert_eq!(s.messages(&search).unwrap().len(), 1, "found once");
        s.move_message(&id("gone"), &id("again"), "x", "trash").unwrap();
        assert_eq!(s.message(&id("again")).unwrap().unwrap().folder, "inbox", "one that is gone changes nothing");
    }

    #[test]
    fn places_carry_the_flags_and_sizes_count_bytes() {
        let mut s = Store::open_in_memory().unwrap();
        let mut m = msg("1", "inbox", "Harbor", 5);
        m.starred = true;
        s.put_message(&m, "<p>é</p>", "é", Some(b"raw")).unwrap();
        let place = |unread, starred| Place { id: m.id.clone(), remote: "INBOX\n1".into(), unread, starred };
        assert_eq!(s.message_places(&m.account, "inbox").unwrap(), [place(true, true)], "as stored");
        let mut changed = m.clone();
        (changed.unread, changed.starred) = (false, false);
        s.update_message(&changed).unwrap();
        assert_eq!(s.message_places(&m.account, "inbox").unwrap(), [place(false, false)], "as changed");
        assert_eq!(s.mail_size().unwrap(), (1, 3 + 9 + 2), "bytes, not characters");
    }

    /// Lists read the small columns, which come before the bodies and raw form: an email with
    /// large attachments costs a list no more than any other.
    #[test]
    fn large_emails_are_listed_and_kept_whole() {
        let mut s = Store::open_in_memory().unwrap();
        let cols: Vec<String> = s
            .conn
            .prepare("SELECT name FROM pragma_table_info('messages')")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        let at = |c: &str| cols.iter().position(|x| x == c).unwrap();
        for small in ["data", "message_id", "folder", "account", "id"] {
            assert!(
                at(small) < at("body_text") && at(small) < at("body_html") && at(small) < at("raw"),
                "{small} before the large columns: {cols:?}"
            );
        }
        let big = vec![7u8; 8 * 1024 * 1024];
        let html = "<p>quarterly</p>".repeat(100_000);
        let mut m = msg("big", "inbox", "Scans", 9);
        m.message_id = "scans@example.com".into();
        m.attachments = vec![Attachment { index: 0, name: "scan.pdf".into(), mime: "application/pdf".into(), size: big.len() }];
        s.put_message(&m, &html, "quarterly scans", Some(&big)).unwrap();
        s.put_message(&msg("small", "inbox", "Lunch", 8), "", "", None).unwrap();
        let q = MailQuery { folder: "inbox".into(), limit: 50, ..MailQuery::default() };
        assert_eq!(s.messages(&q).unwrap().iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["big", "small"], "both listed");
        assert_eq!(s.mail_counts(&[]).unwrap()["inbox"], 2, "both counted");
        assert_eq!(s.message_raw(&Id::from_string("big")).unwrap().map(|r| r.len()), Some(big.len()), "raw form whole");
        assert_eq!(s.message_body(&Id::from_string("big")).unwrap().map(|(h, _)| h.len()), Some(html.len()), "body whole");
        let found = s.messages(&MailQuery { query: "quarterly".into(), ..q }).unwrap();
        assert_eq!(found.len(), 1, "found by its body");
    }
}
