//! The whole sync against a CardDAV server in a thread that keeps its files.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;

use timestack_core::contact_sync::from_card;

use super::*;

/// The files of the server: path, version and card.
type Files = Arc<Mutex<BTreeMap<String, (u32, String)>>>;

fn answer(files: &Files, req: &str) -> (u16, String) {
    let (head, body) = req.split_once("\r\n\r\n").unwrap();
    let mut words = head.split_whitespace();
    let (method, path) = (words.next().unwrap(), words.next().unwrap());
    let response = |href: &str, props: &str| {
        format!("<d:response><d:href>{href}</d:href><d:propstat><d:prop>{props}</d:prop></d:propstat></d:response>")
    };
    let many = |inner: &str| {
        let ns = r#"xmlns:d="DAV:" xmlns:r="urn:ietf:params:xml:ns:carddav""#;
        (207, format!("<d:multistatus {ns}>{inner}</d:multistatus>"))
    };
    let mut all = files.lock().unwrap();
    match (method, path) {
        ("PROPFIND", "/") => many(&response("/", "<d:current-user-principal><d:href>/me/</d:href></d:current-user-principal>")),
        ("PROPFIND", "/me/") => many(&response("/me/", "<r:addressbook-home-set><d:href>/ab/</d:href></r:addressbook-home-set>")),
        ("PROPFIND", "/ab/") => many(&response("/ab/main/", "<d:resourcetype><d:collection/><r:addressbook/></d:resourcetype>")),
        ("PROPFIND", _) => {
            many(&all.iter().map(|(p, (v, _))| response(p, &format!("<d:getetag>\"{v}\"</d:getetag>"))).collect::<String>())
        }
        ("REPORT", _) => many(
            &all.iter()
                .filter(|(p, _)| body.contains(&format!("<d:href>{p}</d:href>")))
                .map(|(p, (v, c))| response(p, &format!("<d:getetag>\"{v}\"</d:getetag><r:address-data>{c}</r:address-data>")))
                .collect::<String>(),
        ),
        ("GET", p) => all.get(p).map_or((404, String::new()), |(_, c)| (200, c.clone())),
        ("PUT", p) => {
            let v = all.get(p).map_or(1, |(v, _)| v + 1);
            all.insert(p.to_owned(), (v, body.to_owned()));
            (201, String::new())
        }
        ("DELETE", p) => (if all.remove(p).is_some() { 204 } else { 404 }, String::new()),
        _ => (405, String::new()),
    }
}

fn serve() -> (url::Url, Files) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = url::Url::parse(&format!("http://{}/", listener.local_addr().unwrap())).unwrap();
    let files = Files::default();
    let mine = files.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut s = stream.unwrap();
            let (mut req, mut buf) = (Vec::new(), [0u8; 16384]);
            loop {
                let n = s.read(&mut buf).unwrap();
                req.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&req).to_lowercase();
                let Some((head, body)) = text.split_once("\r\n\r\n") else { continue };
                let length = head.lines().find_map(|l| l.strip_prefix("content-length:").and_then(|v| v.trim().parse().ok()));
                if n == 0 || body.len() >= length.unwrap_or(0) {
                    break;
                }
            }
            let (code, body) = answer(&mine, &String::from_utf8_lossy(&req));
            let head = format!("HTTP/1.1 {code} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            s.write_all((head + &body).as_bytes()).unwrap();
        }
    });
    (base, files)
}

fn account() -> Id {
    Id::from_string("acct")
}

fn person(id: &str, name: &str, email: &str) -> Person {
    Person { id: Id::from_string(id), name: name.into(), emails: vec![email.into()], ..Person::default() }
}

fn card(name: &str, email: &str, more: &str) -> String {
    format!("BEGIN:VCARD\r\nVERSION:3.0\r\nFN:{name}\r\nEMAIL:{email}\r\n{more}X-KEEP:yes\r\nEND:VCARD\r\n")
}

struct World {
    store: Mutex<Store>,
    book: Book,
    files: Files,
}

