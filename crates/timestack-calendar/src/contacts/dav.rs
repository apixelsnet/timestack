//! Address books on a CardDAV server (RFC 6352), with the user name and password
//! of the CalDAV account.
//!
//! Feature doc: docs/features/38-contacts.md

use timestack_core::contact_sync::{Field, edit_card, from_card, is_group, new_card};
use timestack_core::{Id, Person};
use url::Url;

use super::{Changes, Known, Remote, missing};
use crate::caldav::{Client, propfind_body};
use crate::xml::Node;
use crate::{CalendarError, Result};

const KIND: &str = "text/vcard; charset=utf-8";
/// People read with one request.
const BATCH: usize = 80;

/// An address book on the server.
struct AddressBook {
    url: Url,
    /// Changes whenever anything in it does; empty when the server has none.
    version: String,
}

/// The address books of an account that may be written to.
pub struct Dav {
    client: Client,
    books: Vec<AddressBook>,
}

/// Where the address books of a calendar server are looked for: large providers
/// keep them on a server of their own.
fn servers(base: &Url) -> Vec<Url> {
    let host = base.host_str().unwrap_or_default();
    let other = if host == "caldav.icloud.com" || host.ends_with("-caldav.icloud.com") {
        Some("contacts.icloud.com".to_owned())
    } else {
        host.strip_prefix("caldav.").map(|rest| format!("carddav.{rest}"))
    };
    let mut out = Vec::new();
    if let Some(other) = other {
        let mut url = base.clone();
        if url.set_host(Some(&other)).is_ok() {
            url.set_path("/");
            out.push(url);
        }
    }
    out.push(base.clone());
    out
}

fn responses(root: &Node) -> Vec<&Node> {
    let mut out = Vec::new();
    root.find_all("response", &mut out);
    out
}

/// Whether an address book may be changed: a server that says nothing about it lets one try.
fn writable(r: &Node) -> bool {
    r.find("current-user-privilege-set")
        .is_none_or(|p| ["all", "write", "write-content", "bind"].iter().any(|n| p.find(n).is_some()))
}

impl Dav {
    pub(super) async fn discover(base: &Url, user: &str, password: &str) -> Result<Self> {
        let mut first = None;
        for server in servers(base) {
            let client = Client::new(&server, user, password)?;
            match books(&client, &server).await {
                Ok(books) if !books.is_empty() => return Ok(Self { client, books }),
                Ok(_) => {}
                Err(e) => first = first.or(Some(e)),
            }
        }
        Err(first.unwrap_or_else(|| CalendarError::NotShared("This server has no address book TimeStack can write to.".into())))
    }

    /// The address of a person's file.
    fn file(&self, id: &str) -> Result<Url> {
        Ok(self.books[0].url.join(id)?)
    }

    pub(super) async fn read(&self, state: Option<&str>, known: &Known) -> Result<Changes> {
        let now: String = self.books.iter().map(|b| format!("{}\t{}\n", b.url.path(), b.version)).collect();
        if state == Some(now.as_str()) && self.books.iter().all(|b| !b.version.is_empty()) {
            return Ok(Changes { state: now, ..Changes::default() });
        }
        let mut out = Changes { state: now, ..Changes::default() };
        let mut listed = Vec::new();
        for book in &self.books {
            let root = self.client.dav("PROPFIND", &book.url, "1", propfind_body("<d:getetag/><d:resourcetype/>")).await?;
            let mut changed = Vec::new();
            for r in responses(&root) {
                let folder = r.find("resourcetype").is_some_and(|t| t.find("collection").is_some());
                let (Some(href), Some(etag), false) = (r.text_of("href"), r.text_of("getetag"), folder) else { continue };
                let path = book.url.join(&href)?.path().to_owned();
                if known.get(&path) != Some(&etag) {
                    changed.push(path.clone());
                }
                listed.push(path);
            }
            for some in changed.chunks(BATCH) {
                out.people.extend(self.cards(book, some).await?);
            }
        }
        // Only people of the books that are there: one that is no longer shared
        // takes nobody away here.
        let here: Known = known
            .iter()
            .filter(|(k, _)| self.books.iter().any(|b| k.starts_with(b.url.path())))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        out.missing = missing(&here, listed.iter());
        Ok(out)
    }

