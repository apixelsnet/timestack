//! Google Contacts through the People API.
//!
//! Feature doc: docs/features/38-contacts.md

use reqwest::Method;
use serde_json::{Value, json};
use timestack_core::contact_sync::Field;
use timestack_core::{Birthday, Person};

use super::{Api, Changes, Known, Remote, array, entries, missing, text};
use crate::{CalendarError, Result};

/// What is read of a person.
const FIELDS: &str = "names,emailAddresses,phoneNumbers,organizations,birthdays,addresses,urls,biographies,metadata";
/// Only what is in the user's contacts, not what people show on their own profile.
const SOURCE: &str = "READ_SOURCE_TYPE_CONTACT";

/// Google Contacts of an account.
pub struct Google(pub(super) Api);

impl Google {
    pub(super) async fn read(&self, state: Option<&str>, known: &Known) -> Result<Changes> {
        match self.list(state, known).await {
            // The place to go on from lasts seven days.
            Err(CalendarError::Status(400 | 410)) if state.is_some() => self.list(None, known).await,
            r => r,
        }
    }

    async fn list(&self, state: Option<&str>, known: &Known) -> Result<Changes> {
        let mut out = Changes::default();
        let mut page = String::new();
        loop {
            let mut url = self.0.at(&["people", "me", "connections"])?;
            url.query_pairs_mut()
                .append_pair("personFields", FIELDS)
                .append_pair("sources", SOURCE)
                .append_pair("pageSize", "1000")
                .append_pair("requestSyncToken", "true");
            if let Some(s) = state {
                url.query_pairs_mut().append_pair("syncToken", s);
            }
            if !page.is_empty() {
                url.query_pairs_mut().append_pair("pageToken", &page);
            }
            let v = self.0.call(Method::GET, url, None).await?;
            for p in array(&v, "connections") {
                if p.pointer("/metadata/deleted").and_then(Value::as_bool) == Some(true) {
                    out.gone.push(text(p, "resourceName"));
                } else {
                    out.people.extend(remote(p));
                }
            }
            page = text(&v, "nextPageToken");
            if page.is_empty() {
                out.state = text(&v, "nextSyncToken");
                break;
            }
        }
        if state.is_none() {
            out.missing = missing(known, out.people.iter().flat_map(|r| r.before.iter().chain([&r.id])));
        }
        Ok(out)
    }

    /// `people/c1`, with an action such as `:deleteContact`.
    fn person(&self, id: &str, action: &str) -> Result<url::Url> {
        let id = id.strip_prefix("people/").unwrap_or(id);
        self.0.at(&["people", &format!("{id}{action}")])
    }

    pub(super) async fn create(&self, p: &Person) -> Result<Remote> {
        let mut body = json!({});
        apply(&mut body, p, &Field::ALL);
        let mut url = self.0.at(&["people:createContact"])?;
        url.query_pairs_mut().append_pair("personFields", FIELDS).append_pair("sources", SOURCE);
        read_back(&self.0.call(Method::POST, url, Some(&body)).await?)
    }

    pub(super) async fn update(&self, id: &str, p: &Person, fields: &[Field]) -> Result<Remote> {
        let mut url = self.person(id, "")?;
        url.query_pairs_mut().append_pair("personFields", FIELDS).append_pair("sources", SOURCE);
        let now = self.0.call(Method::GET, url, None).await?;
        let mut body = now.clone();
        let mask = apply(&mut body, p, fields);
        let mut url = self.person(id, ":updateContact")?;
        url.query_pairs_mut()
            .append_pair("updatePersonFields", &mask.join(","))
            .append_pair("personFields", FIELDS)
            .append_pair("sources", SOURCE);
        // With the version just read: Google refuses when it changed since.
        read_back(&self.0.call(Method::PATCH, url, Some(&body)).await?)
    }

    pub(super) async fn delete(&self, id: &str) -> Result<()> {
        self.0.call(Method::DELETE, self.person(id, ":deleteContact")?, None).await.map(|_| ())
    }
}

fn read_back(v: &Value) -> Result<Remote> {
    remote(v).ok_or_else(|| CalendarError::Parse("a contact without a name".into()))
}

/// The entry marked primary, else the first one.
fn main<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    let all = array(v, key);
    all.iter().find(|x| x.pointer("/metadata/primary").and_then(Value::as_bool) == Some(true)).or_else(|| all.first())
}