impl World {
    /// Sam and Kim are on both sides, Zoe only here.
    fn new() -> Self {
        let (base, files) = serve();
        files.lock().unwrap().extend([
            ("/ab/main/sam.vcf".to_owned(), (1, card("Samuel Lee", "sam@example.com", "TEL:1\r\n"))),
            ("/ab/main/kim.vcf".to_owned(), (1, card("Kim", "kim@example.com", ""))),
        ]);
        let mut store = Store::open_in_memory().unwrap();
        let sam = Person { title: "Lead".into(), key: "KEY".into(), ..person("sam", "Sam Lee", "sam@example.com") };
        store.put_person(&sam).unwrap();
        // From an account that is not here anymore, as after a restore.
        let old = Some(PersonLink { account: Id::from_string("old"), id: "x".into() });
        store.put_person(&Person { link: old, ..person("kim", "Kim", "kim@example.com") }).unwrap();
        store.put_person(&person("zoe", "Zoe", "zoe@example.com")).unwrap();
        store.set_meta(&key(&account()), Some("{}")).unwrap();
        // The server takes any password.
        let password = Id::generate().unwrap().to_string();
        let book = tauri::async_runtime::block_on(Book::dav(&base, "ana", &password)).unwrap();
        Self { store: Mutex::new(store), book, files }
    }

    fn sync(&self, undo: i64) -> bool {
        tauri::async_runtime::block_on(run(&self.store, &self.book, &account(), undo)).unwrap()
    }

    fn here(&self, name: &str) -> Option<Person> {
        self.store.lock().unwrap().people().unwrap().into_iter().find(|p| p.name == name)
    }

    fn there(&self, name: &str) -> Option<Person> {
        let all = self.files.lock().unwrap();
        all.values().filter_map(|(_, c)| from_card(c)).find(|p| p.name == name)
    }

    /// Someone else changes a card at the account.
    fn edit(&self, path: &str, from: &str, to: &str) {
        let mut all = self.files.lock().unwrap();
        let (v, c) = all.get_mut(path).unwrap();
        assert!(c.contains(from), "{c}");
        *c = c.replace(from, to);
        *v += 1;
    }

    fn save(&self, p: Person) -> Person {
        save(&mut self.store.lock().unwrap(), p).unwrap()
    }
}

#[test]
fn the_first_sync_joins_both_address_books() {
    let w = World::new();
    assert!(w.sync(UNDO), "something changed here");
    let sam = w.here("Sam Lee").unwrap();
    assert_eq!((sam.id.as_str(), sam.phones.len(), sam.title.as_str(), sam.key.as_str()), ("sam", 1, "Lead", "KEY"));
    let there = w.there("Sam Lee").unwrap();
    assert_eq!((there.title.as_str(), there.phones.len()), ("Lead", 1), "the account got what it lacked");
    assert!(w.files.lock().unwrap().values().all(|(_, c)| c.contains("X-KEEP:yes") && !c.contains("KEY")), "never the key");
    assert_eq!(w.here("Kim").unwrap().link.unwrap().account, account(), "one person, now of this account");
    assert!(w.here("Zoe").unwrap().link.is_none() && w.there("Zoe").is_none(), "someone only here stays only here");
    assert!(!w.sync(UNDO), "nothing more to do");
    assert_eq!(w.store.lock().unwrap().people().unwrap().len(), 3);
}

#[test]
fn changes_on_both_sides_meet() {
    let w = World::new();
    w.sync(UNDO);
    let sam = w.here("Sam Lee").unwrap();
    w.save(Person { company: "Contoso".into(), link: None, ..sam });
    w.edit("/ab/main/sam.vcf", "TEL:1", "TEL:2");
    assert!(w.sync(UNDO));
    let (here, there) = (w.here("Sam Lee").unwrap(), w.there("Sam Lee").unwrap());
    assert_eq!((here.company.as_str(), here.phones.as_slice()), ("Contoso", ["2".to_owned()].as_slice()));
    assert!(differs(&here, &there).is_empty() && here.link.is_some(), "{there:?}");
    assert!(!w.sync(UNDO));
}

#[test]
fn someone_new_here_goes_to_the_account_asked_for() {
    let w = World::new();
    w.sync(UNDO);
    let link = |a: &str| Some(PersonLink { account: Id::from_string(a), id: "made up".into() });
    let new = w.save(Person { link: link("acct"), ..person("lou", "Lou", "lou@example.com") });
    assert_eq!(new.link.unwrap().id, "", "not there yet");
    assert!(
        w.save(Person { link: link("other"), ..person("max", "Max", "max@example.com") }).link.is_none(),
        "not a synced account"
    );
    w.sync(UNDO);
    assert!(w.there("Lou").is_some() && w.here("Lou").unwrap().link.unwrap().id.starts_with("/ab/main/"));
    w.sync(UNDO);
    assert_eq!(w.store.lock().unwrap().people().unwrap().len(), 5, "and is not read back as someone else");
}

