//! TimeStack's local database.
//!
//! Every record carries an `updated` time, the device that changed it, and
//! a `deleted` mark instead of being erased; every write also adds a row to
//! the change log.
//!
//! Feature doc: docs/features/01-foundation.md

pub mod backup;
pub mod crypt;
mod mail;
mod removed;
mod schema;

pub use crypt::{DbKey, FileState};
pub use mail::{FolderCount, MailQuery, Outgoing, Place};
pub use removed::{Log, LogCopier, RemovedMail};
pub use schema::Upgrade;

use std::path::Path;

use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde::de::DeserializeOwned;
use timestack_core::contact::Person;
use timestack_core::followup::FollowUp;
use timestack_core::id::RandomError;
use timestack_core::item::local_calendar;
use timestack_core::mail::OwnKey;
use timestack_core::recur::{self, Rule};
use timestack_core::space::default_spaces;
use timestack_core::{
    Account, Calendar, CalendarId, Countdown, DoneTask, FocusSession, Habit, Icon, Id, Item, Scope, Source, Space, SpaceId,
    now_ms,
};

/// What can go wrong with the database.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// SQLite reported an error.
    #[error("database: {0}")]
    Sql(#[from] rusqlite::Error),
    /// A stored record could not be read or written as JSON.
    #[error("record: {0}")]
    Json(#[from] serde_json::Error),
    /// No random source for a new ID.
    #[error("no random source: {0}")]
    Random(#[from] RandomError),
    /// The database was written by a newer TimeStack.
    #[error("the database is from a newer TimeStack (schema {0})")]
    TooNew(i64),
    /// The thing to change does not exist.
    #[error("{0} not found")]
    NotFound(String),
    /// The account an email is for was removed: nothing more is kept for it.
    #[error("the account was removed")]
    Removed,
    /// A backup could not be opened: wrong password, or not a backup.
    #[error("{0}")]
    Backup(String),
    /// The database key is wrong or missing, or encrypting the file failed.
    #[error("encryption: {0}")]
    Key(String),
}

/// Result of a store call.
pub type Result<T> = std::result::Result<T, StoreError>;

/// Kinds of records kept in the `records` table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Space,
    Calendar,
    Habit,
    Countdown,
    Account,
    Focus,
    Person,
    FollowUp,
    OwnKey,
}

impl Kind {
    const fn name(self) -> &'static str {
        match self {
            Self::Space => "space",
            Self::Calendar => "calendar",
            Self::Habit => "habit",
            Self::Countdown => "countdown",
            Self::Account => "account",
            Self::Focus => "focus",
            Self::Person => "person",
            Self::FollowUp => "followup",
            Self::OwnKey => "ownkey",
        }
    }
}

/// One entry of the change log.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    /// Order of the change on this device.
    pub seq: i64,
    /// What changed: `item`, `space`, `settings`…
    pub entity: String,
    /// The record's ID.
    pub id: String,
    /// `put` or `delete`.
    pub op: String,
    /// When, in Unix milliseconds.
    pub at: i64,
    /// The device that made the change.
    pub device: String,
}

fn read_all<T: DeserializeOwned>(rows: impl Iterator<Item = rusqlite::Result<String>>) -> Result<Vec<T>> {
    let mut out = Vec::new();
    for row in rows {
        out.push(serde_json::from_str(&row?)?);
    }
    Ok(out)
}

fn write_item(tx: &rusqlite::Transaction<'_>, item: &Item, data: &str, device: &str) -> Result<()> {
    tx.execute(
        "INSERT INTO items(id,date,end_date,start,calendar,space,kind,title,notes,location,data,updated,device,deleted,recurring)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,0,?14)
         ON CONFLICT(id) DO UPDATE SET date=excluded.date, end_date=excluded.end_date, start=excluded.start,
           calendar=excluded.calendar, space=excluded.space, kind=excluded.kind, title=excluded.title,
           notes=excluded.notes, location=excluded.location, data=excluded.data, updated=excluded.updated,
           device=excluded.device, deleted=0, recurring=excluded.recurring",
        params![
            item.id.as_str(),
            item.date.to_string(),
            item.end_date.map(|d| d.to_string()),
            item.start,
            item.calendar.as_str(),
            item.space.as_ref().map(SpaceId::as_str),
            item.kind.name(),
            item.title,
            item.notes,
            item.location,
            data,
            item.updated,
            device,
            i64::from(item.repeat.is_some()),
        ],
    )?;
    Ok(())
}

