//! Address books of accounts: Google Contacts, Outlook contacts and CardDAV
//! (iCloud, Fastmail, Nextcloud), read for what changed and changed one person
//! at a time.
//!
//! A change is always made on the person as the account has them now, so labels,
//! photos and everything TimeStack does not know stay.
//!
//! Feature doc: docs/features/38-contacts.md

mod dav;
mod google;
mod graph;

use std::collections::HashMap;

use reqwest::Method;
use serde_json::Value;
use timestack_core::Person;
use timestack_core::contact_sync::Field;

use crate::{CalendarError, Result, USER_AGENT};

/// The Google People API.
pub const GOOGLE_BASE: &str = "https://people.googleapis.com/v1/";

/// A person as an account has them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remote {
    /// Their ID there; for `CardDAV`, the path of their file.
    pub id: String,
    /// IDs they had before (Google changes one when two people are merged).
    pub before: Vec<String>,
    /// The version, when the account has one.
    pub etag: String,
    /// When they last changed there, Unix milliseconds; 0 when not said.
    pub stamp: i64,
    /// What is known of them here.
    pub person: Person,
}

/// What changed in an address book since it was last read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    /// New and changed people; the first time, everyone.
    pub people: Vec<Remote>,
    /// People the account says were deleted.
    pub gone: Vec<String>,
    /// People known before who are not in a full list. One just added may not
    /// be listed yet.
    pub missing: Vec<String>,
    /// Where to go on from the next time.
    pub state: String,
}

/// The people known from an account: ID and version.
pub type Known = HashMap<String, String>;

/// The address book of an account.
pub enum Book {
    /// Google Contacts.
    Google(google::Google),
    /// The Contacts folder of a Microsoft account.
    Outlook(graph::Outlook),
    /// The address books of a `CardDAV` server.
    Dav(dav::Dav),
}

impl Book {
    /// Google Contacts with an access token.
    ///
    /// # Errors
    /// When `base` is not a web address.
    pub fn google(http: reqwest::Client, token: &str, base: &str) -> Result<Self> {
        Ok(Self::Google(google::Google(Api::new(http, token, base, None)?)))
    }

    /// The contacts of a Microsoft account with an access token.
    ///
    /// # Errors
    /// When `base` is not a web address.
    pub fn outlook(http: reqwest::Client, token: &str, base: &str) -> Result<Self> {
        // An ID that stays when a person is moved to another folder.
        Ok(Self::Outlook(graph::Outlook(Api::new(http, token, base, Some("IdType=\"ImmutableId\", odata.maxpagesize=200"))?)))
    }

    /// The address books of the server of a `CalDAV` account at `base`.
    ///
    /// # Errors
    /// When the server refuses the sign-in, cannot be reached or has none.
    pub async fn dav(base: &url::Url, user: &str, password: &str) -> Result<Self> {
        Ok(Self::Dav(dav::Dav::discover(base, user, password).await?))
    }

    /// What changed since `state`; everyone without one, or when it expired.
    ///
    /// # Errors
    /// When the account refuses or cannot be reached.
    pub async fn read(&self, state: Option<&str>, known: &Known) -> Result<Changes> {
        let state = state.filter(|s| !s.is_empty());
        match self {
            Self::Google(b) => b.read(state, known).await,
            Self::Outlook(b) => b.read(state, known).await,
            Self::Dav(b) => b.read(state, known).await,
        }
    }

    /// Adds a person.
    ///
    /// # Errors
    /// When the account refuses or cannot be reached.
    pub async fn create(&self, p: &Person) -> Result<Remote> {
        match self {
            Self::Google(b) => b.create(p).await,
            Self::Outlook(b) => b.create(p).await,
            Self::Dav(b) => b.create(p).await,
        }
    }

    /// Changes parts of a person; `None` when they are not there anymore.
    ///
    /// # Errors
    /// When the account refuses (also when the person changed there
    /// meanwhile) or cannot be reached.
    pub async fn update(&self, id: &str, p: &Person, fields: &[Field]) -> Result<Option<Remote>> {
        let done = match self {
            Self::Google(b) => b.update(id, p, fields).await,
            Self::Outlook(b) => b.update(id, p, fields).await,
            Self::Dav(b) => b.update(id, p, fields).await,
        };
        gone_is_none(done)
    }

