//! Microsoft Graph mail: changes per folder through delta links, messages as
//! MIME, read and flag, moving, sending MIME, and automatic replies.
//!
//! Feature doc: docs/features/14-mail-accounts-and-reading.md

use serde::Deserialize;

use crate::{MailError, Result, USER_AGENT, b64, json, ok};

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
                "{}me/mailFolders/{folder}/messages/delta?$select=id,isRead,flag&$filter=receivedDateTime+ge+{since}",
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

    /// A message as MIME.
    ///
    /// # Errors
    /// When the token is refused or the message is gone.
    pub async fn mime(&self, id: &str) -> Result<Vec<u8>> {
        let resp = self.req(reqwest::Method::GET, &format!("me/messages/{id}/$value")).send().await?;
        match resp.status().as_u16() {
            401 | 403 => Err(MailError::Token),
            s if !(200..300).contains(&s) => Err(MailError::Api(format!("the server answered {s}"))),
            _ => crate::read_bytes(resp, crate::MAX_MIME_BYTES).await,
        }
    }

    /// Changes a message (read, flag).
    ///
    /// # Errors
    /// When the token is refused.
    pub async fn patch(&self, id: &str, body: &serde_json::Value) -> Result<()> {
        ok(self.req(reqwest::Method::PATCH, &format!("me/messages/{id}")).json(body).send().await?).await
    }

    /// Moves a message to a well-known folder; it gets a new ID there.
    ///
    /// # Errors
    /// When the token is refused.
    pub async fn move_to(&self, id: &str, folder: &str) -> Result<()> {
        ok(self
            .req(reqwest::Method::POST, &format!("me/messages/{id}/move"))
            .json(&serde_json::json!({ "destinationId": folder }))
            .send()
            .await?)
        .await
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
                        r#"{{"value":[{{"id":"o1","isRead":false,"flag":{{"flagStatus":"flagged"}}}}],"@odata.nextLink":"{me}page2"}}"#
                    )
                } else if line.contains("/page2") {
                    r#"{"value":[{"id":"o2","@removed":{"reason":"changed"}}],"@odata.deltaLink":"https://graph/delta?t=1"}"#
                        .to_owned()
                } else if line.contains("$value") {
                    "From: b@x.com\r\nSubject: Outlook\r\n\r\nHi".to_owned()
                } else {
                    String::new()
                };
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                s.write_all(resp.as_bytes()).unwrap();
            }
        });
        let c = Client::new("t", &base).unwrap();
        let d = c.delta("inbox", "2026-08-26T00:00:00Z", None).await.unwrap();
        assert_eq!(d.changed.len(), 1, "one changed");
        assert!(d.changed[0].flagged() && !d.changed[0].is_read, "flag and read");
        assert_eq!(d.removed, ["o2"], "one removed");
        assert_eq!(d.link, "https://graph/delta?t=1", "next link");
        assert!(String::from_utf8(c.mime("o1").await.unwrap()).unwrap().contains("Subject: Outlook"), "mime");
        c.patch("o1", &serde_json::json!({"isRead": true})).await.unwrap();
        c.move_to("o1", "archive").await.unwrap();
        c.send_mime(b"raw").await.unwrap();
        let log = seen.lock().unwrap().join("\n");
        assert!(log.contains(r#"{"destinationId":"archive"}"#), "move body");
        assert!(log.contains("cmF3"), "send body is base64");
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
