//! A CalDAV server in a thread, answering with canned replies.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

use super::*;

fn reply(body: &str, status: &str) -> String {
    format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/xml\r\nETag: \"e2\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

/// Starts the mock; returns its base URL and the requests it saw.
fn server() -> (url::Url, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = url::Url::parse(&format!("http://{}/", listener.local_addr().unwrap())).unwrap();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut s = stream.unwrap();
            let mut buf = vec![0u8; 65536];
            let n = s.read(&mut buf).unwrap();
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let line = req.lines().next().unwrap_or("").to_owned();
            log.lock().unwrap().push(line.clone());
            let auth_ok = req.contains("Authorization: Basic") || req.contains("authorization: Basic");
            let out = if !auth_ok || req.contains("Basic YW5hOndyb25n") {
                reply("", "401 Unauthorized")
            } else if line.starts_with("PROPFIND / ") {
                reply(
                    r#"<d:multistatus xmlns:d="DAV:"><d:response><d:href>/</d:href><d:propstat><d:prop><d:current-user-principal><d:href>/principals/ana/</d:href></d:current-user-principal></d:prop></d:propstat></d:response></d:multistatus>"#,
                    "207 Multi-Status",
                )
            } else if line.starts_with("PROPFIND /principals/ana/ ") {
                reply(
                    r#"<d:multistatus xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:response><d:href>/principals/ana/</d:href><d:propstat><d:prop><c:calendar-home-set><d:href>/cal/ana/</d:href></c:calendar-home-set></d:prop></d:propstat></d:response></d:multistatus>"#,
                    "207 Multi-Status",
                )
            } else if line.starts_with("PROPFIND /cal/ana/ ") {
                reply(
                    r##"<d:multistatus xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav" xmlns:a="http://apple.com/ns/ical/">
<d:response><d:href>/cal/ana/</d:href><d:propstat><d:prop><d:resourcetype><d:collection/></d:resourcetype></d:prop></d:propstat></d:response>
<d:response><d:href>/cal/ana/home/</d:href><d:propstat><d:prop><d:displayname>Home</d:displayname><a:calendar-color>#C4314BFF</a:calendar-color><d:resourcetype><d:collection/><c:calendar/></d:resourcetype><c:supported-calendar-component-set><c:comp name="VEVENT"/></c:supported-calendar-component-set></d:prop></d:propstat></d:response>
</d:multistatus>"##,
                    "207 Multi-Status",
                )
            } else if line.starts_with("REPORT /cal/ana/home/ ") {
                reply(
                    "<d:multistatus xmlns:d=\"DAV:\" xmlns:c=\"urn:ietf:params:xml:ns:caldav\"><d:response><d:href>/cal/ana/home/e1.ics</d:href><d:propstat><d:prop><d:getetag>\"e1\"</d:getetag><c:calendar-data>BEGIN:VCALENDAR&#13;\nBEGIN:VEVENT&#13;\nUID:e1&#13;\nDTSTART:20261124T120000Z&#13;\nDTEND:20261124T130000Z&#13;\nSUMMARY:Lunch &amp; plans&#13;\nEND:VEVENT&#13;\nEND:VCALENDAR</c:calendar-data></d:prop></d:propstat></d:response></d:multistatus>",
                    "207 Multi-Status",
                )
            } else if line.starts_with("PUT ") {
                if req.contains("If-Match: \"stale\"") || req.contains("if-match: \"stale\"") {
                    reply("", "412 Precondition Failed")
                } else {
                    reply("", "201 Created")
                }
            } else if line.starts_with("OPTIONS /cal/ana/home/ ") {
                "HTTP/1.1 200 OK\r\nDAV: 1, 3, access-control, calendar-access\r\nDAV: calendar-auto-schedule, calendar-schedule\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_owned()
            } else if line.starts_with("OPTIONS ") {
                "HTTP/1.1 200 OK\r\nDAV: 1, 2, calendar-access\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_owned()
            } else if line.starts_with("DELETE ") {
                reply("", "204 No Content")
            } else {
                reply("", "404 Not Found")
            };
            s.write_all(out.as_bytes()).unwrap();
        }
    });
    (base, seen)
}

