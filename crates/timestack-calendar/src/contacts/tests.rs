//! Google, Microsoft and a CardDAV server in a thread, answering by request.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

use super::*;

type Seen = Arc<Mutex<Vec<String>>>;

/// Starts a server; `answer` gets the request line and the whole request, and
/// says the status and the body (`{BASE}` becomes the server's address).
/// Returns the address and the requests it saw.
fn serve(answer: impl Fn(&str, &str) -> (u16, String) + Send + 'static) -> (String, Seen) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/", listener.local_addr().unwrap());
    let seen: Seen = Arc::default();
    let (log, me) = (seen.clone(), base.clone());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut s = stream.unwrap();
            let mut req = Vec::new();
            let mut buf = [0u8; 16384];
            loop {
                let n = s.read(&mut buf).unwrap();
                req.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&req).to_string();
                let Some((head, body)) = text.split_once("\r\n\r\n") else { continue };
                let length = head.lines().find_map(|l| {
                    l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap())
                });
                if n == 0 || body.len() >= length.unwrap_or(0) {
                    break;
                }
            }
            let req = String::from_utf8_lossy(&req).to_string();
            let line = req.lines().next().unwrap_or("").to_owned();
            let (code, body) = answer(&line, &req);
            let body = body.replace("{BASE}", &me);
            log.lock().unwrap().push(req);
            let resp = format!(
                "HTTP/1.1 {code} X\r\nContent-Type: text/plain\r\nETag: \"new\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            s.write_all(resp.as_bytes()).unwrap();
        }
    });
    (base, seen)
}

fn known(ids: &[(&str, &str)]) -> Known {
    ids.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect()
}

fn sam() -> Person {
    Person { name: "Sam Lee".into(), emails: vec!["sam@example.com".into()], ..Person::default() }
}

fn lines(seen: &Seen) -> Vec<String> {
    seen.lock().unwrap().iter().map(|r| r.lines().next().unwrap().to_owned()).collect()
}

