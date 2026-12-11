//! Microsoft Graph mail: changes per folder through delta links, messages as
//! MIME, read and flag, moving, sending MIME, and automatic replies.
//!
//! Feature doc: docs/features/14-mail-accounts-and-reading.md

use serde::Deserialize;

use crate::{MailError, Result, USER_AGENT, b64, done, json, ok};

/// The API's base address; tests point it at a mock server.
pub const BASE: &str = "https://graph.microsoft.com/v1.0/";

/// Well-known folders and TimeStack's names for them.
pub const FOLDERS: [(&str, &str); 6] = [
    ("inbox", "inbox"),
    ("sentitems", "sent"),
    ("drafts", "drafts"),
    ("archive", "archive"),
    ("deleteditems", "trash"),
    ("junkemail", "spam"),
];

/// Well-known folders that are not mail of yours to show, with the folders in them.
pub const NOT_MAIL: [&str; 6] = ["outbox", "conversationhistory", "syncissues", "scheduled", "searchfolders", "clutter"];

/// A mail folder.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MailFolder {
    /// Its ID.
    pub id: String,
    /// Its name.
    #[serde(default)]
    pub display_name: String,
    /// How many folders are in it.
    #[serde(default)]
    pub child_folder_count: u32,
}

#[derive(Deserialize)]
struct FolderPage {
    #[serde(default)]
    value: Vec<MailFolder>,
    #[serde(rename = "@odata.nextLink")]
    next: Option<String>,
}

/// A folder of your own, with the ID of the one it is in (`None` at the top
/// or in a well-known folder) and how deep it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnFolder {
    /// The folder.
    pub folder: MailFolder,
    /// The ID of the folder of your own it is in.
    pub parent: Option<String>,
    /// How many folders of your own it is in.
    pub depth: u8,
}

/// The most folders read, and how deep, so a mailbox with thousands cannot
/// make a sync endless.
const MOST_FOLDERS: usize = 500;
const DEEPEST: u8 = 8;

/// A message's state in a delta page.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MsMail {
    /// Its ID.
    pub id: String,
    /// Read.
    #[serde(default)]
    pub is_read: bool,
    /// Flag.
    #[serde(default)]
    pub flag: Option<serde_json::Value>,
    /// When it arrived, RFC 3339 in UTC.
    #[serde(default)]
    pub received_date_time: String,
    /// Present when the message left the folder.
    #[serde(default, rename = "@removed")]
    pub removed: Option<serde_json::Value>,
}

impl MsMail {
    /// Flagged.
    #[must_use]
    pub fn flagged(&self) -> bool {
        self.flag.as_ref().and_then(|f| f.get("flagStatus")).and_then(|s| s.as_str()) == Some("flagged")
    }
}

#[derive(Deserialize)]
struct Page {
    #[serde(default)]
    value: Vec<MsMail>,
    #[serde(default, rename = "@odata.nextLink")]
    next: Option<String>,
    #[serde(default, rename = "@odata.deltaLink")]
    delta: Option<String>,
}

/// The most messages Graph changes in one request.
pub const BATCH: usize = 20;
/// How often a change is sent in all while the server is too busy for it.
const TRIES: u32 = 4;
/// The longest wait before asking again, in seconds, whatever the server says.
const MAX_WAIT: u64 = 10;

/// The answers to the requests of one batch.
#[derive(Deserialize)]
struct Answers {
    #[serde(default)]
    responses: Vec<Answer>,
}

#[derive(Deserialize)]
struct Answer {
    id: String,
    status: u16,
    #[serde(default)]
    headers: std::collections::HashMap<String, String>,
}

impl Answer {
    /// How long the server asks to wait, in seconds: 2 when it does not say.
    fn wait(&self) -> u64 {
        let said = self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case("retry-after"));
        said.and_then(|(_, v)| v.trim().parse().ok()).unwrap_or(2).min(MAX_WAIT)
    }
}

/// Whether a status means to ask again later.
const fn busy(status: u16) -> bool {
    matches!(status, 429 | 503 | 504)
}

/// Changes in one folder.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Delta {
    /// Messages new or changed.
    pub changed: Vec<MsMail>,
    /// Messages that left the folder.
    pub removed: Vec<String>,
    /// The link for the next sync.
    pub link: String,
}

/// A Graph mail connection with an access token.
pub struct Client {
    http: reqwest::Client,
    base: String,
    token: String,
}

