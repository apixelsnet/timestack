use std::io::{Read, Write};
use std::net::TcpListener;

use jiff::civil::date;

use super::*;

fn serve(routes: Vec<(&'static str, u16, &'static str)>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut s = stream.unwrap();
            let mut buf = vec![0u8; 65536];
            let n = s.read(&mut buf).unwrap();
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let line = req.lines().next().unwrap_or("").to_owned();
            let ok_auth = req.to_lowercase().contains("authorization: bearer good");
            let (status, body) = if !ok_auth {
                (401, "{}")
            } else {
                routes.iter().find(|(p, _, _)| line.contains(p)).map_or((404, "{}"), |(_, s, b)| (*s, *b))
            };
            let resp = format!(
                "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            s.write_all(resp.as_bytes()).unwrap();
        }
    });
    base
}

const LIST: &str = r##"{"items":[{"id":"ana@gmail.com","summary":"Ana","backgroundColor":"#9fe1e7","accessRole":"owner","primary":true},{"id":"x#holiday@group.v.calendar.google.com","summary":"Holidays","accessRole":"reader"}]}"##;
const EVENTS: &str = r#"{"items":[
 {"id":"e1","status":"confirmed","summary":"Lunch","start":{"dateTime":"2026-11-24T12:00:00Z"},"end":{"dateTime":"2026-11-24T13:00:00Z"},"etag":"\"t1\"","iCalUID":"e1@google.com"},
 {"id":"e2_20261125","status":"confirmed","summary":"Standup","recurringEventId":"e2","start":{"dateTime":"2026-11-25T09:00:00Z"},"end":{"dateTime":"2026-11-25T09:15:00Z"},"etag":"\"t2\""},
 {"id":"e3","status":"confirmed","summary":"Trip","start":{"date":"2026-12-03"},"end":{"date":"2026-12-10"},"etag":"\"t3\""},
 {"id":"e4","status":"cancelled"}]}"#;

#[tokio::test]
async fn lists_calendars_and_events() {
    let base = serve(vec![
        ("GET /users/me/calendarList", 200, LIST),
        ("/events?", 200, EVENTS),
        ("PATCH /calendars/ana%40gmail.com/events/e1", 412, "{}"),
        ("DELETE", 204, ""),
    ]);
    let c = Client::new("good", &base).unwrap();
    let cals = c.calendars().await.unwrap();
    assert_eq!(cals.len(), 2, "two calendars");
    assert!(cals[0].primary, "primary first");
    let evs = c.events(&cals[0].id, "2026-11-01T00:00:00Z", "2027-01-01T00:00:00Z", None).await.unwrap();
    assert_eq!(evs.len(), 4, "four events");
    let cal = CalendarId::new("A:g");
    let items: Vec<Item> = evs.iter().filter_map(|e| to_item(e, &cal, &TimeZone::UTC)).collect();
    assert_eq!(items.len(), 3, "cancelled left out");
    assert_eq!((items[0].start, items[0].end), (Some(720), Some(780)), "timed");
    assert!(items[1].remote.as_ref().unwrap().recurring, "one time of a repeating event");
    assert_eq!(items[1].remote.as_ref().unwrap().series, "e2", "the event it is a time of");
    assert_eq!(items[0].remote.as_ref().unwrap().series, "", "a single event");
    assert_eq!((items[2].date, items[2].end_date), (date(2026, 12, 3), Some(date(2026, 12, 9))), "all-day end is exclusive");
    let b = body(&items[0], &TimeZone::UTC);
    assert_eq!(b["start"]["dateTime"], "2026-11-24T12:00:00Z", "body in UTC");
    assert!(matches!(c.put("ana@gmail.com", Some("e1"), "\"old\"", &b).await, Err(CalendarError::Conflict)), "412 is a conflict");
    c.delete("ana@gmail.com", "e1").await.unwrap();
    let bad = Client::new("expired", &base).unwrap();
    assert!(matches!(bad.calendars().await, Err(CalendarError::Auth)), "401 asks for a new token");
}