    /// Deletes a person; one who is gone already is no error.
    ///
    /// # Errors
    /// When the account refuses or cannot be reached.
    pub async fn delete(&self, id: &str) -> Result<()> {
        let done = match self {
            Self::Google(b) => b.delete(id).await,
            Self::Outlook(b) => b.delete(id).await,
            Self::Dav(b) => b.delete(id).await,
        };
        gone_is_none(done).map(|_| ())
    }
}

/// An answer that someone is not there, as `None`.
fn gone_is_none<T>(r: Result<T>) -> Result<Option<T>> {
    match r {
        Ok(v) => Ok(Some(v)),
        Err(CalendarError::Status(404 | 410)) => Ok(None),
        Err(e) => Err(e),
    }
}

/// Calls to a JSON API with an access token.
pub struct Api {
    http: reqwest::Client,
    token: String,
    base: url::Url,
    prefer: Option<&'static str>,
}

impl Api {
    fn new(http: reqwest::Client, token: &str, base: &str, prefer: Option<&'static str>) -> Result<Self> {
        Ok(Self { http, token: token.to_owned(), base: url::Url::parse(base)?, prefer })
    }

    /// An address under the base from path segments, which are escaped.
    fn at(&self, segments: &[&str]) -> Result<url::Url> {
        let mut url = self.base.clone();
        url.path_segments_mut()
            .map_err(|()| CalendarError::Url(url::ParseError::RelativeUrlWithoutBase))?
            .pop_if_empty()
            .extend(segments);
        Ok(url)
    }

    async fn call(&self, method: Method, url: url::Url, body: Option<&Value>) -> Result<Value> {
        let mut req = self.http.request(method, url).bearer_auth(&self.token).header(reqwest::header::USER_AGENT, USER_AGENT);
        if let Some(p) = self.prefer {
            req = req.header("Prefer", p);
        }
        if let Some(b) = body {
            req = req.json(b);
        }
        let resp = req.send().await?;
        let status = resp.status().as_u16();
        let text = crate::read_text(resp, crate::MAX_JSON_BYTES).await?;
        match status {
            // The API is not turned on for TimeStack at the provider: signing in again would not help.
            403 if text.contains("SERVICE_DISABLED") => {
                Err(CalendarError::NotShared("Contacts are not available to this version of TimeStack yet.".into()))
            }
            401 | 403 => Err(CalendarError::Auth),
            s if !(200..300).contains(&s) => Err(CalendarError::Status(s)),
            _ if text.trim().is_empty() => Ok(Value::Null),
            _ => Ok(serde_json::from_str(&text)?),
        }
    }
}

fn text(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or_default().trim().to_owned()
}

fn array<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key).and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

/// Entries of a list for what a person has now: those that are still there keep
/// what the account knows of them (a label), those TimeStack cannot read stay,
/// and new ones are added.
fn entries(now: &[Value], read: impl Fn(&Value) -> Option<String>, wanted: &[String], new: impl Fn(&str) -> Value) -> Vec<Value> {
    let mut left: Vec<&String> = wanted.iter().collect();
    let mut out: Vec<Value> = Vec::new();
    for v in now {
        match read(v) {
            Some(x) => {
                if let Some(i) = left.iter().position(|w| **w == x) {
                    left.remove(i);
                    out.push(v.clone());
                }
            }
            None => out.push(v.clone()),
        }
    }
    out.extend(left.into_iter().map(|w| new(w)));
    out
}

/// Known people who are not in a full list. An empty list counts as a fault, not
/// as everyone deleted.
fn missing<'a>(known: &Known, listed: impl Iterator<Item = &'a String>) -> Vec<String> {
    let listed: std::collections::HashSet<&String> = listed.collect();
    if listed.is_empty() {
        return Vec::new();
    }
    known.keys().filter(|k| !listed.contains(k)).cloned().collect()
}

#[cfg(test)]
mod tests;