/// The times of a repeating item between two days. Each time has the ID
/// `<series>@<day>` and points back to its series.
fn expand(series: &Item, from: Date, to: Date) -> Vec<Item> {
    let Some(rule) = series.repeat.as_deref().and_then(|r| Rule::parse(r).ok()) else {
        return vec![series.clone()];
    };
    let span = series.end_date.map_or(0, |e| (e - series.date).get_days());
    let first = from.saturating_sub(jiff::Span::new().days(i64::from(span)));
    rule.days(series.date, first, to, &series.skip, 1000)
        .into_iter()
        .map(|day| {
            let mut it = series.clone();
            it.id = Id::from_string(format!("{}@{day}", series.id));
            it.series = Some(series.id.clone());
            it.done = series.done || series.done_on.contains(&day);
            it.done_on = Vec::new();
            it.date = day;
            it.end_date = series.end_date.map(|_| day.saturating_add(jiff::Span::new().days(i64::from(span))));
            it
        })
        .collect()
}

/// The ID of the Birthdays calendar (docs/features/38-contacts.md).
pub const BIRTHDAYS: &str = "birthdays";

/// The Birthdays calendar: the address book's birthdays, read-only.
#[must_use]
pub fn birthdays_calendar() -> Calendar {
    Calendar {
        id: CalendarId::new(BIRTHDAYS),
        name: "Birthdays".to_owned(),
        source: Source::Local,
        account: String::new(),
        color: None,
        space: None,
        visible: true,
        read_only: true,
        remote: String::new(),
        invites: false,
    }
}

/// The database.
pub struct Store {
    conn: Connection,
    device: String,
}

impl Store {
    /// Opens or creates the database at `path` and brings its schema up to date.
    ///
    /// # Errors
    /// When the file cannot be opened, is from a newer version, or a migration fails.
    pub fn open(path: &Path) -> Result<Self> {
        Self::open_watched(path, None, &mut |_| {})
    }

    /// Opens the database at `path` as [`Store::open`], or with `key` as
    /// [`Store::open_encrypted`], telling `watch` how a long schema upgrade goes
    /// (the mail table's rebuild and the compaction after it).
    ///
    /// # Errors
    /// As for [`Store::open`] and [`Store::open_encrypted`].
    pub fn open_watched(path: &Path, key: Option<&DbKey>, watch: &mut dyn FnMut(Upgrade)) -> Result<Self> {
        let conn = match key {
            Some(key) => {
                if crypt::file_state(path)? == FileState::Plain {
                    return Err(StoreError::Key("the database is not encrypted yet".into()));
                }
                let conn = Connection::open(path)?;
                crypt::apply_key(&conn, key)?;
                conn
            }
            None => Connection::open(path)?,
        };
        Self::init(conn, watch)
    }

    /// Opens or creates the encrypted database at `path` with `key`, and
    /// brings its schema up to date. A new file is created encrypted.
    ///
    /// # Errors
    /// When the key does not open the file, the file is an unencrypted one
    /// (convert it with [`crypt::encrypt_file`] first), or as for [`Store::open`].
    pub fn open_encrypted(path: &Path, key: &DbKey) -> Result<Self> {
        Self::open_watched(path, Some(key), &mut |_| {})
    }

