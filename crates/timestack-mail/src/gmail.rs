//! Gmail API: messages as raw MIME, changes through history, labels for
//! read, starred and folders, sending, and the vacation responder.
//!
//! Feature doc: docs/features/14-mail-accounts-and-reading.md

use serde::Deserialize;

use crate::{MailError, Result, USER_AGENT, b64, json, ok};

/// The API's base address; tests point it at a mock server.
pub const BASE: &str = "https://gmail.googleapis.com/gmail/v1/users/me/";

/// A message's place and labels.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GMessage {
    /// Its ID.
    pub id: String,
    /// Its conversation.
    #[serde(default)]
    pub thread_id: String,
    /// Labels such as INBOX, UNREAD, STARRED.
    #[serde(default)]
    pub label_ids: Vec<String>,
    /// The raw message in URL-safe base64, when asked for.
    #[serde(default)]
    pub raw: Option<String>,
}

/// Whether a label ID is one of your own: Gmail's own are words such as
/// `INBOX` and `CATEGORY_SOCIAL`; yours are `Label_<number>`.
#[must_use]
pub fn is_own_label(id: &str) -> bool {
    id.starts_with("Label_")
}

/// A label of your own.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct Label {
    /// Its ID, `Label_<number>`.
    pub id: String,
    /// Its name; labels in another have its name and `/` first, as `Projects/2026`.
    pub name: String,
}

#[derive(Deserialize)]
struct Labels {
    #[serde(default)]
    labels: Vec<Label>,
}

impl GMessage {
    /// The folder its labels mean. An email out of the inbox with a label of
    /// your own is in that label's folder, `f:<label ID>` (the first, when it
    /// has more).
    #[must_use]
    pub fn folder(&self) -> String {
        let has = |l: &str| self.label_ids.iter().any(|x| x == l);
        let role = if has("TRASH") {
            "trash"
        } else if has("SPAM") {
            "spam"
        } else if has("DRAFT") {
            "drafts"
        } else if has("INBOX") {
            "inbox"
        } else if has("SENT") {
            "sent"
        } else if let Some(own) = self.label_ids.iter().find(|l| is_own_label(l)) {
            return format!("f:{own}");
        } else {
            "archive"
        };
        role.to_owned()
    }

    /// Not read yet.
    #[must_use]
    pub fn unread(&self) -> bool {
        self.label_ids.iter().any(|x| x == "UNREAD")
    }