fn values(v: &Value, key: &str) -> Vec<String> {
    let first = main(v, key).map(|x| text(x, "value"));
    let mut out: Vec<String> = array(v, key).iter().map(|x| text(x, "value")).filter(|x| !x.is_empty()).collect();
    if let Some(i) = first.and_then(|f| out.iter().position(|x| *x == f)) {
        out[..=i].rotate_right(1);
    }
    out
}

fn birthday(v: &Value) -> Option<Birthday> {
    array(v, "birthdays").iter().find_map(|b| {
        let n = |k: &str| b.pointer(&format!("/date/{k}")).and_then(Value::as_i64).filter(|n| *n > 0);
        let year = n("year").map_or_else(|| "-".to_owned(), |y| format!("{y:04}"));
        Birthday::parse(&format!("{year}-{:02}-{:02}", n("month")?, n("day")?))
    })
}

fn remote(v: &Value) -> Option<Remote> {
    let name = main(v, "names")
        .map(|n| Some(text(n, "displayName")).filter(|s| !s.is_empty()).unwrap_or_else(|| text(n, "unstructuredName")));
    let org = main(v, "organizations");
    let person = Person {
        name: name.unwrap_or_default(),
        emails: values(v, "emailAddresses"),
        phones: values(v, "phoneNumbers"),
        company: org.map(|o| text(o, "name")).unwrap_or_default(),
        title: org.map(|o| text(o, "title")).unwrap_or_default(),
        birthday: birthday(v),
        address: main(v, "addresses").map(|a| text(a, "formattedValue")).unwrap_or_default(),
        links: values(v, "urls"),
        notes: main(v, "biographies").map(|b| text(b, "value")).unwrap_or_default(),
        ..Person::default()
    }
    .cleaned()?;
    let sources = v.pointer("/metadata/sources").and_then(Value::as_array);
    let stamp = sources.into_iter().flatten().filter_map(|s| crate::rfc3339_ms(&text(s, "updateTime"))).max().unwrap_or(0);
    let before = v.pointer("/metadata/previousResourceNames").and_then(Value::as_array);
    let before = before.into_iter().flatten().filter_map(|s| s.as_str().map(str::to_owned)).collect();
    Some(Remote { id: text(v, "resourceName"), before, etag: text(v, "etag"), stamp, person })
}

/// One field that can be there once, or not at all.
fn single(on: bool, v: &Value) -> Value {
    if on { json!([v]) } else { json!([]) }
}

/// Replaces the main entry of a list with a changed one, or takes it out.
fn replace_main(v: &Value, key: &str, change: impl FnOnce(&mut Value) -> bool) -> Value {
    let mut all = array(v, key).to_vec();
    let i = main(v, key).and_then(|m| array(v, key).iter().position(|x| std::ptr::eq(x, m)));
    let mut entry = i.map_or_else(|| json!({}), |i| all[i].clone());
    let stays = change(&mut entry);
    match (i, stays) {
        (Some(i), true) => all[i] = entry,
        (Some(i), false) => {
            all.remove(i);
        }
        (None, true) => all.push(entry),
        (None, false) => {}
    }
    Value::Array(all)
}

