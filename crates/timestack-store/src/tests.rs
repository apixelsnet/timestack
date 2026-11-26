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
    assert_eq!(s.schema_version().unwrap(), 3, "schema 3");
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
    assert_eq!(s.replace_calendar_items(&cal_id, &[a.clone(), b]).unwrap(), 2, "two written");
    assert_eq!(s.replace_calendar_items(&cal_id, &[a]).unwrap(), 1, "one left");
    assert_eq!(s.items_between(date(2026, 12, 1), date(2027, 1, 31)).unwrap().len(), 1, "Christmas removed");
    assert_eq!(s.changes_since(0, 10_000).unwrap().len(), log_before, "provider items are not logged");
    s.delete_account(&acct.id).unwrap();
    assert!(s.accounts().unwrap().is_empty(), "account removed");
    assert_eq!(s.calendars().unwrap().len(), 1, "its calendar removed");
    assert!(s.items_between(date(2026, 12, 1), date(2027, 1, 31)).unwrap().is_empty(), "its items removed");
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