    /// Starred.
    #[must_use]
    pub fn starred(&self) -> bool {
        self.label_ids.iter().any(|x| x == "STARRED")
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct List {
    #[serde(default)]
    messages: Vec<GMessage>,
    #[serde(default)]
    next_page_token: Option<String>,
}

#[derive(Deserialize)]
struct Wrapped {
    message: GMessage,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct HistoryEntry {
    #[serde(default)]
    messages_added: Vec<Wrapped>,
    #[serde(default)]
    messages_deleted: Vec<Wrapped>,
    #[serde(default)]
    labels_added: Vec<Wrapped>,
    #[serde(default)]
    labels_removed: Vec<Wrapped>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct HistoryPage {
    #[serde(default)]
    history: Vec<HistoryEntry>,
    #[serde(default)]
    history_id: Option<String>,
    #[serde(default)]
    next_page_token: Option<String>,
}

/// A draft as Gmail names it, with the message it holds now.
#[derive(Deserialize)]
struct DraftRef {
    id: String,
    #[serde(default)]
    message: Option<IdOnly>,
}

#[derive(Deserialize)]
struct IdOnly {
    id: String,
}

impl DraftRef {
    fn ids(self) -> (String, String) {
        (self.id, self.message.map(|m| m.id).unwrap_or_default())
    }
}

#[derive(Deserialize)]
struct DraftList {
    #[serde(default)]
    drafts: Vec<DraftRef>,
}

/// The most messages Gmail changes in one request.
pub const BATCH: usize = 1000;

/// What changed since a history ID.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    /// New messages.
    pub added: Vec<String>,
    /// Removed messages.
    pub deleted: Vec<String>,
    /// Messages whose labels changed.
    pub relabeled: Vec<String>,
    /// The history ID for the next sync.
    pub history_id: String,
}

/// A Gmail connection with an access token.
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

    fn get(&self, path: &str) -> reqwest::RequestBuilder {
        self.http.get(format!("{}{path}", self.base)).bearer_auth(&self.token).header(reqwest::header::USER_AGENT, USER_AGENT)
    }

    fn post(&self, path: &str) -> reqwest::RequestBuilder {
        self.http.post(format!("{}{path}", self.base)).bearer_auth(&self.token).header(reqwest::header::USER_AGENT, USER_AGENT)
    }

    /// The account's address and its current history ID.
    ///
    /// # Errors
    /// When the token is refused.
    pub async fn profile(&self) -> Result<(String, String)> {
        let v: serde_json::Value = json(self.get("profile").send().await?).await?;
        let email = v.get("emailAddress").and_then(|x| x.as_str()).unwrap_or_default().to_owned();
        let hid = v
            .get("historyId")
            .and_then(|x| x.as_str().map(str::to_owned).or_else(|| x.as_u64().map(|n| n.to_string())))
            .unwrap_or_default();
        Ok((email, hid))
    }

    /// IDs of messages matching a Gmail search, such as `newer_than:90d`.
    ///
    /// # Errors
    /// When the token is refused.
    pub async fn list(&self, query: &str, max: usize) -> Result<Vec<String>> {
        let mut out = Vec::new();
        let mut page: Option<String> = None;
        loop {
            let mut req = self.get("messages").query(&[("q", query), ("maxResults", "500"), ("includeSpamTrash", "true")]);
            if let Some(p) = &page {
                req = req.query(&[("pageToken", p)]);
            }
            let l: List = json(req.send().await?).await?;
            out.extend(l.messages.into_iter().map(|m| m.id));
            page = l.next_page_token;
            if page.is_none() || out.len() >= max {
                out.truncate(max);
                return Ok(out);
            }
        }
    }

    /// A message with its raw form and labels.
    ///
    /// # Errors
    /// When the token is refused or the message is gone.
    pub async fn get_raw(&self, id: &str) -> Result<(GMessage, Vec<u8>)> {
        let m: GMessage = json(self.get(&format!("messages/{id}")).query(&[("format", "raw")]).send().await?).await?;
        let raw =
            m.raw.as_deref().and_then(b64::decode).ok_or_else(|| MailError::Format("the message has no raw form".into()))?;
        Ok((m, raw))
    }

    /// A message's labels only.
    ///
    /// # Errors
    /// When the token is refused or the message is gone.
    pub async fn labels(&self, id: &str) -> Result<GMessage> {
        json(self.get(&format!("messages/{id}")).query(&[("format", "minimal")]).send().await?).await
    }

    /// Changes since `start`. `None` when the history is too old: sync again from scratch.
    ///
    /// # Errors
    /// When the token is refused.
    pub async fn history(&self, start: &str) -> Result<Option<Changes>> {
        let mut out = Changes::default();
        let mut page: Option<String> = None;
        loop {
            let mut req = self.get("history").query(&[("startHistoryId", start)]);
            if let Some(p) = &page {
                req = req.query(&[("pageToken", p)]);
            }
            let resp = req.send().await?;
            if resp.status().as_u16() == 404 {
                return Ok(None);
            }
            let h: HistoryPage = json(resp).await?;
            for e in h.history {
                out.added.extend(e.messages_added.into_iter().map(|w| w.message.id));
                out.deleted.extend(e.messages_deleted.into_iter().map(|w| w.message.id));
                out.relabeled.extend(e.labels_added.into_iter().chain(e.labels_removed).map(|w| w.message.id));
            }
            if let Some(id) = h.history_id {
                out.history_id = id;
            }
            page = h.next_page_token;
            if page.is_none() {
                out.added.dedup();
                out.relabeled.sort();
                out.relabeled.dedup();
                return Ok(Some(out));
            }
        }
    }

    /// Adds and removes labels.
    ///
    /// # Errors
    /// When the token is refused.
    pub async fn modify(&self, id: &str, add: &[&str], remove: &[&str]) -> Result<()> {
        ok(self
            .post(&format!("messages/{id}/modify"))
            .json(&serde_json::json!({ "addLabelIds": add, "removeLabelIds": remove }))
            .send()
            .await?)
        .await
    }

    /// Adds and removes labels on up to [`BATCH`] messages in one request.
    /// Messages that are gone are left out by Gmail.
    ///
    /// # Errors
    /// When the token or the change is refused.
    pub async fn batch_modify(&self, ids: &[&str], add: &[&str], remove: &[&str]) -> Result<()> {
        ok(self
            .post("messages/batchModify")
            .json(&serde_json::json!({ "ids": ids, "addLabelIds": add, "removeLabelIds": remove }))
            .send()
            .await?)
        .await
    }

    /// Your own labels.
    ///
    /// # Errors
    /// When the token is refused.
    pub async fn own_labels(&self) -> Result<Vec<Label>> {
        let l: Labels = json(self.get("labels").send().await?).await?;
        Ok(l.labels.into_iter().filter(|l| is_own_label(&l.id)).collect())
    }

    /// Makes a label, shown in Gmail's list of labels.
    ///
    /// # Errors
    /// When Gmail refuses, such as for a name already used.
    pub async fn create_label(&self, name: &str) -> Result<Label> {
        let body = serde_json::json!({ "name": name, "labelListVisibility": "labelShow", "messageListVisibility": "show" });
        json(self.post("labels").json(&body).send().await?).await
    }

    /// Renames a label.
    ///
    /// # Errors
    /// When Gmail refuses.
    pub async fn rename_label(&self, id: &str, name: &str) -> Result<()> {
        let url = format!("{}labels/{id}", self.base);
        let req = self.http.patch(url).bearer_auth(&self.token).header(reqwest::header::USER_AGENT, USER_AGENT);
        ok(req.json(&serde_json::json!({ "name": name })).send().await?).await
    }

    /// Deletes a label. Its emails stay, without it.
    ///
    /// # Errors
    /// When Gmail refuses.
    pub async fn delete_label(&self, id: &str) -> Result<()> {
        let url = format!("{}labels/{id}", self.base);
        ok(self.http.delete(url).bearer_auth(&self.token).header(reqwest::header::USER_AGENT, USER_AGENT).send().await?).await
    }

    /// Moves a message to Trash.
    ///
    /// # Errors
    /// When the token is refused.
    pub async fn trash(&self, id: &str) -> Result<()> {
        ok(self.post(&format!("messages/{id}/trash")).send().await?).await
    }

    /// Keeps a raw message as a draft: in place of the draft `existing`, when
    /// given and still there, else as a new one. Returns the draft's ID and
    /// that of its message, which a sync reads.
    ///
    /// # Errors
    /// When Gmail refuses.
    pub async fn save_draft(&self, existing: Option<&str>, raw: &[u8]) -> Result<(String, String)> {
        let body = serde_json::json!({ "message": { "raw": b64::encode_url(raw) } });
        if let Some(id) = existing {
            let url = format!("{}drafts/{id}", self.base);
            let put = self.http.put(url).bearer_auth(&self.token).header(reqwest::header::USER_AGENT, USER_AGENT);
            match json::<DraftRef>(put.json(&body).send().await?).await {
                Ok(d) => return Ok(d.ids()),
                // Sent or deleted elsewhere: it is made again.
                Err(MailError::Gone) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(json::<DraftRef>(self.post("drafts").json(&body).send().await?).await?.ids())
    }

    /// The IDs of the drafts whose message has this Message-ID.
    ///
    /// # Errors
    /// When the token is refused.
    pub async fn drafts_with(&self, message_id: &str) -> Result<Vec<String>> {
        let query = format!("rfc822msgid:{}", message_id.trim_matches(['<', '>']));
        let list: DraftList = json(self.get("drafts").query(&[("q", query.as_str())]).send().await?).await?;
        Ok(list.drafts.into_iter().map(|d| d.id).collect())
    }

    /// Deletes a draft for good. One that is gone already counts as deleted.
    ///
    /// # Errors
    /// When Gmail refuses.
    pub async fn delete_draft(&self, id: &str) -> Result<()> {
        let url = format!("{}drafts/{id}", self.base);
        let sent = self.http.delete(url).bearer_auth(&self.token).header(reqwest::header::USER_AGENT, USER_AGENT).send();
        match ok(sent.await?).await {
            Err(MailError::Gone) => Ok(()),
            other => other,
        }
    }

    /// Sends a raw message; Gmail keeps the sent copy.
    ///
    /// # Errors
    /// When Gmail refuses.
    pub async fn send(&self, raw: &[u8]) -> Result<()> {
        ok(self.post("messages/send").json(&serde_json::json!({ "raw": b64::encode_url(raw) })).send().await?).await
    }

    /// Turns the vacation responder on (between two times, Unix ms) or off.
    ///
    /// # Errors
    /// When Gmail refuses.
    pub async fn vacation(&self, on: bool, subject: &str, html: &str, from_ms: i64, to_ms: i64) -> Result<()> {
        let body = serde_json::json!({
            "enableAutoReply": on, "responseSubject": subject, "responseBodyHtml": html,
            "startTime": from_ms.to_string(), "endTime": to_ms.to_string(), "restrictToContacts": false, "restrictToDomain": false,
        });
        let req = self
            .http
            .put(format!("{}settings/vacation", self.base))
            .bearer_auth(&self.token)
            .header(reqwest::header::USER_AGENT, USER_AGENT);
        ok(req.json(&body).send().await?).await
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    use super::*;

    fn serve(routes: Vec<(&'static str, u16, String)>) -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}/", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut s = stream.unwrap();
                let mut buf = vec![0u8; 65536];
                let n = s.read(&mut buf).unwrap();
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let line = req.lines().next().unwrap_or("").to_owned();
                log.lock().unwrap().push(req.clone());
                let (status, body) =
                    routes.iter().find(|(p, _, _)| line.contains(p)).map_or((404, "{}".to_owned()), |(_, s, b)| (*s, b.clone()));
                let resp = format!(
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                s.write_all(resp.as_bytes()).unwrap();
            }
        });
        (base, seen)
    }

    #[tokio::test]
    async fn lists_reads_history_labels_and_sends() {
        let raw = b64::encode_url(b"From: a@x.com\r\nSubject: Hi\r\n\r\nBody");
        let (base, seen) = serve(vec![
            ("GET /profile", 200, r#"{"emailAddress":"ana@gmail.com","historyId":"100"}"#.into()),
            ("GET /messages?", 200, r#"{"messages":[{"id":"g1","threadId":"t1"},{"id":"g2","threadId":"t2"}]}"#.into()),
            ("GET /messages/g1?format=raw", 200, format!(r#"{{"id":"g1","threadId":"t1","labelIds":["INBOX","UNREAD"],"raw":"{raw}"}}"#)),
            ("GET /history?startHistoryId=100", 200, r#"{"history":[{"messagesAdded":[{"message":{"id":"g3"}}],"labelsRemoved":[{"message":{"id":"g1"}}]},{"messagesDeleted":[{"message":{"id":"g2"}}]}],"historyId":"120"}"#.into()),
            ("GET /history?startHistoryId=1&", 404, "{}".into()),
            ("POST /messages/g1/modify", 200, "{}".into()),
            ("POST /messages/batchModify", 204, String::new()),
            ("POST /messages/send", 200, r#"{"id":"g9"}"#.into()),
        ]);
        let c = Client::new("t", &base).unwrap();
        assert_eq!(c.profile().await.unwrap(), ("ana@gmail.com".into(), "100".into()), "profile");
        assert_eq!(c.list("newer_than:90d", 10).await.unwrap(), ["g1", "g2"], "ids");
        let (m, bytes) = c.get_raw("g1").await.unwrap();
        assert_eq!((m.folder().as_str(), m.unread(), m.starred()), ("inbox", true, false), "labels");
        let labeled = |ids: &[&str]| GMessage { label_ids: ids.iter().map(|&s| s.to_owned()).collect(), ..GMessage::default() };
        assert_eq!(labeled(&["Label_7", "IMPORTANT"]).folder(), "f:Label_7", "out of the inbox, in its label");
        assert_eq!(labeled(&["INBOX", "Label_7"]).folder(), "inbox", "in the inbox with a label");
        assert_eq!(labeled(&["CATEGORY_UPDATES"]).folder(), "archive", "Gmail's own labels are not folders");
        assert!(String::from_utf8(bytes).unwrap().contains("Subject: Hi"), "raw decoded");
        let ch = c.history("100").await.unwrap().unwrap();
        assert_eq!(
            (ch.added, ch.deleted, ch.relabeled, ch.history_id),
            (vec!["g3".to_owned()], vec!["g2".to_owned()], vec!["g1".to_owned()], "120".to_owned()),
            "changes"
        );
        assert!(c.history("1").await.unwrap().is_none(), "too old");
        c.modify("g1", &["STARRED"], &["UNREAD"]).await.unwrap();
        c.batch_modify(&["g1", "g2"], &[], &["UNREAD"]).await.unwrap();
        c.send(b"raw").await.unwrap();
        let log = seen.lock().unwrap().join("\n");
        assert_eq!(log.matches("/messages/batchModify").count(), 1, "one request for both");
        assert!(log.contains(r#""ids":["g1","g2"]"#) && log.contains(r#""removeLabelIds":["UNREAD"]"#), "batch body");
        assert!(log.contains(r#""addLabelIds":["STARRED"]"#), "modify body");
        assert!(log.contains(r#""raw":"cmF3""#), "send body is base64url");
    }

    #[tokio::test]
    async fn drafts_are_replaced_made_again_found_and_deleted() {
        let (base, seen) = serve(vec![
            ("PUT /drafts/d1 ", 200, r#"{"id":"d1","message":{"id":"m1"}}"#.into()),
            ("PUT /drafts/gone ", 404, "{}".into()),
            ("POST /drafts ", 200, r#"{"id":"d2","message":{"id":"m2"}}"#.into()),
            ("GET /drafts?q=rfc822msgid", 200, r#"{"drafts":[{"id":"d1","message":{"id":"m1"}}]}"#.into()),
            ("DELETE /drafts/d1 ", 204, String::new()),
            ("DELETE /drafts/old ", 404, "{}".into()),
        ]);
        let c = Client::new("t", &base).unwrap();
        let ids = |d: &str, m: &str| (d.to_owned(), m.to_owned());
        assert_eq!(c.save_draft(Some("d1"), b"raw").await.unwrap(), ids("d1", "m1"), "replaced in place");
        assert_eq!(c.save_draft(Some("gone"), b"raw").await.unwrap(), ids("d2", "m2"), "made again when sent elsewhere");
        assert_eq!(c.save_draft(None, b"raw").await.unwrap(), ids("d2", "m2"), "new");
        assert_eq!(c.drafts_with("<abc@x.com>").await.unwrap(), ["d1"], "found by Message-ID");
        c.delete_draft("d1").await.unwrap();
        c.delete_draft("old").await.unwrap();
        let log = seen.lock().unwrap().join("\n");
        assert!(log.contains(r#""message":{"raw":"cmF3"}"#), "the raw message, base64url");
        assert!(log.contains("q=rfc822msgid%3Aabc%40x.com"), "without angle brackets");
    }
}
