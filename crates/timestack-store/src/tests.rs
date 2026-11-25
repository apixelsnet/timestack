use jiff::civil::date;
use timestack_core::{CalendarId, Icon, ItemKind};

use super::*;

fn item(title: &str, d: Date, start: Option<u16>) -> Item {
    Item {
        id: Id::generate().unwrap(),
        kind: ItemKind::Event,
        title: title.into(),
        calendar: CalendarId::local(),
        space: Some(SpaceId::new("work")),
        date: d,
        end_date: None,
        start,
        end: start.map(|s| s + 30),
        icon: Icon::Meet,
        location: "Room 4".into(),
        notes: String::new(),
        tags: vec![],
        done: false,
        estimate: None,
        from_email: false,
        updated: 0,
    }
}

#[test]
fn new_database_has_default_spaces_and_local_calendar() {
    let s = Store::open_in_memory().unwrap();
    let names: Vec<String> = s.spaces().unwrap().into_iter().map(|s| s.name).collect();
    assert_eq!(names, ["Life", "Work", "Studio"], "three default spaces in order");
    assert_eq!(s.calendars().unwrap().len(), 1, "one local calendar");
    assert_eq!(s.schema_version().unwrap(), 1, "schema 1");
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
