//! The contacts of a Microsoft account through Microsoft Graph.
//!
//! Feature doc: docs/features/38-contacts.md

use reqwest::Method;
use serde_json::{Value, json};
use timestack_core::contact_sync::Field;
use timestack_core::{Birthday, Person};

use super::{Api, Changes, Known, Remote, array, entries, gone_is_none, missing, text};
use crate::{CalendarError, Result};

/// What is read of a person.
const FIELDS: &str = "id,parentFolderId,displayName,givenName,surname,emailAddresses,mobilePhone,businessPhones,homePhones,\
companyName,jobTitle,birthday,homeAddress,businessAddress,otherAddress,businessHomePage,personalNotes,lastModifiedDateTime";
/// Outlook keeps this many addresses, and this many numbers of each kind.
const EMAILS: usize = 3;
const PHONES: usize = 2;
/// The year Outlook writes for a birthday without one.
const NO_YEAR: i16 = 1604;
const ADDRESSES: [&str; 3] = ["homeAddress", "businessAddress", "otherAddress"];

/// The Contacts folder of an account.
pub struct Outlook(pub(super) Api);

impl Outlook {
    pub(super) async fn read(&self, state: Option<&str>, known: &Known) -> Result<Changes> {
        if let Some(link) = state {
            match self.changed(link).await {
                // The place to go on from expired.
                Err(CalendarError::Status(400 | 404 | 410)) => {}
                r => return r,
            }
        }
        // Changes are followed by folder, and a contact says which one it is in.
        let mut url = self.0.at(&["me", "contacts"])?;
        url.query_pairs_mut().append_pair("$select", "id,parentFolderId").append_pair("$top", "1");
        let any = self.0.call(Method::GET, url, None).await?;
        let folder = array(&any, "value").first().map(|c| text(c, "parentFolderId")).filter(|f| !f.is_empty());
        let Some(folder) = folder else {
            return Ok(Changes::default());
        };
        let mut url = self.0.at(&["me", "contactFolders", &folder, "contacts", "delta"])?;
        url.query_pairs_mut().append_pair("$select", FIELDS);
        let (all, state) = self.pages(url).await?;
        let people: Vec<Remote> = all.iter().filter(|c| c.get("@removed").is_none()).filter_map(remote).collect();
        Ok(Changes { missing: missing(known, people.iter().map(|r| &r.id)), people, gone: Vec::new(), state })
    }

    /// Every page from `url` on, and the link for the changes after them.
    async fn pages(&self, mut url: url::Url) -> Result<(Vec<Value>, String)> {
        let mut all = Vec::new();
        loop {
            let v = self.0.call(Method::GET, url, None).await?;
            all.extend(array(&v, "value").iter().cloned());
            let next = text(&v, "@odata.nextLink");
            if next.is_empty() {
                return Ok((all, text(&v, "@odata.deltaLink")));
            }
            url = crate::same_origin(&self.0.base, &next)?;
        }
    }

    async fn changed(&self, link: &str) -> Result<Changes> {
        let (all, state) = self.pages(crate::same_origin(&self.0.base, link)?).await?;
        let mut out = Changes { state, ..Changes::default() };
        for c in all {
            let id = text(&c, "id");
            if c.get("@removed").is_some() {
                out.gone.push(id);
                continue;
            }
            // A change can come with only some of its fields.
            match gone_is_none(self.one(&id).await)? {
                Some(v) => out.people.extend(remote(&v)),
                None => out.gone.push(id),
            }
        }
        Ok(out)
    }

    async fn one(&self, id: &str) -> Result<Value> {
        let mut url = self.0.at(&["me", "contacts", id])?;
        url.query_pairs_mut().append_pair("$select", FIELDS);
        self.0.call(Method::GET, url, None).await
    }

    pub(super) async fn create(&self, p: &Person) -> Result<Remote> {
        let body = patch(&Value::Null, p, &Field::ALL);
        read_back(&self.0.call(Method::POST, self.0.at(&["me", "contacts"])?, Some(&body)).await?)
    }