impl Client {
    /// A client for one access token.
    ///
    /// # Errors
    /// When the HTTP client cannot start.
    pub fn new(token: &str, base: &str) -> Result<Self> {
        let http = reqwest::Client::builder().timeout(std::time::Duration::from_secs(60)).build()?;
        Ok(Self::with_http(http, token, base))
    }

    /// A client for one access token over a shared HTTP client, which
    /// keeps its connections between syncs. The token goes on each request,
    /// never on `http`, so one `http` can serve every account.
    #[must_use]
    pub fn with_http(http: reqwest::Client, token: &str, base: &str) -> Self {
        Self { http, base: base.to_owned(), token: token.to_owned() }
    }

    /// A paging or delta link from the server, accepted only on the base
    /// address's own origin (scheme, host and port), so the access token
    /// that goes with it is never sent to another address.
    fn own_link(&self, link: &str) -> Result<String> {
        let (url, base) = (reqwest::Url::parse(link), reqwest::Url::parse(&self.base));
        match (url, base) {
            (Ok(u), Ok(b)) if u.origin() == b.origin() => Ok(u.into()),
            _ => Err(MailError::Api("the server pointed to another address; nothing was sent there".into())),
        }
    }

    fn req(&self, method: reqwest::Method, url: &str) -> reqwest::RequestBuilder {
        let url = if url.starts_with("http") { url.to_owned() } else { format!("{}{url}", self.base) };
        self.http.request(method, url).bearer_auth(&self.token).header(reqwest::header::USER_AGENT, USER_AGENT)
    }

    /// Changes to a folder since `link`, or all its messages received since
    /// `since` (RFC 3339) the first time. A 410 answer: start again without a link.
    ///
    /// # Errors
    /// When the token is refused.
    pub async fn delta(&self, folder: &str, since: &str, link: Option<&str>) -> Result<Delta> {
        let mut url = match link {
            Some(l) => self.own_link(l)?,
            None => format!(
                "{}me/mailFolders/{folder}/messages/delta?$select=id,isRead,flag,receivedDateTime&$filter=receivedDateTime+ge+{since}",
                self.base
            ),
        };
        let mut out = Delta::default();
        loop {
            let resp = self.req(reqwest::Method::GET, &url).header("Prefer", "odata.maxpagesize=100").send().await?;
            if resp.status().as_u16() == 410 {
                return Err(MailError::Api("410".into()));
            }
            let p: Page = json(resp).await?;
            for m in p.value {
                if m.removed.is_some() {
                    out.removed.push(m.id);
                } else {
                    out.changed.push(m);
                }
            }
            match (p.next, p.delta) {
                (Some(n), _) => url = self.own_link(&n)?,
                (None, Some(d)) => {
                    out.link = d;
                    return Ok(out);
                }
                (None, None) => return Err(MailError::Api("no delta link".into())),
            }
        }
    }

    /// A message's read state and flag.
    ///
    /// # Errors
    /// When the token is refused or the message is gone.
    pub async fn state(&self, id: &str) -> Result<MsMail> {
        json(self.req(reqwest::Method::GET, &format!("me/messages/{id}?$select=id,isRead,flag")).send().await?).await
    }

    /// A message as MIME.
    ///
    /// # Errors
    /// When the token is refused or the message is gone.
    pub async fn mime(&self, id: &str) -> Result<Vec<u8>> {
        let resp = self.req(reqwest::Method::GET, &format!("me/messages/{id}/$value")).send().await?;
        crate::read_bytes(done(resp)?, crate::MAX_MIME_BYTES).await
    }

    /// Changes a message (read, flag).
    ///
    /// # Errors
    /// When the token is refused.
    pub async fn patch(&self, id: &str, body: &serde_json::Value) -> Result<()> {
        ok(self.req(reqwest::Method::PATCH, &format!("me/messages/{id}")).json(body).send().await?).await
    }