const INVITED: &str = r#"{"items":[
 {"id":"g1","status":"confirmed","summary":"Planning","start":{"dateTime":"2026-12-09T10:00:00Z"},"end":{"dateTime":"2026-12-09T11:00:00Z"},
  "organizer":{"email":"ana@gmail.com","self":true},
  "attendees":[{"email":"ana@gmail.com","organizer":true,"self":true,"responseStatus":"accepted"},
   {"email":"Sam@Example.com","displayName":"Sam Lee","responseStatus":"accepted"},
   {"email":"priya@contoso.com","responseStatus":"needsAction"},
   {"email":"room4@resource.calendar.google.com","resource":true,"responseStatus":"accepted"}]},
 {"id":"g2","status":"confirmed","summary":"Their review","start":{"dateTime":"2026-12-10T10:00:00Z"},"end":{"dateTime":"2026-12-10T11:00:00Z"},
  "organizer":{"email":"kim@example.com"},
  "attendees":[{"email":"kim@example.com","organizer":true,"responseStatus":"accepted"},{"email":"ana@gmail.com","self":true,"responseStatus":"tentative"}]}]}"#;

const FREE_BUSY: &str = r#"{"calendars":{
 "sam@example.com":{"busy":[{"start":"2026-12-09T09:00:00Z","end":"2026-12-09T09:30:00Z"}]},
 "priya@contoso.com":{"errors":[{"domain":"global","reason":"notFound"}],"busy":[]}}}"#;

#[tokio::test]
async fn guests_answers_invitations_and_free_busy() {
    let base = serve(vec![
        ("/events?", 200, INVITED),
        ("POST /freeBusy", 200, FREE_BUSY),
        (
            "sendUpdates=all",
            200,
            r#"{"id":"g1","status":"confirmed","start":{"dateTime":"2026-12-09T10:00:00Z"},"end":{"dateTime":"2026-12-09T11:00:00Z"}}"#,
        ),
        ("DELETE /calendars/ana%40gmail.com/events/g1?sendUpdates=all", 204, ""),
    ]);
    let c = Client::new("good", &base).unwrap();
    let evs = c.events("ana@gmail.com", "2026-12-01T00:00:00Z", "2027-01-01T00:00:00Z", None).await.unwrap();
    let cal = CalendarId::new("A:g");
    let mine = to_item(&evs[0], &cal, &TimeZone::UTC).unwrap();
    let who: Vec<_> = mine.guests.iter().map(|g| (g.address.as_str(), g.answer)).collect();
    assert_eq!(
        who,
        [("sam@example.com", Answer::Accepted), ("priya@contoso.com", Answer::None)],
        "you, the organizer and rooms left out"
    );
    assert_eq!(mine.guests[0].name, "Sam Lee", "name");
    assert!(mine.organizer.is_empty(), "your own event");
    let theirs = to_item(&evs[1], &cal, &TimeZone::UTC).unwrap();
    assert_eq!(theirs.organizer, "kim@example.com", "invited by someone else");
    assert!(theirs.guests.is_empty(), "you are not your own guest");

    let attendees = guests_body(&mine);
    assert_eq!(attendees[0]["email"], "sam@example.com", "guest sent");
    assert_eq!(attendees[0]["responseStatus"], "accepted", "answer kept");
    assert_eq!(attendees[1]["responseStatus"], "needsAction", "a new guest is asked");
    // Without sendUpdates=all Google sends no invitations: the mock answers only with it.
    let plain = Client::new("good", &base).unwrap();
    assert!(plain.put("ana@gmail.com", Some("g1"), "", &serde_json::json!({})).await.is_err(), "no sendUpdates by default");
    let notify = Client::new("good", &base).unwrap().send_updates(true);
    notify.put("ana@gmail.com", Some("g1"), "", &serde_json::json!({ "attendees": attendees })).await.unwrap();
    notify.delete("ana@gmail.com", "g1").await.unwrap();

    let people = ["sam@example.com".to_owned(), "priya@contoso.com".to_owned()];
    let fb = c.free_busy(&people, "2026-12-09T00:00:00Z", "2026-12-10T00:00:00Z").await.unwrap();
    assert_eq!(fb[0].busy, Some(vec![(1_796_806_800_000, 1_796_808_600_000)]), "busy times");
    assert_eq!(fb[1].busy, None, "not shared");
}
