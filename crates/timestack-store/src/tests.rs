use jiff::civil::date;
use timestack_core::{CalendarId, Icon, ItemKind};

use super::*;

fn item(title: &str, d: Date, start: Option<u16>) -> Item {
    let mut it = Item::new(Id::generate().unwrap(), title, CalendarId::local(), d);
    it.kind = ItemKind::Event;
    it.space = Some(SpaceId::new("work"));
    it.start = start;
    it.end = start.map(|s| s + 30);
    it.icon = Icon::Meet;
    it.location = "Room 4".into();
    it
}

#[test]
fn new_database_has_default_spaces_and_local_calendar() {
    let s = Store::open_in_memory().unwrap();
    let names: Vec<String> = s.spaces().unwrap().into_iter().map(|s| s.name).collect();
    assert_eq!(names, ["Life", "Work", "Studio"], "three default spaces in order");
    assert_eq!(s.calendars().unwrap().len(), 1, "one local calendar");
    assert_eq!(s.schema_version().unwrap(), 7, "schema 7");
    assert_eq!(s.device().len(), 26, "device ID made");
}

#[test]
fn reopening_keeps_data_and_migrates_nothing() {
    let dir = std::env::temp_dir().join(format!("timestack-test-{}", Id::generate().unwrap()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("t.db");
    let device = {
        let mut s = Store::open(&path).unwrap();
        s.put_item(&item("Planning", date(2026, 11, 24), Some(600))).unwrap();
        s.device().to_owned()
    };
    let s = Store::open(&path).unwrap();
    assert_eq!(s.device(), device, "same device");
    assert_eq!(s.spaces().unwrap().len(), 3, "not seeded twice");
    assert_eq!(s.items_between(date(2026, 11, 24), date(2026, 11, 24)).unwrap().len(), 1, "item kept");
    drop(s);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn items_by_range_search_and_delete() {
    let mut s = Store::open_in_memory().unwrap();
    let a = s.put_item(&item("Design review", date(2026, 11, 24), Some(600))).unwrap();
    s.put_item(&item("Dentist", date(2026, 11, 26), Some(540))).unwrap();
    let mut trip = item("Tokyo", date(2026, 12, 3), None);
    trip.end_date = Some(date(2026, 12, 9));
    s.put_item(&trip).unwrap();

    assert_eq!(s.items_between(date(2026, 11, 23), date(2026, 11, 29)).unwrap().len(), 2, "two this week");
    assert_eq!(s.items_between(date(2026, 12, 5), date(2026, 12, 5)).unwrap().len(), 1, "trip spans days");
    assert_eq!(s.search("desig", 10).unwrap()[0].title, "Design review", "prefix search");
    assert_eq!(s.search("room", 10).unwrap().len(), 3, "searches the place too");

    let mut changed = a.clone();
    changed.title = "Roadmap".into();
    s.put_item(&changed).unwrap();
    assert!(s.search("design", 10).unwrap().is_empty(), "old title no longer found");
    assert_eq!(s.search("roadmap", 10).unwrap().len(), 1, "new title found");

    s.delete_item(&a.id).unwrap();
    assert!(s.item(&a.id).unwrap().is_none(), "deleted item hidden");
    assert!(s.search("roadmap", 10).unwrap().is_empty(), "deleted item not searched");
    assert!(matches!(s.delete_item(&a.id), Err(StoreError::NotFound(_))), "second delete reports not found");
}

#[test]
fn every_write_is_logged() {
    let mut s = Store::open_in_memory().unwrap();
    let before = s.changes_since(0, 1000).unwrap().len();
    let it = s.put_item(&item("Gym", date(2026, 11, 24), Some(1080))).unwrap();
    s.delete_item(&it.id).unwrap();
    s.put_settings(&serde_json::json!({"theme": "dark"})).unwrap();
    let log = s.changes_since(0, 1000).unwrap();
    assert_eq!(log.len(), before + 3, "three new changes");
    let ops: Vec<&str> = log[before..].iter().map(|c| c.op.as_str()).collect();
    assert_eq!(ops, ["put", "delete", "put"], "in order");
}

#[test]
fn spaces_reorder_rename_and_delete() {
    let mut s = Store::open_in_memory().unwrap();
    s.reorder_spaces(&[SpaceId::new("studio"), SpaceId::new("work"), SpaceId::new("life")]).unwrap();
    let ids: Vec<String> = s.spaces().unwrap().into_iter().map(|s| s.id.to_string()).collect();
    assert_eq!(ids, ["studio", "work", "life"], "new order");
    let mut work = s.spaces().unwrap().into_iter().find(|x| x.id.as_str() == "work").unwrap();
    work.name = "Job".into();
    s.put_space(&work).unwrap();
    assert_eq!(s.spaces().unwrap()[1].name, "Job", "renamed in place");
    s.delete_space(&SpaceId::new("studio")).unwrap();
    assert_eq!(s.spaces().unwrap().len(), 2, "deleted");
}

#[test]
fn settings_round_trip_and_reset() {
    let mut s = Store::open_in_memory().unwrap();
    assert_eq!(s.settings().unwrap(), serde_json::json!({}), "empty at first");
    s.put_settings(&serde_json::json!({"theme": "dark", "evLen": 45})).unwrap();
    assert_eq!(s.settings().unwrap()["evLen"], 45, "saved");
    s.reset_settings().unwrap();
    assert_eq!(s.settings().unwrap(), serde_json::json!({}), "reset");
}

#[test]
fn repeating_items_expand_and_skip() {
    let mut s = Store::open_in_memory().unwrap();
    let mut gym = item("Gym", date(2026, 11, 23), Some(1080));
    gym.repeat = Some("FREQ=WEEKLY;BYDAY=MO,WE,FR".into());
    let gym = s.put_item(&gym).unwrap();
    let week = s.items_between(date(2026, 11, 23), date(2026, 11, 29)).unwrap();
    let days: Vec<Date> = week.iter().map(|i| i.date).collect();
    assert_eq!(days, [date(2026, 11, 23), date(2026, 11, 25), date(2026, 11, 27)], "three times this week");
    assert_eq!(week[1].series.as_ref(), Some(&gym.id), "each time points to its series");
    s.skip_once(&gym.id, date(2026, 11, 25)).unwrap();
    assert_eq!(s.items_between(date(2026, 11, 23), date(2026, 11, 29)).unwrap().len(), 2, "one skipped");
    let mut changed = week[0].clone();
    changed.title = "Gym with Sam".into();
    s.put_item(&changed).unwrap();
    let next = s.items_between(date(2026, 11, 30), date(2026, 11, 30)).unwrap();
    assert_eq!(next[0].title, "Gym with Sam", "editing a time edits the series");
    assert_eq!(next[0].date, date(2026, 11, 30), "the series keeps its days");
}

#[test]
fn one_time_of_a_repeating_task_is_done_alone() {
    let mut s = Store::open_in_memory().unwrap();
    let mut water = item("Water the plants", date(2026, 11, 23), None);
    water.kind = ItemKind::Task;
    water.repeat = Some("FREQ=DAILY".into());
    let water = s.put_item(&water).unwrap();
    let days = |s: &Store| -> Vec<bool> {
        s.items_between(date(2026, 11, 23), date(2026, 11, 26)).unwrap().iter().map(|i| i.done).collect()
    };
    let tick = |s: &mut Store, day: Date, done: bool| {
        let mut one = s.items_between(day, day).unwrap().remove(0);
        one.done = done;
        s.put_item(&one).unwrap();
    };
    tick(&mut s, date(2026, 11, 25), true);
    tick(&mut s, date(2026, 11, 24), true);
    assert_eq!(days(&s), [false, true, true, false], "the other days stay open");
    assert_eq!(s.open_tasks().unwrap().len(), 1, "the task goes on");
    assert_eq!(
        s.done_tasks().unwrap().iter().map(|t| t.date).collect::<Vec<_>>(),
        [date(2026, 11, 24), date(2026, 11, 25)],
        "each day counts once"
    );
    let mut renamed = s.items_between(date(2026, 11, 26), date(2026, 11, 26)).unwrap().remove(0);
    renamed.title = "Water all plants".into();
    s.put_item(&renamed).unwrap();
    assert_eq!(days(&s), [false, true, true, false], "a change of the title keeps the days done");
    tick(&mut s, date(2026, 11, 24), false);
    assert_eq!(days(&s), [false, false, true, false], "opened again alone");
    // Before this version ticking one time marked them all: opening one opens them.
    let mut all = s.item(&water.id).unwrap().unwrap();
    all.done = true;
    s.put_item(&all).unwrap();
    assert_eq!(days(&s), [true; 4]);
    tick(&mut s, date(2026, 11, 26), false);
    assert_eq!(days(&s), [false, false, true, false], "the days ticked one by one stay done");
}

#[test]
fn times_of_a_repeating_item_change_and_go_in_parts() {
    let mut s = Store::open_in_memory().unwrap();
    let mut gym = item("Gym", date(2026, 11, 23), Some(1080));
    gym.repeat = Some("FREQ=DAILY".into());
    s.put_item(&gym).unwrap();
    let week = |s: &Store| -> Vec<(i8, String)> {
        s.items_between(date(2026, 11, 23), date(2026, 11, 28)).unwrap().iter().map(|i| (i.date.day(), i.title.clone())).collect()
    };
    let on = |s: &Store, d: Date| s.items_between(d, d).unwrap().remove(0);
    let mut one = on(&s, date(2026, 11, 24));
    one.title = "Yoga".into();
    s.change_times(&one, Scope::One, Id::from_string("one")).unwrap();
    let mut rest = on(&s, date(2026, 11, 26));
    rest.title = "Swim".into();
    let swim = s.change_times(&rest, Scope::Following, Id::from_string("rest")).unwrap();
    assert_eq!(swim.id.as_str(), "rest");
    let named = |names: &[(i8, &str)]| names.iter().map(|(d, n)| (*d, (*n).to_owned())).collect::<Vec<_>>();
    assert_eq!(week(&s), named(&[(23, "Gym"), (24, "Yoga"), (25, "Gym"), (26, "Swim"), (27, "Swim"), (28, "Swim")]));
    s.delete_times(&Id::from_string("rest@2026-11-28"), Scope::Following).unwrap();
    s.delete_times(&Id::from_string("rest@2026-11-26"), Scope::One).unwrap();
    assert_eq!(week(&s), named(&[(23, "Gym"), (24, "Yoga"), (25, "Gym"), (27, "Swim")]));
    let first = on(&s, date(2026, 11, 23));
    s.delete_times(&first.id, Scope::Following).unwrap();
    assert_eq!(week(&s), named(&[(24, "Yoga"), (27, "Swim")]), "from the first time on, all of it");
    assert!(s.delete_times(&Id::from_string("none"), Scope::One).is_err());
}

#[test]
fn a_reminder_is_set_on_every_time_of_a_servers_series_and_outlives_a_sync() {
    use timestack_core::{Remind, Remote};
    let mut s = Store::open_in_memory().unwrap();
    let cal = CalendarId::new("A1:main");
    let time = |id: &str, day: i8, series: &str| {
        let mut it = item(id, date(2026, 11, day), Some(570));
        (it.id, it.calendar) = (Id::from_string(id), cal.clone());
        it.remote =
            Some(Remote { uid: id.into(), href: String::new(), etag: String::new(), recurring: true, series: series.into() });
        it
    };
    let synced = [time("mon", 23, "standup"), time("tue", 24, "standup"), time("other", 24, "review")];
    s.replace_calendar_items(&cal, &synced).unwrap();
    let mut changed = synced[0].clone();
    changed.remind = Some(Remind::Before(60));
    s.remind_series(&changed).unwrap();
    let reminders = |s: &Store| ["mon", "tue", "other"].map(|id| s.item(&Id::from_string(id)).unwrap().unwrap().remind);
    let hour = Some(Remind::Before(60));
    assert_eq!(reminders(&s), [hour, hour, None]);
    let mut again = synced;
    again[1].title = "Moved".into();
    s.replace_calendar_items(&cal, &again).unwrap();
    assert_eq!(reminders(&s), [hour, hour, None], "the server's copy has none");
}

#[test]
fn provider_calendars_are_replaced_quietly_and_accounts_cascade() {
    let mut s = Store::open_in_memory().unwrap();
    let acct = Account {
        id: Id::from_string("A1"),
        kind: timestack_core::AccountKind::Ics,
        name: "Holidays".into(),
        url: "https://example.com/h.ics".into(),
        user: String::new(),
        space: None,
        synced: 0,
        error: None,
        mail: false,
        smtp: String::new(),
        login: String::new(),
        aliases: Vec::new(),
        manual: false,
    };
    s.put_account(&acct).unwrap();
    let cal_id = CalendarId::new("A1:main");
    let mut cal = timestack_core::item::local_calendar();
    cal.id = cal_id.clone();
    cal.name = "Holidays".into();
    s.put_calendar(&cal).unwrap();
    let log_before = s.changes_since(0, 10_000).unwrap().len();
    let a = item("New Year", date(2027, 1, 1), None);
    let b = item("Christmas", date(2026, 12, 25), None);
    assert_eq!(s.replace_calendar_items(&cal_id, &[a.clone(), b.clone()]).unwrap(), 2, "two written");
    assert_eq!(s.replace_calendar_items(&cal_id, &[a.clone(), b]).unwrap(), 0, "the same list writes nothing");
    assert_eq!(s.replace_calendar_items(&cal_id, &[a]).unwrap(), 1, "one left");
    assert_eq!(s.items_between(date(2026, 12, 1), date(2027, 1, 31)).unwrap().len(), 1, "Christmas removed");
    assert_eq!(s.changes_since(0, 10_000).unwrap().len(), log_before, "provider items are not logged");
    s.delete_account(&acct.id).unwrap();
    assert!(s.accounts().unwrap().is_empty(), "account removed");
    assert_eq!(s.calendars().unwrap().len(), 1, "its calendar removed");
    assert!(s.items_between(date(2026, 12, 1), date(2027, 1, 31)).unwrap().is_empty(), "its items removed");
}

fn provider_calendar(s: &mut Store, id: &str) -> CalendarId {
    let mut cal = timestack_core::item::local_calendar();
    cal.id = CalendarId::new(id);
    cal.name = id.into();
    s.put_calendar(&cal).unwrap();
    cal.id
}

#[test]
fn replacing_writes_only_what_changed() {
    let mut s = Store::open_in_memory().unwrap();
    let cal = provider_calendar(&mut s, "A1:main");
    let a = item("Standup", date(2026, 12, 1), Some(540));
    let b = item("Review", date(2026, 12, 2), Some(600));
    s.replace_calendar_items(&cal, &[a.clone(), b.clone()]).unwrap();
    let kept = s.item(&a.id).unwrap().unwrap().updated;

    let mut moved = b.clone();
    moved.start = Some(660);
    assert_eq!(s.replace_calendar_items(&cal, &[a.clone(), moved]).unwrap(), 1, "only the moved item counts");
    assert_eq!(s.item(&a.id).unwrap().unwrap().updated, kept, "the same item is not rewritten");
    assert_eq!(s.item(&b.id).unwrap().unwrap().start, Some(660), "the change is stored");

    // An item the provider dropped and then lists again comes back.
    s.replace_calendar_items(&cal, std::slice::from_ref(&a)).unwrap();
    assert!(s.item(&b.id).unwrap().is_none(), "dropped item hidden");
    assert_eq!(s.replace_calendar_items(&cal, &[a.clone(), b.clone()]).unwrap(), 1, "listed again");
    assert!(s.item(&b.id).unwrap().is_some(), "back again");

    // The same ID twice: the last one is kept, and an unchanged list stays unchanged.
    let mut twice = a.clone();
    twice.title = "Standup (moved)".into();
    s.replace_calendar_items(&cal, &[a.clone(), twice.clone(), b.clone()]).unwrap();
    assert_eq!(s.item(&a.id).unwrap().unwrap().title, "Standup (moved)", "last one kept");
    assert_eq!(s.replace_calendar_items(&cal, &[a, twice, b]).unwrap(), 0, "no change counted again");
}

#[test]
fn replacing_one_calendar_leaves_the_others() {
    let mut s = Store::open_in_memory().unwrap();
    let one = provider_calendar(&mut s, "A1:one");
    let two = provider_calendar(&mut s, "A1:two");
    let mine = s.put_item(&item("Dentist", date(2026, 12, 3), Some(540))).unwrap();
    let theirs = item("Offsite", date(2026, 12, 3), None);
    s.replace_calendar_items(&two, std::slice::from_ref(&theirs)).unwrap();
    assert_eq!(s.replace_calendar_items(&one, &[]).unwrap(), 0, "an empty calendar has nothing to drop");
    assert!(s.item(&mine.id).unwrap().is_some(), "local item kept");
    assert!(s.item(&theirs.id).unwrap().is_some(), "other calendar kept");
}

#[test]
fn search_follows_soft_deletes_and_edits() {
    let mut s = Store::open_in_memory().unwrap();
    let cal = provider_calendar(&mut s, "A1:main");
    let mut a = item("Quarterly planning", date(2026, 12, 1), Some(540));
    s.replace_calendar_items(&cal, std::slice::from_ref(&a)).unwrap();
    assert_eq!(s.search("quarterly", 10).unwrap().len(), 1, "found");
    s.replace_calendar_items(&cal, &[]).unwrap();
    assert!(s.search("quarterly", 10).unwrap().is_empty(), "a dropped item is not found");
    a.title = "Budget planning".into();
    s.replace_calendar_items(&cal, std::slice::from_ref(&a)).unwrap();
    assert!(s.search("quarterly", 10).unwrap().is_empty(), "old title gone");
    assert_eq!(s.search("budget", 10).unwrap().len(), 1, "new title found");
    s.conn.execute("INSERT INTO items_fts(items_fts) VALUES('integrity-check')", []).unwrap();
}

#[test]
fn a_schema_3_database_upgrades_with_its_search() {
    let mut conn = Connection::open_in_memory().unwrap();
    for sql in &schema::MIGRATIONS[..3] {
        conn.execute_batch(sql).unwrap();
    }
    conn.pragma_update(None, "user_version", 3).unwrap();
    conn.execute(
        "INSERT INTO items(id,date,calendar,kind,title,data,updated,device) VALUES('x','2026-12-01','local','event','Harbor walk','{}',0,'d')",
        [],
    )
    .unwrap();
    assert!(!schema::migrate(&mut conn, &mut |_| {}).unwrap(), "not a new database");
    conn.execute("UPDATE items SET title='Harbor run' WHERE id='x'", []).unwrap();
    conn.execute("UPDATE items SET deleted=1 WHERE id='x'", []).unwrap();
    let hits: i64 = conn.query_row("SELECT COUNT(*) FROM items_fts WHERE items_fts MATCH 'run'", [], |r| r.get(0)).unwrap();
    assert_eq!(hits, 1, "the new trigger indexes edits");
    conn.execute("INSERT INTO items_fts(items_fts) VALUES('integrity-check')", []).unwrap();
}

#[test]
fn the_mail_table_rebuild_keeps_every_email_and_its_search() {
    let mut conn = Connection::open_in_memory().unwrap();
    for sql in &schema::MIGRATIONS[..schema::MAIL_REBUILD] {
        conn.execute_batch(sql).unwrap();
    }
    conn.pragma_update(None, "user_version", i64::try_from(schema::MAIL_REBUILD).unwrap()).unwrap();
    let raw = vec![1u8; 300_000];
    for (id, mid, folder, unread) in [("a", "r@x", "inbox", 1), ("b", "r@x", "inbox", 1), ("c", "", "archive", 0)] {
        conn.execute(
            "INSERT INTO messages(id,account,folder,date,unread,subject,body_text,body_html,raw,data,message_id)
             VALUES(?1,'A',?2,5,?3,'Harbor report','tide tables',?4,?5,'{}',?6)",
            rusqlite::params![id, folder, unread, "<p>tide</p>".repeat(2000), raw, mid],
        )
        .unwrap();
    }
    let rows = |conn: &Connection| -> Vec<(i64, String)> {
        let mut stmt = conn.prepare("SELECT rowid, id FROM messages ORDER BY rowid").unwrap();
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().collect::<rusqlite::Result<_>>().unwrap()
    };
    let before = rows(&conn);
    assert!(!schema::migrate(&mut conn, &mut |_| {}).unwrap(), "not a new database");
    let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0)).unwrap();
    assert_eq!(version, i64::try_from(schema::MIGRATIONS.len()).unwrap(), "up to date");
    assert!(schema::MIGRATIONS[schema::MAIL_REBUILD].contains("messages_new"), "MAIL_REBUILD names the rebuild");
    assert_eq!(rows(&conn), before, "same emails, same row IDs");
    let sizes: (i64, i64) = conn
        .query_row("SELECT SUM(LENGTH(raw)), SUM(LENGTH(body_html)) FROM messages", [], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap();
    assert_eq!(sizes, (900_000, 3 * 22_000), "bodies and raw form whole");
    let hits: i64 =
        conn.query_row("SELECT COUNT(*) FROM messages_fts WHERE messages_fts MATCH 'tide'", [], |r| r.get(0)).unwrap();
    assert_eq!(hits, 3, "search still finds them");
    conn.execute("UPDATE messages SET body_text='low water' WHERE id='c'", []).unwrap();
    let hits: i64 =
        conn.query_row("SELECT COUNT(*) FROM messages_fts WHERE messages_fts MATCH 'water'", [], |r| r.get(0)).unwrap();
    assert_eq!(hits, 1, "the triggers came back");
    conn.execute("INSERT INTO messages_fts(messages_fts) VALUES('integrity-check')", []).unwrap();
    let ok: String = conn.query_row("PRAGMA integrity_check", [], |r| r.get(0)).unwrap();
    assert_eq!(ok, "ok");
}

#[test]
fn the_mail_table_rebuild_leaves_no_large_log_beside_the_file() {
    let dir = scratch();
    let path = dir.join("t.db");
    {
        let conn = Connection::open(&path).unwrap();
        for sql in &schema::MIGRATIONS[..schema::MAIL_REBUILD] {
            conn.execute_batch(sql).unwrap();
        }
        conn.pragma_update(None, "user_version", i64::try_from(schema::MAIL_REBUILD).unwrap()).unwrap();
        let raw = vec![3u8; 1_000_000];
        for i in 0..8 {
            conn.execute(
                "INSERT INTO messages(id,account,folder,date,raw,data) VALUES(?1,'A','inbox',?2,?3,'{}')",
                rusqlite::params![format!("m{i}"), i, raw],
            )
            .unwrap();
        }
    }
    let s = Store::open(&path).unwrap();
    assert_eq!(s.schema_version().unwrap(), i64::try_from(schema::MIGRATIONS.len()).unwrap(), "up to date");
    let wal = std::fs::metadata(dir.join("t.db-wal")).map(|m| m.len()).unwrap_or(0);
    assert!(wal < 1_000_000, "the write-ahead log was truncated, not left at {wal} bytes");
    let raw: i64 = s.conn.query_row("SELECT SUM(LENGTH(raw)) FROM messages", [], |r| r.get(0)).unwrap();
    assert_eq!(raw, 8_000_000, "every raw form kept");
}

#[test]
fn the_mail_table_rebuild_copies_in_batches_and_reports_its_progress() {
    let dir = scratch();
    let path = dir.join("t.db");
    {
        let conn = Connection::open(&path).unwrap();
        for sql in &schema::MIGRATIONS[..schema::MAIL_REBUILD] {
            conn.execute_batch(sql).unwrap();
        }
        conn.pragma_update(None, "user_version", i64::try_from(schema::MAIL_REBUILD).unwrap()).unwrap();
        // Row IDs with gaps and out of insert order, as deletes and syncs leave them.
        for i in 0..250i64 {
            conn.execute(
                "INSERT INTO messages(rowid,id,account,folder,date,subject,data) VALUES(?1,?2,'A','inbox',?3,'Harbor','{}')",
                rusqlite::params![(i * 7919) % 100_003 + 1, format!("m{i}"), i],
            )
            .unwrap();
        }
    }
    let mut seen = Vec::new();
    let s = Store::open_watched(&path, None, &mut |u| seen.push(u)).unwrap();
    assert_eq!(seen.first(), Some(&Upgrade::Mail { done: 0, total: 250 }), "starts at none of 250");
    assert_eq!(seen[seen.len() - 2..], [Upgrade::Indexing, Upgrade::Compacting], "then builds the indexes and compacts");
    let steps: Vec<u64> =
        seen.iter().filter_map(|u| if let Upgrade::Mail { done, .. } = u { Some(*done) } else { None }).collect();
    assert_eq!(steps, [0, 100, 200, 250], "a report after each batch of 100");
    let n: i64 = s.conn.query_row("SELECT COUNT(*) FROM messages", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 250, "every email copied");
    let hits: i64 =
        s.conn.query_row("SELECT COUNT(*) FROM messages_fts WHERE messages_fts MATCH 'harbor'", [], |r| r.get(0)).unwrap();
    assert_eq!(hits, 250, "search finds them all");

    let mut again = Vec::new();
    drop(s);
    drop(Store::open_watched(&path, None, &mut |u| again.push(u)).unwrap());
    assert!(again.is_empty(), "an up-to-date database reports nothing");
}

fn plan(s: &Store, sql: &str) -> String {
    let mut stmt = s.conn.prepare(&format!("EXPLAIN QUERY PLAN {sql}")).unwrap();
    let rows = stmt.query_map([], |r| r.get::<_, String>(3)).unwrap();
    rows.collect::<rusqlite::Result<Vec<String>>>().unwrap().join("; ")
}

#[test]
fn hot_queries_use_their_indexes() {
    let s = Store::open_in_memory().unwrap();
    let items = plan(
        &s,
        "SELECT data FROM items WHERE deleted=0 AND recurring=0 AND +date<='2026-12-31' AND COALESCE(end_date,date)>='2026-12-01'",
    );
    assert!(items.contains("items_by_end"), "day range from its end: {items}");
    let list = plan(&s, "SELECT m.data FROM messages m WHERE m.folder='inbox' ORDER BY m.pinned DESC, m.date DESC LIMIT 50");
    assert!(list.contains("messages_list") && !list.contains("TEMP B-TREE"), "mail page without a sort: {list}");
    let counts = plan(
        &s,
        "SELECT folder, stack, COUNT(*) FROM messages m INDEXED BY messages_unread
         WHERE unread=1 AND muted=0 AND (snoozed IS NULL OR snoozed<=0) GROUP BY 1, 2",
    );
    assert!(counts.contains("messages_unread"), "unread counts from unread rows: {counts}");
    let cal = plan(&s, "SELECT id, updated, data FROM items WHERE calendar='A1:main' AND deleted=0");
    assert!(cal.contains("items_by_calendar"), "one calendar by index: {cal}");
}

fn scratch() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("timestack-test-{}", Id::generate().unwrap()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn an_encrypted_database_keeps_nothing_readable_on_disk() {
    let dir = scratch();
    let path = dir.join("t.db");
    let key = DbKey::generate().unwrap();
    {
        let mut s = Store::open_encrypted(&path, &key).unwrap();
        s.put_item(&item("Dentist appointment zebra", date(2026, 11, 24), Some(600))).unwrap();
    }
    assert_eq!(crypt::file_state(&path).unwrap(), FileState::Encrypted, "not an ordinary SQLite file");
    let bytes = std::fs::read(&path).unwrap();
    assert!(!bytes.windows(5).any(|w| w == b"zebra"), "the title is not in the file");
    let s = Store::open_encrypted(&path, &key).unwrap();
    assert_eq!(s.search("zebra", 10).unwrap().len(), 1, "search works on the encrypted file");
    drop(s);
    let wrong = DbKey::generate().unwrap();
    assert!(matches!(Store::open_encrypted(&path, &wrong), Err(StoreError::Key(_))), "a wrong key is refused");
    assert!(Store::open(&path).is_err(), "no key, no data");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn an_unencrypted_database_is_converted_with_its_data() {
    let dir = scratch();
    let path = dir.join("t.db");
    let device = {
        let mut s = Store::open(&path).unwrap();
        s.put_item(&item("Quarterly review walrus", date(2026, 11, 24), Some(600))).unwrap();
        s.device().to_owned()
    };
    assert_eq!(crypt::file_state(&path).unwrap(), FileState::Plain, "starts unencrypted");
    let key = DbKey::generate().unwrap();
    assert!(Store::open_encrypted(&path, &key).is_err(), "an unencrypted file is not opened as encrypted");
    crypt::encrypt_file(&path, &key).unwrap();
    assert_eq!(crypt::file_state(&path).unwrap(), FileState::Encrypted, "converted");
    assert!(!std::fs::read(&path).unwrap().windows(6).any(|w| w == b"walrus"), "the title is gone from the file");
    assert!(!dir.join("t.db.encrypting").exists(), "no copy left behind");
    let s = Store::open_encrypted(&path, &key).unwrap();
    assert_eq!(s.device(), device, "same database");
    assert_eq!(s.search("walrus", 10).unwrap().len(), 1, "data and search index kept");
    drop(s);
    assert!(crypt::encrypt_file(&path, &key).is_err(), "an encrypted file is not converted twice");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn focus_sessions_and_done_tasks_for_progress() {
    let mut s = Store::open_in_memory().unwrap();
    let mk = |id: &str, d: Date, minutes: u16| timestack_core::FocusSession {
        id: Id::from_string(id),
        date: d,
        start: Some(540),
        minutes,
        label: String::new(),
        space: Some(SpaceId::new("work")),
        finished: true,
    };
    s.put_focus(&mk("b", date(2026, 11, 24), 50)).unwrap();
    s.put_focus(&mk("a", date(2026, 11, 23), 25)).unwrap();
    let all = s.focus_sessions().unwrap();
    assert_eq!(all.iter().map(|f| f.minutes).collect::<Vec<_>>(), [25, 50], "oldest day first");
    assert!(s.changes_since(0, 100).unwrap().iter().any(|c| c.entity == "focus" && c.op == "put"), "change log row");

    let mut done = item("Send invoice", date(2026, 11, 24), None);
    done.kind = ItemKind::Task;
    done.done = true;
    s.put_item(&done).unwrap();
    let mut open = item("Book flights", date(2026, 11, 25), None);
    open.kind = ItemKind::Task;
    s.put_item(&open).unwrap();
    s.put_item(&item("Standup", date(2026, 11, 24), Some(540))).unwrap();
    let tasks = s.done_tasks().unwrap();
    assert_eq!(tasks.len(), 1, "only checked-off tasks");
    assert_eq!(
        (tasks[0].date, tasks[0].space.as_ref().map(SpaceId::as_str)),
        (date(2026, 11, 24), Some("work")),
        "day and space"
    );
}

#[test]
fn meta_by_prefix_lists_only_those_keys() {
    let mut s = Store::open_in_memory().unwrap();
    s.set_meta("task-pending:b", Some("2")).unwrap();
    s.set_meta("task-pending:a", Some("1")).unwrap();
    s.set_meta("task-pendingx", Some("no")).unwrap();
    s.set_meta("tasks:a", Some("no")).unwrap();
    let got = s.meta_prefixed("task-pending:").unwrap();
    assert_eq!(got, [("task-pending:a".to_owned(), "1".to_owned()), ("task-pending:b".to_owned(), "2".to_owned())]);
    assert!(s.meta_prefixed("nothing:").unwrap().is_empty(), "none");
}