    async fn cards(&self, book: &AddressBook, paths: &[String]) -> Result<Vec<Remote>> {
        let hrefs: String =
            paths.iter().map(|p| format!("<d:href>{}</d:href>", p.replace('&', "&amp;").replace('<', "&lt;"))).collect();
        let body = format!(
            r#"<?xml version="1.0" encoding="utf-8"?><r:addressbook-multiget xmlns:d="DAV:" xmlns:r="urn:ietf:params:xml:ns:carddav"><d:prop><d:getetag/><r:address-data/></d:prop>{hrefs}</r:addressbook-multiget>"#
        );
        let root = self.client.dav("REPORT", &book.url, "1", body).await?;
        let mut out = Vec::new();
        for r in responses(&root) {
            let (Some(href), Some(card)) = (r.text_of("href"), r.find("address-data").map(|n| n.text.as_str())) else { continue };
            if is_group(card) {
                continue;
            }
            let id = book.url.join(&href)?.path().to_owned();
            out.extend(remote(id, r.text_of("getetag").unwrap_or_default(), card));
        }
        Ok(out)
    }

    pub(super) async fn create(&self, p: &Person) -> Result<Remote> {
        let uid = Id::generate().map_err(|e| CalendarError::Parse(e.to_string()))?.to_string();
        let url = self.books[0].url.join(&format!("{uid}.vcf"))?;
        let card = new_card(p, &uid);
        let etag = self.client.put_as(KIND, &url, card.clone(), None).await?;
        read_back(url.path(), etag, &card)
    }

    pub(super) async fn update(&self, id: &str, p: &Person, fields: &[Field]) -> Result<Remote> {
        let url = self.file(id)?;
        let (now, etag) = self.client.get(&url).await?;
        let card = edit_card(&now, p, fields);
        let etag = self
            .client
            .put_as(KIND, &url, card.clone(), Some(&etag).filter(|e| !e.is_empty()).map_or(Some("*"), |e| Some(e)))
            .await?;
        read_back(id, etag, &card)
    }

    pub(super) async fn delete(&self, id: &str) -> Result<()> {
        self.client.delete(&self.file(id)?, "").await
    }
}

fn remote(id: String, etag: String, card: &str) -> Option<Remote> {
    Some(Remote { id, before: Vec::new(), etag, stamp: 0, person: from_card(card)? })
}

fn read_back(id: &str, etag: String, card: &str) -> Result<Remote> {
    remote(id.to_owned(), etag, card).ok_or_else(|| CalendarError::Parse("a contact without a name".into()))
}

/// The address books of the account at `server`, those that can be changed.
async fn books(client: &Client, server: &Url) -> Result<Vec<AddressBook>> {
    let who = |url: Url| async move { client.href_prop(&url, "<d:current-user-principal/>", "current-user-principal").await };
    let principal = match who(server.clone()).await {
        Ok(Some(p)) => p,
        Err(CalendarError::Auth) => return Err(CalendarError::Auth),
        _ => who(server.join("/.well-known/carddav")?).await?.unwrap_or_else(|| server.clone()),
    };
    let Some(home) = client.href_prop(&principal, "<r:addressbook-home-set/>", "addressbook-home-set").await? else {
        return Ok(Vec::new());
    };
    let props = "<d:resourcetype/><s:getctag/><d:sync-token/><d:current-user-privilege-set/>";
    let root = client.dav("PROPFIND", &home, "1", propfind_body(props)).await?;
    let mut out = Vec::new();
    for r in responses(&root) {
        let is_book = r.find("resourcetype").is_some_and(|t| t.find("addressbook").is_some());
        let (Some(href), true, true) = (r.text_of("href"), is_book, writable(r)) else { continue };
        let mut url = home.join(&href)?;
        if !url.path().ends_with('/') {
            url.set_path(&format!("{}/", url.path()));
        }
        let version = r.text_of("getctag").or_else(|| r.text_of("sync-token")).unwrap_or_default();
        out.push(AddressBook { url, version });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn address_books_are_looked_for_where_providers_keep_them() {
        let to = |b: &str| servers(&Url::parse(b).unwrap()).into_iter().map(String::from).collect::<Vec<_>>();
        assert_eq!(to("https://caldav.icloud.com/"), ["https://contacts.icloud.com/", "https://caldav.icloud.com/"]);
        assert_eq!(
            to("https://caldav.fastmail.com/dav/x"),
            ["https://carddav.fastmail.com/", "https://caldav.fastmail.com/dav/x"]
        );
        assert_eq!(to("https://cloud.example.com/remote.php/dav/"), ["https://cloud.example.com/remote.php/dav/"]);
    }
}