    /// Changes up to [`BATCH`] messages (read, flag) in one request, and sends
    /// those the server was too busy for again. Returns for each message, in
    /// order, `None` when it was changed, or the status the server answered
    /// (0: it did not answer for that message).
    ///
    /// # Errors
    /// When the token or the whole first request is refused.
    pub async fn patch_batch(&self, ids: &[&str], body: &serde_json::Value) -> Result<Vec<Option<u16>>> {
        let mut out: Vec<Option<u16>> = vec![Some(0); ids.len()];
        for attempt in 1..=TRIES {
            let requests: Vec<serde_json::Value> = ids
                .iter()
                .enumerate()
                .filter(|(i, _)| attempt == 1 || out[*i].is_some_and(busy))
                .map(|(i, id)| {
                    serde_json::json!({
                        "id": i.to_string(),
                        "method": "PATCH",
                        "url": format!("/me/messages/{id}"),
                        "headers": { "Content-Type": "application/json", "Prefer": "return=minimal" },
                        "body": body,
                    })
                })
                .collect();
            if requests.is_empty() {
                break;
            }
            let answers: Answers = match self.batch(&requests).await {
                Ok(a) => a,
                Err(e) if attempt == 1 => return Err(e),
                // What was changed before stays reported as changed.
                Err(_) => break,
            };
            let mut wait = 0;
            for a in &answers.responses {
                if let Some(state) = a.id.parse::<usize>().ok().and_then(|i| out.get_mut(i)) {
                    *state = if (200..300).contains(&a.status) { None } else { Some(a.status) };
                    if busy(a.status) {
                        wait = wait.max(a.wait());
                    }
                }
            }
            if attempt < TRIES && out.iter().flatten().any(|s| busy(*s)) {
                tokio::time::sleep(std::time::Duration::from_secs(wait)).await;
            }
        }
        Ok(out)
    }

    async fn batch(&self, requests: &[serde_json::Value]) -> Result<Answers> {
        json(self.req(reqwest::Method::POST, "$batch").json(&serde_json::json!({ "requests": requests })).send().await?).await
    }

    /// The ID of a well-known folder, such as `inbox`; `None` when the
    /// mailbox has none, as Clutter in most.
    ///
    /// # Errors
    /// When the token is refused.
    pub async fn folder_id(&self, wk: &str) -> Result<Option<String>> {
        match json::<MailFolder>(self.req(reqwest::Method::GET, &format!("me/mailFolders/{wk}?$select=id")).send().await?).await {
            Ok(f) => Ok(Some(f.id)),
            Err(MailError::Gone) => Ok(None),
            Err(e) => Err(e),
        }
    }

    async fn folder_page(&self, url: &str) -> Result<Vec<MailFolder>> {
        let mut url = format!("{url}?$select=id,displayName,childFolderCount&$top=100");
        let mut out = Vec::new();
        loop {
            let p: FolderPage = json(self.req(reqwest::Method::GET, &url).send().await?).await?;
            out.extend(p.value);
            match p.next {
                Some(n) if out.len() < MOST_FOLDERS => url = self.own_link(&n)?,
                _ => return Ok(out),
            }
        }
    }

    /// Your own folders, at the top and in other folders, the well-known ones
    /// too (`known`: their IDs), but not in those of [`NOT_MAIL`] (`skip`).
    ///
    /// # Errors
    /// When the token is refused.
    pub async fn own_folders(&self, known: &[String], skip: &[String]) -> Result<Vec<OwnFolder>> {
        let mut out = Vec::new();
        let mut next: Vec<(MailFolder, Option<String>, u8)> =
            self.folder_page("me/mailFolders").await?.into_iter().map(|f| (f, None, 0)).collect();
        next.reverse();
        while let Some((f, parent, depth)) = next.pop() {
            if skip.contains(&f.id) || out.len() >= MOST_FOLDERS {
                continue;
            }
            let is_known = known.contains(&f.id);
            if f.child_folder_count > 0 && depth < DEEPEST {
                let children = self.folder_page(&format!("me/mailFolders/{}/childFolders", f.id)).await?;
                // Folders in a well-known one are at the top of yours.
                let (under, d) = if is_known { (None, depth) } else { (Some(f.id.clone()), depth + 1) };
                next.extend(children.into_iter().rev().map(|c| (c, under.clone(), d)));
            }
            if !is_known {
                out.push(OwnFolder { folder: f, parent, depth });
            }
        }
        Ok(out)
    }

    /// Makes a folder, at the top or in `parent`.
    ///
    /// # Errors
    /// When Outlook refuses, such as for a name already used there.
    pub async fn create_folder(&self, parent: Option<&str>, name: &str) -> Result<MailFolder> {
        let url = parent.map_or_else(|| "me/mailFolders".to_owned(), |p| format!("me/mailFolders/{p}/childFolders"));
        json(self.req(reqwest::Method::POST, &url).json(&serde_json::json!({ "displayName": name })).send().await?).await
    }

    /// Renames a folder.
    ///
    /// # Errors
    /// When Outlook refuses.
    pub async fn rename_folder(&self, id: &str, name: &str) -> Result<()> {
        ok(self
            .req(reqwest::Method::PATCH, &format!("me/mailFolders/{id}"))
            .json(&serde_json::json!({ "displayName": name }))
            .send()
            .await?)
        .await
    }