/// Writes parts of a person into Google's record of them; returns the names of
/// Google's fields that changed.
fn apply(v: &mut Value, p: &Person, fields: &[Field]) -> Vec<&'static str> {
    let list = |v: &Value, key: &str, wanted: &[String], keep: fn(&str) -> bool| {
        let read = |x: &Value| Some(text(x, "value")).filter(|t| keep(t));
        Value::Array(entries(array(v, key), read, wanted, |w| json!({ "value": w })))
    };
    let mut mask = Vec::new();
    for f in fields {
        let (key, value) = match f {
            Field::Name => ("names", single(!p.name.is_empty(), &json!({ "unstructuredName": p.name }))),
            Field::Emails => {
                let read = |x: &Value| Some(text(x, "value").to_lowercase()).filter(|t| timestack_core::contact::is_address(t));
                let all = entries(array(v, "emailAddresses"), read, &p.emails, |w| json!({ "value": w }));
                ("emailAddresses", Value::Array(all))
            }
            Field::Phones => ("phoneNumbers", list(v, "phoneNumbers", &p.phones, |_| true)),
            Field::Links => ("urls", list(v, "urls", &p.links, timestack_core::contact::is_link)),
            Field::Company | Field::Title => {
                let all = replace_main(v, "organizations", |o| {
                    o["name"] = json!(p.company);
                    o["title"] = json!(p.title);
                    !(p.company.is_empty() && p.title.is_empty())
                });
                ("organizations", all)
            }
            Field::Birthday => {
                let date = p.birthday.map(|b| match b.year {
                    Some(y) => json!({ "year": y, "month": b.month, "day": b.day }),
                    None => json!({ "month": b.month, "day": b.day }),
                });
                ("birthdays", single(date.is_some(), &json!({ "date": date })))
            }
            Field::Address => {
                let all = replace_main(v, "addresses", |a| {
                    // The parts of the old address (street, city) would contradict the new text.
                    let kind = a.get("type").cloned();
                    *a = json!({ "formattedValue": p.address });
                    if let Some(k) = kind {
                        a["type"] = k;
                    }
                    !p.address.is_empty()
                });
                ("addresses", all)
            }
            Field::Notes => {
                ("biographies", single(!p.notes.is_empty(), &json!({ "value": p.notes, "contentType": "TEXT_PLAIN" })))
            }
        };
        v[key] = value;
        if !mask.contains(&key) {
            mask.push(key);
        }
    }
    mask
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sam() -> Value {
        json!({
            "resourceName": "people/c1", "etag": "e1",
            "metadata": {
                "sources": [{ "type": "CONTACT", "id": "1", "etag": "s1", "updateTime": "2026-12-01T10:00:00.5Z" }],
                "previousResourceNames": ["people/c0"]
            },
            "names": [{ "displayName": "Sam Lee", "givenName": "Sam", "familyName": "Lee" }],
            "emailAddresses": [
                { "value": "Old@example.com", "type": "home" },
                { "value": "sam@example.com", "type": "work", "metadata": { "primary": true } }
            ],
            "phoneNumbers": [{ "value": "+1 555 0100", "type": "mobile" }],
            "organizations": [{ "name": "Contoso", "title": "Lead", "department": "Sales" }],
            "birthdays": [{ "date": { "month": 5, "day": 4 } }],
            "addresses": [{ "formattedValue": "1 First St\nTown", "streetAddress": "1 First St", "city": "Town", "type": "home" }],
            "urls": [{ "value": "http://old.example.com" }, { "value": "https://example.com" }],
            "biographies": [{ "value": "Met in Oslo" }]
        })
    }

    #[test]
    fn a_contact_is_read_and_changed_in_place() {
        let mut v = sam();
        let r = remote(&v).unwrap();
        assert_eq!((r.id.as_str(), r.before.as_slice()), ("people/c1", ["people/c0".to_owned()].as_slice()));
        assert_eq!(Some(r.stamp), crate::rfc3339_ms("2026-12-01T10:00:00.5Z"));
        assert_eq!(r.person.emails, ["sam@example.com", "old@example.com"], "the main one first");
        assert_eq!((r.person.birthday, r.person.links.len()), (Birthday::parse("--05-04"), 1));
        let mut p = r.person;
        p.emails = vec!["sam@example.com".into(), "new@example.com".into()];
        p.links.clear();
        p.company = "Fabrikam".into();
        p.address = "2 Second St".into();
        p.birthday = Birthday::parse("1990-05-04");
        let fields = [Field::Emails, Field::Links, Field::Company, Field::Title, Field::Address, Field::Birthday];
        let mask = apply(&mut v, &p, &fields);
        assert_eq!(mask, ["emailAddresses", "urls", "organizations", "addresses", "birthdays"], "each once");
        let emails = v["emailAddresses"].as_array().unwrap();
        assert_eq!(emails.len(), 2, "one gone, one new");
        assert_eq!((&emails[0]["type"], &emails[1]["value"]), (&json!("work"), &json!("new@example.com")), "a label stays");
        assert_eq!(v["urls"], json!([{ "value": "http://old.example.com" }]), "a link TimeStack does not keep stays");
        let org = &v["organizations"][0];
        assert_eq!((&org["name"], &org["department"]), (&json!("Fabrikam"), &json!("Sales")), "the department stays");
        assert_eq!(v["addresses"], json!([{ "formattedValue": "2 Second St", "type": "home" }]));
        assert_eq!(v["birthdays"], json!([{ "date": { "year": 1990, "month": 5, "day": 4 } }]));
        p.notes.clear();
        p.address.clear();
        apply(&mut v, &p, &[Field::Notes, Field::Address]);
        assert_eq!((&v["biographies"], &v["addresses"]), (&json!([]), &json!([])), "emptied");
    }
}