    pub(super) async fn update(&self, id: &str, p: &Person, fields: &[Field]) -> Result<Remote> {
        let now = self.one(id).await?;
        let body = patch(&now, p, fields);
        read_back(&self.0.call(Method::PATCH, self.0.at(&["me", "contacts", id])?, Some(&body)).await?)
    }

    pub(super) async fn delete(&self, id: &str) -> Result<()> {
        self.0.call(Method::DELETE, self.0.at(&["me", "contacts", id])?, None).await.map(|_| ())
    }
}

fn read_back(v: &Value) -> Result<Remote> {
    remote(v).ok_or_else(|| CalendarError::Parse("a contact without a name".into()))
}

fn strings(v: &Value, key: &str) -> Vec<String> {
    array(v, key).iter().filter_map(|x| x.as_str().map(|s| s.trim().to_owned())).filter(|s| !s.is_empty()).collect()
}

fn joined(parts: Vec<String>, between: &str) -> String {
    parts.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(between)
}

fn address(v: &Value) -> String {
    let town = joined(vec![text(v, "city"), text(v, "state"), text(v, "postalCode")], " ");
    joined(vec![text(v, "street").replace("\r\n", "\n"), town, text(v, "countryOrRegion")], "\n")
}

/// The first of the three addresses that has anything.
fn main_address(v: &Value) -> Option<(&'static str, String)> {
    ADDRESSES.into_iter().find_map(|k| v.get(k).map(address).filter(|a| !a.is_empty()).map(|a| (k, a)))
}

fn birthday(v: &Value) -> Option<Birthday> {
    let b = Birthday::parse(text(v, "birthday").get(..10)?)?;
    Some(if b.year == Some(NO_YEAR) { Birthday { year: None, ..b } } else { b })
}

fn remote(v: &Value) -> Option<Remote> {
    let name = text(v, "displayName");
    let mut phones = vec![text(v, "mobilePhone")];
    phones.extend(strings(v, "businessPhones"));
    phones.extend(strings(v, "homePhones"));
    let person = Person {
        name: if name.is_empty() { joined(vec![text(v, "givenName"), text(v, "surname")], " ") } else { name },
        emails: array(v, "emailAddresses").iter().map(|e| text(e, "address")).collect(),
        phones,
        company: text(v, "companyName"),
        title: text(v, "jobTitle"),
        birthday: birthday(v),
        address: main_address(v).map(|(_, a)| a).unwrap_or_default(),
        links: vec![text(v, "businessHomePage")],
        notes: text(v, "personalNotes"),
        ..Person::default()
    }
    .cleaned()?;
    Some(Remote {
        id: text(v, "id"),
        before: Vec::new(),
        etag: text(v, "@odata.etag"),
        stamp: crate::rfc3339_ms(&text(v, "lastModifiedDateTime")).unwrap_or(0),
        person,
    })
}

/// Puts numbers into Outlook's kinds (mobile, business, home): one that is there
/// stays in its kind, a new one goes where there is room.
fn phones(now: &Value, wanted: &[String]) -> (Option<String>, Vec<String>, Vec<String>) {
    let mut left = wanted.to_vec();
    let mut take = |x: &String| left.iter().position(|w| w == x).map(|i| left.remove(i));
    let mut mobile = take(&text(now, "mobilePhone"));
    let mut business: Vec<String> = strings(now, "businessPhones").iter().filter_map(&mut take).collect();
    let mut home: Vec<String> = strings(now, "homePhones").iter().filter_map(&mut take).collect();
    for n in left {
        if mobile.is_none() {
            mobile = Some(n);
        } else if business.len() < PHONES {
            business.push(n);
        } else if home.len() < PHONES {
            home.push(n);
        }
    }
    (mobile, business, home)
}