#[tokio::test]
async fn google_reads_pages_then_changes_and_writes() {
    let (base, seen) = serve(|line, _| {
        let one = |n: u8| format!(r#"{{"resourceName":"people/c{n}","etag":"e{n}","names":[{{"displayName":"Person {n}"}}]}}"#);
        if line.contains("syncToken=old") {
            (410, "{}".into())
        } else if line.contains("syncToken=s1") {
            (200, r#"{"connections":[{"resourceName":"people/c1","metadata":{"deleted":true}}],"nextSyncToken":"s2"}"#.into())
        } else if line.contains("pageToken=p2") {
            (200, format!(r#"{{"connections":[{}],"nextSyncToken":"s1"}}"#, one(2)))
        } else if line.starts_with("GET /people/me/connections?") {
            (200, format!(r#"{{"connections":[{}],"nextPageToken":"p2"}}"#, one(1)))
        } else if line.starts_with("GET /people/c9?") {
            (404, "{}".into())
        } else if line.starts_with("GET /people/c1?") || line.starts_with("PATCH /people/c1:updateContact?") {
            (200, one(1))
        } else if line.starts_with("POST /people:createContact?") {
            (200, one(3))
        } else if line.starts_with("DELETE /people/c1:deleteContact ") {
            (200, "{}".into())
        } else {
            (403, r#"{"error":{"details":[{"reason":"SERVICE_DISABLED"}]}}"#.into())
        }
    });
    let book = Book::google(reqwest::Client::new(), "tok", &base).unwrap();
    let all = book.read(Some("old"), &known(&[("people/c1", ""), ("people/c7", "")])).await.unwrap();
    assert_eq!(
        (all.people.len(), all.missing.as_slice(), all.state.as_str()),
        (2, ["people/c7".to_owned()].as_slice(), "s1"),
        "expired: everyone"
    );
    let next = book.read(Some("s1"), &known(&[("people/c1", "")])).await.unwrap();
    assert_eq!((next.gone.as_slice(), next.people.len(), next.missing.len()), (["people/c1".to_owned()].as_slice(), 0, 0));
    assert_eq!(book.create(&sam()).await.unwrap().id, "people/c3");
    assert!(book.update("people/c1", &sam(), &[Field::Name, Field::Emails]).await.unwrap().is_some());
    assert_eq!(book.update("people/c9", &sam(), &[Field::Name]).await.unwrap(), None, "gone there");
    book.delete("people/c1").await.unwrap();
    let patch = seen.lock().unwrap().iter().find(|r| r.starts_with("PATCH")).unwrap().clone();
    assert!(patch.contains("updatePersonFields=names%2CemailAddresses") && patch.contains(r#""etag":"e1""#), "{patch}");

    assert!(
        matches!(book.delete("people/other").await, Err(CalendarError::NotShared(_))),
        "the API is off: no reason to sign in again"
    );
}

#[tokio::test]
async fn outlook_follows_a_folder_and_writes() {
    let one = |n: u8| format!(r#"{{"id":"A{n}","parentFolderId":"F 1","displayName":"Person {n}"}}"#);
    let (base, seen) = serve(move |line, _| {
        if line.starts_with("GET /me/contacts?") {
            (200, format!(r#"{{"value":[{}]}}"#, one(1)))
        } else if line.starts_with("GET /me/contactFolders/F%201/contacts/delta?") {
            (200, format!(r#"{{"value":[{}],"@odata.nextLink":"{{BASE}}page2"}}"#, one(1)))
        } else if line.starts_with("GET /page2 ") {
            (200, format!(r#"{{"value":[{}],"@odata.deltaLink":"{{BASE}}delta1"}}"#, one(2)))
        } else if line.starts_with("GET /delta1 ") {
            (200, r#"{"value":[{"id":"A1","@removed":{"reason":"deleted"}},{"id":"A2"},{"id":"A8"}],"@odata.deltaLink":"{BASE}delta2"}"#.into())
        } else if line.starts_with("GET /delta0 ") {
            (410, "{}".into())
        } else if line.starts_with("GET /me/contacts/A2?") || line.starts_with("PATCH /me/contacts/A2 ") {
            (200, one(2))
        } else if line.starts_with("POST /me/contacts ") {
            (201, one(3))
        } else if line.starts_with("DELETE /me/contacts/A2 ") {
            (204, String::new())
        } else {
            (404, "{}".into())
        }
    });
    let book = Book::outlook(reqwest::Client::new(), "tok", &base).unwrap();
    let all = book.read(Some(&format!("{base}delta0")), &known(&[("A7", "")])).await.unwrap();
    assert_eq!(
        (all.people.len(), all.missing.as_slice()),
        (2, ["A7".to_owned()].as_slice()),
        "expired: everyone, over two pages"
    );
    let next = book.read(Some(&all.state), &known(&[])).await.unwrap();
    assert_eq!(
        (next.people.len(), next.gone.as_slice()),
        (1, ["A1".to_owned(), "A8".to_owned()].as_slice()),
        "each change read whole"
    );
    assert!(next.state.ends_with("delta2"));
    assert!(book.read(Some("https://elsewhere.example/delta"), &known(&[])).await.is_err(), "the token goes nowhere else");
    assert_eq!(book.create(&sam()).await.unwrap().id, "A3");
    assert!(book.update("A2", &sam(), &[Field::Name]).await.unwrap().is_some());
    assert_eq!(book.update("A9", &sam(), &[Field::Name]).await.unwrap(), None, "gone there");
    book.delete("A2").await.unwrap();
    book.delete("A9").await.unwrap();
    let all = seen.lock().unwrap();
    assert!(all.iter().all(|r| r.contains("IdType=\"ImmutableId\"")), "IDs that stay");
}

const CARD: &str =
    "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:a\r\nFN:Sam Lee\r\nEMAIL;TYPE=WORK:sam@example.com\r\nX-KEEP:yes\r\nEND:VCARD\r\n";

fn multistatus(inner: &str) -> (u16, String) {
    let ns = r#"xmlns:d="DAV:" xmlns:r="urn:ietf:params:xml:ns:carddav" xmlns:s="http://calendarserver.org/ns/""#;
    (207, format!("<d:multistatus {ns}>{inner}</d:multistatus>"))
}

fn response(href: &str, props: &str) -> String {
    format!("<d:response><d:href>{href}</d:href><d:propstat><d:prop>{props}</d:prop></d:propstat></d:response>")
}

#[tokio::test]
async fn a_carddav_server_reads_what_changed_and_writes() {
    let (base, seen) = serve(|line, _| {
        let book = "<d:resourcetype><d:collection/><r:addressbook/></d:resourcetype>";
        let read_only = "<d:current-user-privilege-set><d:privilege><d:read/></d:privilege></d:current-user-privilege-set>";
        let file = |n: &str, etag: &str| {
            response(&format!("/ab/ana/main/{n}.vcf"), &format!("<d:getetag>{etag}</d:getetag><d:resourcetype/>"))
        };
        if line.starts_with("PROPFIND / ") {
            multistatus(&response("/", "<d:current-user-principal><d:href>/p/ana/</d:href></d:current-user-principal>"))
        } else if line.starts_with("PROPFIND /p/ana/ ") {
            multistatus(&response("/p/ana/", "<r:addressbook-home-set><d:href>/ab/ana/</d:href></r:addressbook-home-set>"))
        } else if line.starts_with("PROPFIND /ab/ana/ ") {
            multistatus(&format!(
                "{}{}{}",
                response("/ab/ana/", "<d:resourcetype><d:collection/></d:resourcetype>"),
                response("/ab/ana/system/", &format!("{book}{read_only}")),
                response("/ab/ana/main/", &format!("{book}<s:getctag>7</s:getctag>")),
            ))
        } else if line.starts_with("PROPFIND /ab/ana/main/ ") {
            let me = response("/ab/ana/main/", &format!("<d:getetag>x</d:getetag>{book}"));
            multistatus(&format!("{me}{}{}{}", file("a", "1"), file("b", "2"), file("team", "3")))
        } else if line.starts_with("REPORT /ab/ana/main/ ") {
            let card = |n: &str, text: &str| {
                response(
                    &format!("/ab/ana/main/{n}.vcf"),
                    &format!("<d:getetag>1</d:getetag><r:address-data>{text}</r:address-data>"),
                )
            };
            multistatus(&format!("{}{}", card("a", CARD), card("team", "BEGIN:VCARD\r\nKIND:group\r\nFN:Team\r\nEND:VCARD\r\n")))
        } else if line.starts_with("GET /ab/ana/main/a.vcf ") {
            (200, CARD.into())
        } else if line.starts_with("PUT /ab/ana/main/") {
            (201, String::new())
        } else {
            (404, String::new())
        }
    });
    let base = url::Url::parse(&base).unwrap();
    // The server takes any password.
    let password = timestack_core::Id::generate().unwrap().to_string();
    let book = Book::dav(&base, "ana", &password).await.unwrap();
    let was = known(&[("/ab/ana/main/b.vcf", "2"), ("/ab/ana/main/old.vcf", "1"), ("/ab/ana/shared/x.vcf", "1")]);
    let all = book.read(None, &was).await.unwrap();
    assert_eq!(
        (all.people.len(), all.people[0].id.as_str()),
        (1, "/ab/ana/main/a.vcf"),
        "only what changed; a group is no person"
    );
    assert_eq!(all.missing, ["/ab/ana/main/old.vcf"], "a book that is not there takes nobody away");
    let before = lines(&seen).len();
    assert_eq!(book.read(Some(&all.state), &was).await.unwrap().people.len(), 0);
    assert_eq!(lines(&seen).len(), before, "nothing changed: nothing asked");
    let new = book.create(&sam()).await.unwrap();
    assert!(new.id.starts_with("/ab/ana/main/") && new.id.ends_with(".vcf") && new.etag == "\"new\"");
    let mut p = sam();
    p.emails.push("sl@example.com".into());
    let r = book.update("/ab/ana/main/a.vcf", &p, &[Field::Emails]).await.unwrap().unwrap();
    assert_eq!(r.person.emails.len(), 2);
    let put = seen.lock().unwrap().last().unwrap().clone();
    assert!(
        put.contains("X-KEEP:yes")
            && put.contains("EMAIL;TYPE=WORK:sam@example.com")
            && put.to_lowercase().contains("if-match: \"new\""),
        "{put}"
    );
    assert_eq!(book.update("/ab/ana/main/z.vcf", &p, &[Field::Emails]).await.unwrap(), None, "gone there");
    book.delete("/ab/ana/main/z.vcf").await.unwrap();
}