#[tokio::test]
async fn discovers_reads_writes_and_deletes() {
    let (base, seen) = server();
    let c = Client::new(&base, "ana", "secret").unwrap();
    let cals = c.discover(&base).await.unwrap();
    assert_eq!(cals.len(), 1, "one calendar, the home collection left out");
    assert_eq!(cals[0].name, "Home", "name");
    assert_eq!(cals[0].color.as_deref(), Some("#C4314B"), "color without alpha");
    let from = Timestamp::from_second(1_790_000_000).unwrap();
    let to = Timestamp::from_second(1_800_000_000).unwrap();
    let res = c.events(&cals[0].url, from, to).await.unwrap();
    assert_eq!(res.len(), 1, "one event");
    assert_eq!(res[0].etag, "\"e1\"", "etag");
    let evs = crate::ics::parse(&res[0].ics);
    assert_eq!(evs[0].summary, "Lunch & plans", "entities and CR references decoded");
    let new_tag = c.put(&res[0].url, res[0].ics.clone(), Some(&res[0].etag)).await.unwrap();
    assert_eq!(new_tag, "\"e2\"", "new etag");
    assert!(
        matches!(c.put(&res[0].url, String::new(), Some("\"stale\"")).await, Err(CalendarError::Status(412))),
        "stale write refused"
    );
    c.delete(&res[0].url, "\"e2\"").await.unwrap();
    let log = seen.lock().unwrap().clone();
    assert!(log.iter().any(|l| l.starts_with("REPORT")), "asked with REPORT");
}

#[tokio::test]
async fn wrong_password_is_reported() {
    let (base, _) = server();
    let c = Client::new(&base, "ana", "wrong").unwrap();
    assert!(matches!(c.discover(&base).await, Err(CalendarError::Auth)), "401 is a sign-in problem");
}

#[tokio::test]
async fn the_password_goes_only_to_the_account_server_over_https() {
    let url = |u: &str| url::Url::parse(u).unwrap();
    assert!(
        matches!(Client::new(&url("http://dav.example.com/"), "ana", "pw"), Err(CalendarError::Unsafe(_))),
        "plain HTTP elsewhere"
    );
    assert!(
        matches!(Client::new(&url("https://ana:pw@dav.example.com/"), "ana", "pw"), Err(CalendarError::Unsafe(_))),
        "credentials in the address"
    );
    let c = Client::new(&url("https://caldav.icloud.com/"), "ana", "pw").unwrap();
    let away = url("https://calendars.example.net/ana/");
    assert!(matches!(c.delete(&away, "").await, Err(CalendarError::Unsafe(_))), "another server is refused before connecting");
    let downgrade = url("http://p42-caldav.icloud.com/ana/");
    assert!(matches!(c.delete(&downgrade, "").await, Err(CalendarError::Unsafe(_))), "no plain HTTP to a sibling");
    let (base, seen) = server();
    let local = Client::new(&base, "ana", "pw").unwrap();
    assert!(matches!(local.delete(&away, "").await, Err(CalendarError::Unsafe(_))), "a test server cannot send it elsewhere");
    assert!(seen.lock().unwrap().is_empty(), "nothing was sent");
}

#[tokio::test]
async fn finds_whether_the_server_sends_invitations() {
    let (base, _) = server();
    let c = Client::new(&base, "ana", "secret").unwrap();
    assert!(c.schedules(&base.join("/cal/ana/home/").unwrap()).await.unwrap(), "calendar-auto-schedule listed");
    assert!(!c.schedules(&base.join("/cal/ana/other/").unwrap()).await.unwrap(), "not listed");
}