    /// Deletes a folder; Outlook moves it, with its emails, to Deleted Items.
    ///
    /// # Errors
    /// When Outlook refuses.
    pub async fn delete_folder(&self, id: &str) -> Result<()> {
        ok(self.req(reqwest::Method::DELETE, &format!("me/mailFolders/{id}")).send().await?).await
    }

    /// Moves a message to a folder: a well-known name or an ID. Returns the new ID it gets
    /// there; `None` when the message was moved but the answer has no ID.
    ///
    /// # Errors
    /// When the token is refused or the message is gone.
    pub async fn move_to(&self, id: &str, folder: &str) -> Result<Option<String>> {
        let moved = done(
            self.req(reqwest::Method::POST, &format!("me/messages/{id}/move"))
                .json(&serde_json::json!({ "destinationId": folder }))
                .send()
                .await?,
        )?;
        // It is moved from here on, whether or not the answer can be read.
        let new = json::<MsMail>(moved).await.map(|m| m.id).unwrap_or_default();
        Ok(Some(new).filter(|id| !id.is_empty()))
    }

    /// Keeps a MIME message as a new draft in Drafts. Returns its ID.
    ///
    /// # Errors
    /// When the server refuses.
    pub async fn create_draft(&self, raw: &[u8]) -> Result<String> {
        let made = self
            .req(reqwest::Method::POST, "me/messages")
            .header(reqwest::header::CONTENT_TYPE, "text/plain")
            .body(b64::encode(raw))
            .send()
            .await?;
        Ok(json::<MsMail>(made).await?.id)
    }

    /// Deletes a message (a draft replaced or sent). One that is gone already counts as deleted.
    ///
    /// # Errors
    /// When the server refuses.
    pub async fn delete(&self, id: &str) -> Result<()> {
        match ok(self.req(reqwest::Method::DELETE, &format!("me/messages/{id}")).send().await?).await {
            Err(MailError::Gone) => Ok(()),
            other => other,
        }
    }

    /// Sends a MIME message; Outlook keeps the sent copy.
    ///
    /// # Errors
    /// When the server refuses.
    pub async fn send_mime(&self, raw: &[u8]) -> Result<()> {
        ok(self
            .req(reqwest::Method::POST, "me/sendMail")
            .header(reqwest::header::CONTENT_TYPE, "text/plain")
            .body(b64::encode(raw))
            .send()
            .await?)
        .await
    }