#[test]
fn a_deletion_waits_for_undo() {
    let w = World::new();
    w.sync(UNDO);
    let kim = w.here("Kim").unwrap();
    assert_eq!(delete(&mut w.store.lock().unwrap(), &kim.id).unwrap(), Some(account()));
    w.sync(UNDO);
    assert!(w.there("Kim").is_some() && w.here("Kim").is_none(), "not sent yet, and not read back");
    w.save(kim.clone());
    w.sync(0);
    assert!(w.there("Kim").is_some() && w.here("Kim").is_some(), "taken back");
    delete(&mut w.store.lock().unwrap(), &kim.id).unwrap();
    w.sync(0);
    assert!(w.there("Kim").is_none());
    w.save(kim);
    w.sync(0);
    assert!(w.there("Kim").is_some(), "taken back after it was sent: added again");
    assert!(!w.sync(0));
}

#[test]
fn someone_deleted_there_goes_here_unless_something_would_be_lost() {
    let w = World::new();
    w.sync(UNDO);
    {
        let mut s = w.store.lock().unwrap();
        for p in s.people().unwrap() {
            if let Some(mut was) = seen(&s, &p.id).unwrap() {
                was.written = 0;
                put_seen(&mut s, &p.id, Some(&was)).unwrap();
            }
        }
    }
    let new = w.save(Person {
        link: Some(PersonLink { account: account(), id: String::new() }),
        ..person("lou", "Lou", "lou@example.com")
    });
    w.sync(UNDO);
    let lou = w.here("Lou").unwrap().link.unwrap().id;
    let all = std::mem::take(&mut *w.files.lock().unwrap());
    assert!(!w.sync(UNDO), "an empty list deletes nobody");
    w.files.lock().unwrap().extend(all.into_iter().filter(|(p, _)| p.contains("nobody")));
    w.files.lock().unwrap().insert("/ab/main/ann.vcf".into(), (1, card("Ann", "ann@example.com", "")));
    w.sync(UNDO);
    assert!(w.here("Kim").is_none() && w.here("Ann").is_some());
    let sam = w.here("Sam Lee").unwrap();
    assert!(sam.link.is_none() && sam.key == "KEY", "a key is only here");
    assert!(w.here("Lou").is_some_and(|p| p.id == new.id), "just written: {lou} may not be listed yet");
}

#[test]
fn stopping_keeps_everyone_here_and_there() {
    let w = World::new();
    w.sync(UNDO);
    let kim = w.here("Kim").unwrap();
    delete(&mut w.store.lock().unwrap(), &kim.id).unwrap();
    forget(&mut w.store.lock().unwrap(), &account()).unwrap();
    assert!(!w.sync(0) && w.there("Kim").is_some(), "nothing more goes there");
    let s = w.store.lock().unwrap();
    assert!(s.people().unwrap().iter().all(|p| p.link.is_none()));
    assert!(s.meta_prefixed("person-").unwrap().is_empty(), "nothing is left behind");
}

#[test]
fn contacts_are_read_every_ten_minutes_or_when_asked() {
    let a = Id::from_string("due");
    assert!(due(&a, 0) && !due(&a, EVERY - 1) && due(&a, EVERY));
    read_soon();
    assert!(due(&a, EVERY + 1));
}

#[test]
fn only_a_signed_in_account_must_allow_contacts() {
    let mut s = Store::open_in_memory().unwrap();
    let mut a = Account {
        id: account(),
        kind: AccountKind::Google,
        name: "Google".into(),
        url: String::new(),
        user: "ana@example.com".into(),
        space: None,
        synced: 0,
        error: None,
        mail: true,
        smtp: String::new(),
        login: String::new(),
        aliases: Vec::new(),
        manual: false,
    };
    assert!(!needs_sign_in(&s, &a).unwrap(), "off: nothing to ask");
    s.set_meta(&key(&a.id), Some("{}")).unwrap();
    assert!(needs_sign_in(&s, &a).unwrap());
    s.set_meta(&grant_key(&a.id), Some("1")).unwrap();
    assert!(!needs_sign_in(&s, &a).unwrap());
    s.set_meta(&refused_key(&a.id), Some("1")).unwrap();
    assert!(needs_sign_in(&s, &a).unwrap(), "refused since");
    a.kind = AccountKind::CalDav;
    assert!(!needs_sign_in(&s, &a).unwrap(), "a password is for the whole account");
}