    /// A database in memory, for tests and the sample build.
    ///
    /// # Errors
    /// When SQLite cannot start or a migration fails.
    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?, &mut |_| {})
    }

    fn init(mut conn: Connection, watch: &mut dyn FnMut(Upgrade)) -> Result<Self> {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        // With WAL, NORMAL keeps the file consistent through a crash or
        // power loss and syncs to disk at checkpoints instead of on every
        // commit; at worst the last moments of writes are rolled back.
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        let fresh = schema::migrate(&mut conn, watch)?;
        let stored: Option<String> = conn.query_row("SELECT value FROM meta WHERE key='device'", [], |r| r.get(0)).optional()?;
        let device = if let Some(d) = stored {
            d
        } else {
            let d = Id::generate()?.to_string();
            conn.execute("INSERT INTO meta(key,value) VALUES('device',?1)", [&d])?;
            d
        };
        let mut store = Self { conn, device };
        if fresh {
            for s in default_spaces() {
                store.put_space(&s)?;
            }
            store.put_calendar(&local_calendar())?;
        }
        Ok(store)
    }

    /// This device's ID.
    #[must_use]
    pub fn device(&self) -> &str {
        &self.device
    }

    /// The schema version.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn schema_version(&self) -> Result<i64> {
        Ok(self.conn.pragma_query_value(None, "user_version", |r| r.get(0))?)
    }

    fn log(&self, entity: &str, id: &str, op: &str, data: Option<&str>) -> Result<()> {
        self.conn.execute(
            "INSERT INTO change_log(entity,id,op,at,device,data) VALUES(?1,?2,?3,?4,?5,?6)",
            params![entity, id, op, now_ms(), self.device, data],
        )?;
        Ok(())
    }

    // ------------------------------------------------------------ records

    fn put_record<T: Serialize>(&mut self, kind: Kind, id: &str, value: &T) -> Result<()> {
        let data = serde_json::to_string(value)?;
        let next: i64 =
            self.conn.query_row("SELECT COALESCE(MAX(position),-1)+1 FROM records WHERE kind=?1", [kind.name()], |r| r.get(0))?;
        let at = now_ms();
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO records(kind,id,data,position,updated,device,deleted) VALUES(?1,?2,?3,?4,?5,?6,0)
             ON CONFLICT(kind,id) DO UPDATE SET data=excluded.data, updated=excluded.updated,
               device=excluded.device, deleted=0",
            params![kind.name(), id, data, next, at, self.device],
        )?;
        tx.execute(
            "INSERT INTO change_log(entity,id,op,at,device,data) VALUES(?1,?2,'put',?3,?4,?5)",
            params![kind.name(), id, at, self.device, data],
        )?;
        tx.commit()?;
        Ok(())
    }

    fn records<T: DeserializeOwned>(&self, kind: Kind) -> Result<Vec<T>> {
        let mut stmt = self.conn.prepare_cached("SELECT data FROM records WHERE kind=?1 AND deleted=0 ORDER BY position, id")?;
        let rows = stmt.query_map([kind.name()], |r| r.get::<_, String>(0))?;
        read_all(rows)
    }

    fn delete_record(&self, kind: Kind, id: &str) -> Result<()> {
        let n = self.conn.execute(
            "UPDATE records SET deleted=1, updated=?3, device=?4 WHERE kind=?1 AND id=?2 AND deleted=0",
            params![kind.name(), id, now_ms(), self.device],
        )?;
        if n == 0 {
            return Err(StoreError::NotFound(format!("{} {id}", kind.name())));
        }
        self.log(kind.name(), id, "delete", None)
    }

    // ------------------------------------------------------------ spaces

    /// Spaces in their order.
    ///
    /// # Errors
    /// When SQLite fails or a record cannot be read.
    pub fn spaces(&self) -> Result<Vec<Space>> {
        self.records(Kind::Space)
    }

    /// Adds a space at the end, or changes one in place.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn put_space(&mut self, space: &Space) -> Result<()> {
        self.put_record(Kind::Space, space.id.as_str(), space)
    }

    /// Deletes a space. Items and calendars of that space keep their data
    /// and show under All.
    ///
    /// # Errors
    /// When the space does not exist or SQLite fails.
    pub fn delete_space(&mut self, id: &SpaceId) -> Result<()> {
        self.delete_record(Kind::Space, id.as_str())
    }

    /// Puts the spaces in the given order.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn reorder_spaces(&mut self, ids: &[SpaceId]) -> Result<()> {
        let at = now_ms();
        let tx = self.conn.transaction()?;
        for (pos, id) in ids.iter().enumerate() {
            let pos = i64::try_from(pos).unwrap_or(i64::MAX);
            tx.execute(
                "UPDATE records SET position=?3, updated=?4, device=?5 WHERE kind=?1 AND id=?2",
                params![Kind::Space.name(), id.as_str(), pos, at, self.device],
            )?;
        }
        tx.commit()?;
        self.log("space-order", "spaces", "put", Some(&serde_json::to_string(ids)?))
    }

    // ------------------------------------------------------------ calendars, habits, countdowns

    /// Calendars.
    ///
    /// # Errors
    /// When SQLite fails or a record cannot be read.
    pub fn calendars(&self) -> Result<Vec<Calendar>> {
        self.records(Kind::Calendar)
    }

    /// Adds or changes a calendar.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn put_calendar(&mut self, cal: &Calendar) -> Result<()> {
        self.put_record(Kind::Calendar, cal.id.as_str(), cal)
    }

    /// Habits.
    ///
    /// # Errors
    /// When SQLite fails or a record cannot be read.
    pub fn habits(&self) -> Result<Vec<Habit>> {
        self.records(Kind::Habit)
    }

    /// Adds or changes a habit.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn put_habit(&mut self, habit: &Habit) -> Result<()> {
        self.put_record(Kind::Habit, habit.id.as_str(), habit)
    }

    /// Deletes a habit.
    ///
    /// # Errors
    /// When it does not exist or SQLite fails.
    pub fn delete_habit(&mut self, id: &Id) -> Result<()> {
        self.delete_record(Kind::Habit, id.as_str())
    }

    /// Focus sessions, oldest first (docs/features/37-progress.md).
    ///
    /// # Errors
    /// When SQLite fails or a record cannot be read.
    pub fn focus_sessions(&self) -> Result<Vec<FocusSession>> {
        let mut all: Vec<FocusSession> = self.records(Kind::Focus)?;
        all.sort_by(|a, b| a.date.cmp(&b.date).then_with(|| a.id.cmp(&b.id)));
        Ok(all)
    }

    /// Adds or changes a focus session.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn put_focus(&mut self, session: &FocusSession) -> Result<()> {
        self.put_record(Kind::Focus, session.id.as_str(), session)
    }

    /// Every task that was checked off: its day, space and calendar. Each
    /// time of a repeating task counts.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn done_tasks(&self) -> Result<Vec<DoneTask>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT date, space, calendar, COALESCE(json_extract(data,'$.done'),0)=1, json_extract(data,'$.doneOn') FROM items
             WHERE deleted=0 AND kind='task' AND (json_extract(data,'$.done')=1 OR json_array_length(data,'$.doneOn')>0)",
        )?;
        let rows = stmt.query_map([], |r| {
            let place = (r.get::<_, Option<String>>(1)?, r.get::<_, String>(2)?);
            Ok((r.get::<_, String>(0)?, place, r.get::<_, bool>(3)?, r.get::<_, Option<String>>(4)?))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (date, (space, calendar), done, days) = row?;
            let mut dates: Vec<Date> = days.and_then(|d| serde_json::from_str(&d).ok()).unwrap_or_default();
            if done && let Ok(date) = date.parse::<Date>() {
                dates.push(date);
            }
            out.extend(dates.into_iter().map(|date| DoneTask {
                date,
                space: space.clone().map(SpaceId::new),
                calendar: CalendarId::new(calendar.clone()),
            }));
        }
        out.sort_by_key(|t| t.date);
        Ok(out)
    }

    /// Countdowns, soonest first.
    ///
    /// # Errors
    /// When SQLite fails or a record cannot be read.
    pub fn countdowns(&self) -> Result<Vec<Countdown>> {
        let mut all: Vec<Countdown> = self.records(Kind::Countdown)?;
        all.sort_by_key(|c| c.date);
        Ok(all)
    }

    /// Adds or changes a countdown.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn put_countdown(&mut self, c: &Countdown) -> Result<()> {
        self.put_record(Kind::Countdown, c.id.as_str(), c)
    }

    /// Deletes a countdown.
    ///
    /// # Errors
    /// When it does not exist or SQLite fails.
    pub fn delete_countdown(&mut self, id: &Id) -> Result<()> {
        self.delete_record(Kind::Countdown, id.as_str())
    }

    // ------------------------------------------------------------ people (docs/features/38-contacts.md)

    /// Everyone in the address book: favorites first, then by name.
    ///
    /// # Errors
    /// When SQLite fails or a record cannot be read.
    pub fn people(&self) -> Result<Vec<Person>> {
        let mut all: Vec<Person> = self.records(Kind::Person)?;
        all.sort_by_cached_key(|p| (!p.favorite, p.name.to_lowercase()));
        Ok(all)
    }

    /// One person.
    ///
    /// # Errors
    /// When SQLite fails or the record cannot be read.
    pub fn person(&self, id: &Id) -> Result<Option<Person>> {
        let row: Option<String> = self
            .conn
            .query_row(
                "SELECT data FROM records WHERE kind=?1 AND id=?2 AND deleted=0",
                params![Kind::Person.name(), id.as_str()],
                |r| r.get(0),
            )
            .optional()?;
        Ok(row.map(|d| serde_json::from_str(&d)).transpose()?)
    }

    /// Adds or changes a person, stamping the time; the Birthdays calendar is
    /// made the first time someone has a birthday.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn put_person(&mut self, person: &Person) -> Result<Person> {
        let mut p = person.clone();
        p.updated = now_ms();
        self.put_record(Kind::Person, p.id.as_str(), &p)?;
        if p.birthday.is_some() && !self.calendars()?.iter().any(|c| c.id.as_str() == BIRTHDAYS) {
            self.put_calendar(&birthdays_calendar())?;
        }
        Ok(p)
    }

    /// Deletes a person.
    ///
    /// # Errors
    /// When they do not exist or SQLite fails.
    pub fn delete_person(&mut self, id: &Id) -> Result<()> {
        self.delete_record(Kind::Person, id.as_str())
    }

    /// The birthdays of the address book between two days, as all-day events
    /// of the Birthdays calendar: "Sam Lee's birthday", or "Sam Lee turns 40"
    /// when the year of birth is known.
    fn birthdays_between(&self, from: Date, to: Date) -> Result<Vec<Item>> {
        let people: Vec<Person> = self.records(Kind::Person)?;
        let mut out = Vec::new();
        for p in people {
            let Some(b) = p.birthday else { continue };
            for year in from.year()..=to.year() {
                let Some(day) = b.in_year(year) else { continue };
                if day < from || day > to {
                    continue;
                }
                let title = match b.age_in(year) {
                    Some(age) => format!("{} turns {age}", p.name),
                    None => format!("{}'s birthday", p.name),
                };
                let mut it =
                    Item::new(Id::from_string(format!("birthday:{}@{day}", p.id)), title, CalendarId::new(BIRTHDAYS), day);
                it.icon = Icon::Star;
                it.series = Some(Id::from_string(format!("birthday:{}", p.id)));
                out.push(it);
            }
        }
        Ok(out)
    }

    // ------------------------------------------------------------ follow-ups (docs/features/39-follow-ups.md)

    /// Every follow-up, soonest due first.
    ///
    /// # Errors
    /// When SQLite fails or a record cannot be read.
    pub fn follow_ups(&self) -> Result<Vec<FollowUp>> {
        let mut all: Vec<FollowUp> = self.records(Kind::FollowUp)?;
        all.sort_by_key(|f| f.due);
        Ok(all)
    }

    /// Adds or changes a follow-up.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn put_follow_up(&mut self, f: &FollowUp) -> Result<()> {
        self.put_record(Kind::FollowUp, f.id.as_str(), f)
    }

    /// Whether a reply to an email came: a message of the account, not in
    /// Sent or Drafts, dated after `since`, in its conversation. A reply's
    /// conversation is the first of its References, else its In-Reply-To:
    /// the email sent, for a reply to it. A copy of the email itself (sent to
    /// yourself, or through a list you are on) is not a reply. Read through
    /// the conversation index.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn has_reply(&self, account: &Id, message_id: &str, since: i64) -> Result<bool> {
        if message_id.is_empty() {
            return Ok(false);
        }
        let found: Option<i64> = self
            .conn
            .query_row(
                "SELECT 1 FROM messages WHERE thread=?2 AND account=?1 AND folder NOT IN ('sent','drafts') AND date>=?3
                 AND message_id<>?2 LIMIT 1",
                params![account.as_str(), message_id, since],
                |r| r.get(0),
            )
            .optional()?;
        Ok(found.is_some())
    }

    // ------------------------------------------------------------ own OpenPGP keys (docs/features/43-encrypted-email.md)

    /// Your own OpenPGP keys.
    ///
    /// # Errors
    /// When SQLite fails or a record cannot be read.
    pub fn own_keys(&self) -> Result<Vec<OwnKey>> {
        self.records(Kind::OwnKey)
    }

    /// Adds or changes one of your keys.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn put_own_key(&mut self, key: &OwnKey) -> Result<()> {
        self.put_record(Kind::OwnKey, key.id.as_str(), key)
    }

    /// Deletes one of your keys.
    ///
    /// # Errors
    /// When it does not exist or SQLite fails.
    pub fn delete_own_key(&mut self, id: &Id) -> Result<()> {
        self.delete_record(Kind::OwnKey, id.as_str())
    }

    // ------------------------------------------------------------ accounts

    /// Accounts.
    ///
    /// # Errors
    /// When SQLite fails or a record cannot be read.
    pub fn accounts(&self) -> Result<Vec<Account>> {
        self.records(Kind::Account)
    }

    /// Adds or changes an account.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn put_account(&mut self, account: &Account) -> Result<()> {
        removed::cancel(&self.conn, account.id.as_str())?;
        self.put_record(Kind::Account, account.id.as_str(), account)
    }

    /// Records a sync result on an account without logging it for device
    /// sync (it changes every few minutes).
    ///
    /// # Errors
    /// When SQLite fails or the account cannot be read.
    pub fn set_account_status(&mut self, account: &Account) -> Result<()> {
        let data = serde_json::to_string(account)?;
        self.conn.execute(
            "UPDATE records SET data=?3 WHERE kind=?1 AND id=?2 AND deleted=0",
            params![Kind::Account.name(), account.id.as_str(), data],
        )?;
        Ok(())
    }

    /// Writes an item a provider owns without a change-log row.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn put_item_quiet(&mut self, item: &Item) -> Result<()> {
        let data = serde_json::to_string(item)?;
        let tx = self.conn.transaction()?;
        write_item(&tx, item, &data, &self.device)?;
        tx.commit()?;
        Ok(())
    }

    /// Deletes an item a provider owns without logging it.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn delete_item_quiet(&mut self, id: &Id) -> Result<()> {
        self.conn.execute("UPDATE items SET deleted=1, updated=?2 WHERE id=?1", params![id.as_str(), now_ms()])?;
        Ok(())
    }

    /// A value TimeStack keeps for itself, such as a sync position.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn meta(&self, key: &str) -> Result<Option<String>> {
        Ok(self.conn.query_row("SELECT value FROM meta WHERE key=?1", [key], |r| r.get(0)).optional()?)
    }

    /// The values TimeStack keeps for itself whose keys start with `prefix`,
    /// with their keys, in key order.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn meta_prefixed(&self, prefix: &str) -> Result<Vec<(String, String)>> {
        let mut st = self.conn.prepare("SELECT key, value FROM meta WHERE substr(key, 1, length(?1)) = ?1 ORDER BY key")?;
        let rows = st.query_map([prefix], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Keeps a value for TimeStack itself; `None` removes it. Not logged.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn set_meta(&mut self, key: &str, value: Option<&str>) -> Result<()> {
        match value {
            Some(v) => self.conn.execute(
                "INSERT INTO meta(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
                params![key, v],
            )?,
            None => self.conn.execute("DELETE FROM meta WHERE key=?1", [key])?,
        };
        Ok(())
    }

    /// Removes an account with its calendars and their items, its follow-ups
    /// and what it had to send, and orders its email to be deleted by
    /// [`Store::erase_some`]: all of it or none. No list shows the email
    /// after this. The calendar IDs of an account start with its ID.
    ///
    /// # Errors
    /// When the account does not exist or SQLite fails.
    pub fn delete_account(&mut self, id: &Id) -> Result<()> {
        let prefix = format!("{id}:");
        let cals: Vec<Calendar> = self.calendars()?.into_iter().filter(|c| c.id.as_str().starts_with(&prefix)).collect();
        let follow_ups: Vec<FollowUp> = self.follow_ups()?.into_iter().filter(|f| &f.account == id).collect();
        let tx = self.conn.unchecked_transaction()?;
        self.delete_record(Kind::Account, id.as_str())?;
        for c in cals {
            self.delete_record(Kind::Calendar, c.id.as_str())?;
            // Through the calendar's index, which has only items that are not deleted.
            tx.execute(
                "UPDATE items SET deleted=1, updated=?2 WHERE calendar=?1 AND deleted=0",
                params![c.id.as_str(), now_ms()],
            )?;
        }
        for f in follow_ups {
            self.delete_record(Kind::FollowUp, f.id.as_str())?;
        }
        removed::order(&tx, id.as_str())?;
        tx.commit()?;
        Ok(())
    }

    // ------------------------------------------------------------ items

    /// Adds or changes an item, stamps its `updated` time and returns it.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn put_item(&mut self, item: &Item) -> Result<Item> {
        let mut item = item.clone();
        // One time of a repeating item is saved as the item that repeats;
        // only its own day is checked off or opened again.
        if let Some(series) = item.series.take()
            && let Some(master) = self.item(&series)?
        {
            let day = recur::day_of(&item.id).unwrap_or(item.date);
            item = recur::change_all(&master, day, &item);
        }
        item.updated = now_ms();
        let data = serde_json::to_string(&item)?;
        let tx = self.conn.transaction()?;
        write_item(&tx, &item, &data, &self.device)?;
        tx.execute(
            "INSERT INTO change_log(entity,id,op,at,device,data) VALUES('item',?1,'put',?2,?3,?4)",
            params![item.id.as_str(), item.updated, self.device, data],
        )?;
        tx.commit()?;
        Ok(item)
    }

    /// Saves a change to one time of an item that repeats here, for the
    /// times in `scope`. A change to a part of them makes a new item, with
    /// the ID `id`. Returns the changed item.
    ///
    /// # Errors
    /// When `change` is no time of a repeating item, or SQLite fails.
    pub fn change_times(&mut self, change: &Item, scope: Scope, id: Id) -> Result<Item> {
        let (master, day) = self.time_of(&change.id)?;
        let (kept, changed) = recur::split(&master, day, change, scope, id);
        // The new one first: a failure in between shows a time twice, and loses none.
        let saved = self.put_item(&changed)?;
        if let Some(kept) = kept {
            self.put_item(&kept)?;
        }
        Ok(saved)
    }

    /// Deletes the times in `scope` of an item that repeats here; `id` is
    /// that of one of its times (`<series>@<day>`).
    ///
    /// # Errors
    /// When `id` is no time of a repeating item, or SQLite fails.
    pub fn delete_times(&mut self, id: &Id, scope: Scope) -> Result<()> {
        let (master, day) = self.time_of(id)?;
        match recur::without(&master, day, scope) {
            Some(kept) => self.put_item(&kept).map(|_| ()),
            None => self.delete_item(&master.id),
        }
    }

    /// Gives each stored time of an event that repeats at its server the
    /// reminder of `item`, one of them: the server does not keep it.
    ///
    /// # Errors
    /// When SQLite fails or a record cannot be read.
    pub fn remind_series(&mut self, item: &Item) -> Result<()> {
        let Some(series) = item.remote.as_ref().map(|r| r.series.clone()).filter(|s| !s.is_empty()) else { return Ok(()) };
        let times: Vec<Item> = {
            let mut stmt = self.conn.prepare_cached("SELECT data FROM items WHERE deleted=0 AND calendar=?1")?;
            let rows = stmt.query_map([item.calendar.as_str()], |r| r.get::<_, String>(0))?;
            read_all(rows)?
        };
        for mut time in times {
            if time.remind != item.remind && time.remote.as_ref().is_some_and(|r| r.series == series) {
                time.remind = item.remind;
                self.put_item_quiet(&time)?;
            }
        }
        Ok(())
    }

    /// The repeating item and the day of one of its times.
    fn time_of(&self, id: &Id) -> Result<(Item, Date)> {
        let missing = || StoreError::NotFound(format!("item {id}"));
        let day = recur::day_of(id).ok_or_else(missing)?;
        let series = id.as_str().rsplit_once('@').map(|(s, _)| Id::from_string(s)).ok_or_else(missing)?;
        Ok((self.item(&series)?.ok_or_else(missing)?, day))
    }

    /// Replaces every item of a calendar that a provider owns with `items`:
    /// new and changed ones are written, those no longer there are marked
    /// deleted, and those that are the same are left alone. No change-log
    /// row: the provider is the source. Returns how many items were
    /// written or marked deleted, so 0 when nothing changed.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn replace_calendar_items(&mut self, calendar: &CalendarId, items: &[Item]) -> Result<usize> {
        let at = now_ms();
        let tx = self.conn.transaction()?;
        // What the calendar holds now: ID → (updated, stored JSON).
        let mut held: std::collections::HashMap<String, (i64, String)> = std::collections::HashMap::new();
        {
            let mut stmt = tx.prepare_cached("SELECT id, updated, data FROM items WHERE calendar=?1 AND deleted=0")?;
            let rows = stmt.query_map([calendar.as_str()], |r| Ok((r.get::<_, String>(0)?, (r.get(1)?, r.get(2)?))))?;
            for row in rows {
                let (id, v) = row?;
                held.insert(id, v);
            }
        }
        // When the list has an ID twice, the last one is kept, as an upsert
        // of each in turn would leave it.
        let last: std::collections::HashMap<&str, usize> = items.iter().enumerate().map(|(i, it)| (it.id.as_str(), i)).collect();
        let mut changed = 0;
        for (i, it) in items.iter().enumerate() {
            if last.get(it.id.as_str()) != Some(&i) {
                continue;
            }
            let mut it = it.clone();
            it.calendar = calendar.clone();
            if let Some((updated, stored)) = held.remove(it.id.as_str()) {
                // Travel time, its own reminder and the days done are kept on this PC only: a provider's copy has none.
                if let Ok(old) = serde_json::from_str::<Item>(&stored) {
                    it.travel = it.travel.or(old.travel);
                    it.remind = it.remind.or(old.remind);
                    if it.repeat.is_some() {
                        it.done_on = old.done_on;
                    }
                }
                // Compared with the stored row's own time, so only a real
                // change counts.
                it.updated = updated;
                if serde_json::to_string(&it)? == stored {
                    continue;
                }
            }
            it.updated = at;
            let data = serde_json::to_string(&it)?;
            write_item(&tx, &it, &data, &self.device)?;
            changed += 1;
        }
        // Whatever is left was not in the provider's list.
        {
            let mut stmt = tx.prepare_cached("UPDATE items SET deleted=1, updated=?2 WHERE id=?1 AND calendar=?3")?;
            for id in held.keys() {
                changed += stmt.execute(params![id, at, calendar.as_str()])?;
            }
        }
        tx.commit()?;
        Ok(changed)
    }

    /// One item.
    ///
    /// # Errors
    /// When SQLite fails or the record cannot be read.
    pub fn item(&self, id: &Id) -> Result<Option<Item>> {
        let data: Option<String> =
            self.conn.query_row("SELECT data FROM items WHERE id=?1 AND deleted=0", [id.as_str()], |r| r.get(0)).optional()?;
        Ok(data.map(|d| serde_json::from_str(&d)).transpose()?)
    }

    /// Marks an item deleted.
    ///
    /// # Errors
    /// When it does not exist or SQLite fails.
    pub fn delete_item(&mut self, id: &Id) -> Result<()> {
        let n = self.conn.execute(
            "UPDATE items SET deleted=1, updated=?2, device=?3 WHERE id=?1 AND deleted=0",
            params![id.as_str(), now_ms(), self.device],
        )?;
        if n == 0 {
            // One time of a repeating item: `<series>@<day>`.
            if let Some((series, day)) = id.as_str().split_once('@')
                && let Ok(day) = day.parse::<Date>()
            {
                return self.skip_once(&Id::from_string(series), day);
            }
            return Err(StoreError::NotFound(format!("item {id}")));
        }
        self.log("item", id.as_str(), "delete", None)
    }

    /// Items on any day from `from` to `to`, both included, by day and start.
    ///
    /// # Errors
    /// When SQLite fails or a record cannot be read.
    pub fn items_between(&self, from: Date, to: Date) -> Result<Vec<Item>> {
        // `+date` keeps SQLite on `items_by_end`: the items ending in or
        // after the range, rather than every item since the first one. The
        // order comes from the sort below.
        let mut stmt = self.conn.prepare_cached(
            "SELECT data FROM items WHERE deleted=0 AND recurring=0 AND +date<=?2 AND COALESCE(end_date,date)>=?1",
        )?;
        let rows = stmt.query_map(params![from.to_string(), to.to_string()], |r| r.get::<_, String>(0))?;
        let mut out: Vec<Item> = read_all(rows)?;
        let mut stmt = self.conn.prepare_cached("SELECT data FROM items WHERE deleted=0 AND recurring=1 AND date<=?1")?;
        let rows = stmt.query_map([to.to_string()], |r| r.get::<_, String>(0))?;
        let series: Vec<Item> = read_all(rows)?;
        for s in &series {
            out.extend(expand(s, from, to));
        }
        out.extend(self.birthdays_between(from, to)?);
        out.sort_by(|a, b| (a.date, a.start.is_some(), a.start, &a.title).cmp(&(b.date, b.start.is_some(), b.start, &b.title)));
        Ok(out)
    }

    /// The item that repeats, for one of its times.
    ///
    /// # Errors
    /// When SQLite fails or the record cannot be read.
    pub fn series_of(&self, item: &Item) -> Result<Option<Item>> {
        match &item.series {
            Some(id) => self.item(id),
            None => Ok(None),
        }
    }

    /// Removes one time of a repeating item.
    ///
    /// # Errors
    /// When the series does not exist or SQLite fails.
    pub fn skip_once(&mut self, series: &Id, day: Date) -> Result<()> {
        let mut s = self.item(series)?.ok_or_else(|| StoreError::NotFound(format!("item {series}")))?;
        if !s.skip.contains(&day) {
            s.skip.push(day);
        }
        self.put_item(&s).map(|_| ())
    }

    /// Tasks not done, by day.
    ///
    /// # Errors
    /// When SQLite fails or a record cannot be read.
    pub fn open_tasks(&self) -> Result<Vec<Item>> {
        let mut stmt = self.conn.prepare_cached("SELECT data FROM items WHERE deleted=0 AND kind='task' ORDER BY date, title")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        let all: Vec<Item> = read_all(rows)?;
        Ok(all.into_iter().filter(|t| !t.done).collect())
    }

    /// Items whose title, notes or place contain every word of `query` as
    /// word beginnings, best matches first.
    ///
    /// # Errors
    /// When SQLite fails or a record cannot be read.
    pub fn search(&self, query: &str, limit: u32) -> Result<Vec<Item>> {
        let terms: Vec<String> = query
            .split_whitespace()
            .map(|w| w.chars().filter(|c| c.is_alphanumeric()).collect::<String>())
            .filter(|w| !w.is_empty())
            .map(|w| format!("\"{w}\"*"))
            .collect();
        if terms.is_empty() {
            return Ok(Vec::new());
        }
        let mut stmt = self.conn.prepare_cached(
            "SELECT i.data FROM items_fts f JOIN items i ON i.rowid=f.rowid
             WHERE items_fts MATCH ?1 AND i.deleted=0 ORDER BY f.rank LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![terms.join(" "), limit], |r| r.get::<_, String>(0))?;
        read_all(rows)
    }

    // ------------------------------------------------------------ settings

    /// The window's settings object; an empty object before the first save.
    ///
    /// # Errors
    /// When SQLite fails or the stored value cannot be read.
    pub fn settings(&self) -> Result<serde_json::Value> {
        let data: Option<String> =
            self.conn.query_row("SELECT value FROM meta WHERE key='settings'", [], |r| r.get(0)).optional()?;
        match data {
            Some(d) => Ok(serde_json::from_str(&d)?),
            None => Ok(serde_json::json!({})),
        }
    }

    /// Replaces the settings object.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn put_settings(&mut self, value: &serde_json::Value) -> Result<()> {
        let data = serde_json::to_string(value)?;
        self.conn.execute(
            "INSERT INTO meta(key,value) VALUES('settings',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            [&data],
        )?;
        self.conn.execute(
            "INSERT INTO meta(key,value) VALUES('settings-at',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            [now_ms().to_string()],
        )?;
        self.log("settings", "settings", "put", Some(&data))
    }

    /// Removes every setting, so the defaults apply again.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn reset_settings(&mut self) -> Result<()> {
        self.conn.execute("DELETE FROM meta WHERE key='settings'", [])?;
        self.log("settings", "settings", "delete", None)
    }

    // ------------------------------------------------------------ change log

    /// Changes after `seq`, oldest first, at most `limit`.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn changes_since(&self, seq: i64, limit: u32) -> Result<Vec<Change>> {
        let mut stmt =
            self.conn.prepare_cached("SELECT seq,entity,id,op,at,device FROM change_log WHERE seq>?1 ORDER BY seq LIMIT ?2")?;
        let rows = stmt.query_map(params![seq, limit], |r| {
            Ok(Change { seq: r.get(0)?, entity: r.get(1)?, id: r.get(2)?, op: r.get(3)?, at: r.get(4)?, device: r.get(5)? })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<Change>>>()?)
    }

    /// Size of the database in bytes.
    ///
    /// # Errors
    /// When SQLite fails.
    pub fn size_bytes(&self) -> Result<i64> {
        let pages: i64 = self.conn.pragma_query_value(None, "page_count", |r| r.get(0))?;
        let size: i64 = self.conn.pragma_query_value(None, "page_size", |r| r.get(0))?;
        Ok(pages * size)
    }
}

#[cfg(test)]
mod tests;