    /// Schedules automatic replies between two times (RFC 3339, UTC) or turns them off.
    ///
    /// # Errors
    /// When the server refuses.
    pub async fn auto_reply(&self, on: bool, message: &str, from: &str, to: &str) -> Result<()> {
        let setting = if on {
            serde_json::json!({ "status": "scheduled", "internalReplyMessage": message, "externalReplyMessage": message,
                "scheduledStartDateTime": { "dateTime": from, "timeZone": "UTC" }, "scheduledEndDateTime": { "dateTime": to, "timeZone": "UTC" } })
        } else {
            serde_json::json!({ "status": "disabled" })
        };
        ok(self
            .req(reqwest::Method::PATCH, "me/mailboxSettings")
            .json(&serde_json::json!({ "automaticRepliesSetting": setting }))
            .send()
            .await?)
        .await
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    use super::*;

    #[tokio::test]
    async fn delta_mime_patch_move_send() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}/", listener.local_addr().unwrap());
        let me = base.clone();
        let seen = Arc::new(Mutex::new(Vec::<String>::new()));
        let log = seen.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut s = stream.unwrap();
                let mut buf = vec![0u8; 65536];
                let n = s.read(&mut buf).unwrap();
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let line = req.lines().next().unwrap_or("").to_owned();
                log.lock().unwrap().push(req.clone());
                let body = if line.contains("/messages/delta") {
                    format!(
                        r#"{{"value":[{{"id":"o1","isRead":false,"flag":{{"flagStatus":"flagged"}},"receivedDateTime":"2026-08-27T10:00:00Z"}}],"@odata.nextLink":"{me}page2"}}"#
                    )
                } else if line.contains("/page2") {
                    r#"{"value":[{"id":"o2","@removed":{"reason":"changed"}}],"@odata.deltaLink":"https://graph/delta?t=1"}"#
                        .to_owned()
                } else if line.contains("/o1/move ") || line.contains("/o1?$select=") {
                    r#"{"id":"o1-moved","isRead":false}"#.to_owned()
                } else if line.contains("$value") {
                    "From: b@x.com\r\nSubject: Outlook\r\n\r\nHi".to_owned()
                } else if line.starts_with("POST /me/messages ") {
                    r#"{"id":"draft1","isRead":true}"#.to_owned()
                } else {
                    String::new()
                };
                let status = if line.contains("/gone/") || line.contains("/gone ") { "404 Not Found" } else { "200 OK" };
                let resp = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                s.write_all(resp.as_bytes()).unwrap();
            }
        });
        let c = Client::new("t", &base).unwrap();
        let d = c.delta("inbox", "2026-08-26T00:00:00Z", None).await.unwrap();
        assert_eq!(d.changed.len(), 1, "one changed");
        assert!(d.changed[0].flagged() && !d.changed[0].is_read, "flag and read");
        assert_eq!(d.changed[0].received_date_time, "2026-08-27T10:00:00Z", "when it arrived, to go newest first");
        assert_eq!(d.removed, ["o2"], "one removed");
        assert_eq!(d.link, "https://graph/delta?t=1", "next link");
        assert!(String::from_utf8(c.mime("o1").await.unwrap()).unwrap().contains("Subject: Outlook"), "mime");
        c.patch("o1", &serde_json::json!({"isRead": true})).await.unwrap();
        assert_eq!(c.move_to("o1", "archive").await.unwrap().as_deref(), Some("o1-moved"), "its new ID");
        assert_eq!(c.move_to("o3", "archive").await.unwrap(), None, "moved, without its new ID");
        assert!(matches!(c.move_to("gone", "archive").await, Err(MailError::Gone)), "no longer there");
        assert!(matches!(c.mime("gone").await, Err(MailError::Gone)), "nor to read");
        assert!(!c.state("o1").await.unwrap().is_read, "its read state");
        c.send_mime(b"raw").await.unwrap();
        assert_eq!(c.create_draft(b"raw").await.unwrap(), "draft1", "a draft made from MIME");
        c.delete("draft1").await.unwrap();
        c.delete("gone").await.unwrap();
        let log = seen.lock().unwrap().join("\n");
        assert!(log.contains("DELETE /me/messages/draft1 "), "the replaced draft deleted");
        assert!(log.contains(r#"{"destinationId":"archive"}"#), "move body");
        assert!(log.contains("cmF3"), "send body is base64");
    }

    #[tokio::test]
    async fn a_batch_reports_each_message_and_sends_only_the_busy_ones_again() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}/", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(Vec::<String>::new()));
        let log = seen.clone();
        std::thread::spawn(move || {
            // Changed, too busy, gone, and one it says nothing about; then the busy one is changed.
            let answers = [
                r#"{"responses":[{"id":"2","status":404},{"id":"0","status":200},{"id":"1","status":429,"headers":{"Retry-After":"0"}}]}"#,
                r#"{"responses":[{"id":"1","status":204}]}"#,
            ];
            for (stream, body) in listener.incoming().zip(answers) {
                let mut s = stream.unwrap();
                let mut buf = vec![0u8; 65536];
                let mut n = 0;
                // Headers and body may come apart: read until the JSON is whole.
                while !String::from_utf8_lossy(&buf[..n]).ends_with("]}") {
                    n += s.read(&mut buf[n..]).unwrap();
                }
                log.lock().unwrap().push(String::from_utf8_lossy(&buf[..n]).to_string());
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                s.write_all(resp.as_bytes()).unwrap();
            }
        });
        let c = Client::new("t", &base).unwrap();
        let out = c.patch_batch(&["a", "b", "c", "d"], &serde_json::json!({"isRead": true})).await.unwrap();
        assert_eq!(out, [None, None, Some(404), Some(0)], "each message's outcome, in order");
        let log = seen.lock().unwrap();
        assert_eq!(log.len(), 2, "two requests for four messages");
        assert!(log[0].starts_with("POST /$batch ") && log[0].contains("/me/messages/d"), "all four at first");
        assert!(log[1].contains("/me/messages/b") && !log[1].contains("/me/messages/a"), "only the busy one again");
    }

    #[tokio::test]
    async fn links_to_another_address_are_refused() {
        let c = Client::new("t", "https://graph.microsoft.com/v1.0/").unwrap();
        for link in ["https://elsewhere.example/delta", "http://graph.microsoft.com/v1.0/delta", "not a link"] {
            let e = c.delta("inbox", "2026-08-26T00:00:00Z", Some(link)).await.unwrap_err();
            assert!(e.to_string().contains("another address"), "{link} refused before sending: {e}");
        }
    }
}