/// The change that writes parts of a person into Outlook's record of them.
fn patch(now: &Value, p: &Person, fields: &[Field]) -> Value {
    let mut out = json!({});
    for f in fields {
        match f {
            Field::Name => {
                let (given, family) = p.name.rsplit_once(' ').unwrap_or((&p.name, ""));
                out["displayName"] = json!(p.name);
                out["givenName"] = json!(given);
                out["surname"] = json!(family);
            }
            Field::Emails => {
                let read = |x: &Value| Some(text(x, "address").to_lowercase()).filter(|t| timestack_core::contact::is_address(t));
                let new = |w: &str| json!({ "name": p.name, "address": w });
                let mut all = entries(array(now, "emailAddresses"), read, &p.emails, new);
                all.truncate(EMAILS);
                out["emailAddresses"] = Value::Array(all);
            }
            Field::Phones => {
                let (mobile, business, home) = phones(now, &p.phones);
                out["mobilePhone"] = json!(mobile);
                out["businessPhones"] = json!(business);
                out["homePhones"] = json!(home);
            }
            Field::Company => out["companyName"] = json!(p.company),
            Field::Title => out["jobTitle"] = json!(p.title),
            Field::Birthday => {
                let day = p.birthday.map(|b| format!("{:04}-{:02}-{:02}T11:59:00Z", b.year.unwrap_or(NO_YEAR), b.month, b.day));
                out["birthday"] = json!(day);
            }
            Field::Address => {
                let key = main_address(now).map_or(ADDRESSES[0], |(k, _)| k);
                out[key] = json!({ "street": p.address, "city": "", "state": "", "postalCode": "", "countryOrRegion": "" });
            }
            Field::Links => {
                // Outlook keeps one page. One TimeStack does not show stays, unless there is another to put there.
                let page = text(now, "businessHomePage");
                if let Some(l) = p.links.iter().find(|l| **l == page).or_else(|| p.links.first()) {
                    out["businessHomePage"] = json!(l);
                } else if timestack_core::contact::is_link(&page) {
                    out["businessHomePage"] = json!("");
                }
            }
            Field::Notes => out["personalNotes"] = json!(p.notes),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_contact_is_read_and_changed_in_place() {
        let v = json!({
            "@odata.etag": "W/\"1\"", "id": "A1", "displayName": "Sam Lee", "lastModifiedDateTime": "2026-12-01T10:00:00Z",
            "emailAddresses": [
                { "name": "Sam at work", "address": "Sam@Example.com" },
                { "name": "x", "address": "/o=ExchangeLabs/cn=x" }
            ],
            "mobilePhone": null, "businessPhones": ["1", "2"], "homePhones": ["3"], "birthday": "1604-05-04T11:59:00Z",
            "homeAddress": {},
            "businessAddress": { "street": "1 First St", "city": "Town", "postalCode": "123", "countryOrRegion": "Norway" },
            "businessHomePage": "http://old.example.com", "companyName": "Contoso", "jobTitle": null, "personalNotes": ""
        });
        let r = remote(&v).unwrap();
        assert_eq!((r.person.emails.as_slice(), r.person.phones.len()), (["sam@example.com".to_owned()].as_slice(), 3));
        assert_eq!(r.person.birthday, Birthday::parse("--05-04"), "a birthday without a year");
        assert_eq!(r.person.address, "1 First St\nTown 123\nNorway");
        assert!(r.person.links.is_empty() && Some(r.stamp) == crate::rfc3339_ms("2026-12-01T10:00:00Z"));
        let mut p = r.person;
        p.phones = ["2", "3", "4", "5", "6", "7", "8"].map(str::to_owned).to_vec();
        p.emails.push("new@example.com".into());
        p.address = "2 Second St".into();
        let b = patch(&v, &p, &[Field::Phones, Field::Emails, Field::Address, Field::Links, Field::Birthday]);
        assert_eq!(b["mobilePhone"], "4", "a new number goes where there is room");
        assert_eq!((&b["businessPhones"], &b["homePhones"]), (&json!(["2", "5"]), &json!(["3", "6"])), "each stays in its kind");
        assert_eq!(b["emailAddresses"].as_array().unwrap().len(), 3, "what cannot be read stays");
        assert_eq!(b["emailAddresses"][0]["name"], "Sam at work");
        assert_eq!((&b["businessAddress"]["street"], b.get("homeAddress")), (&json!("2 Second St"), None));
        assert_eq!(b.get("businessHomePage"), None, "a page TimeStack does not show stays");
        assert_eq!(b["birthday"], "1604-05-04T11:59:00Z");
        p.birthday = None;
        assert_eq!(patch(&v, &p, &[Field::Birthday])["birthday"], Value::Null);
    }
}
