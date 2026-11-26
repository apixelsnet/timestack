//! Task imports: open tasks from Google Tasks, Microsoft To Do and Todoist,
//! read once into TimeStack tasks. Read-only on the provider side.
//!
//! Feature doc: docs/features/21-tasks.md

use jiff::civil::Date;
use serde_json::Value;

use crate::{CalendarError, Result, USER_AGENT};

/// The Google Tasks API.
pub const GOOGLE_BASE: &str = "https://tasks.googleapis.com/tasks/v1/";
/// The Todoist API.
pub const TODOIST_BASE: &str = "https://api.todoist.com/api/v1/";

/// Where a task comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// Google Tasks, with a Google account's token.
    Google,
    /// Microsoft To Do, with a Microsoft account's token (Graph).
    Microsoft,
    /// Todoist, with an API token the user pastes.
    Todoist,
}

/// One open task at a provider.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Imported {
    /// A stable key: `gtask:<id>`, `todo:<id>` or `todoist:<id>`.
    pub uid: String,
    /// The title.
    pub title: String,
    /// Notes or description.
    pub notes: String,
    /// The due day, if any.
    pub due: Option<Date>,
    /// The estimate in minutes, if any (Todoist durations).
    pub estimate: Option<u16>,
    /// The list or project name.
    pub list: String,
}

struct Http {
    http: reqwest::Client,
    token: String,
}

impl Http {
    async fn get(&self, url: url::Url) -> Result<Value> {
        let resp = self.http.get(url).bearer_auth(&self.token).header(reqwest::header::USER_AGENT, USER_AGENT).send().await?;
        match resp.status().as_u16() {
            401 | 403 => Err(CalendarError::Auth),
            s if !(200..300).contains(&s) => Err(CalendarError::Status(s)),
            _ => Ok(serde_json::from_str(&crate::read_text(resp, crate::MAX_JSON_BYTES).await?)?),
        }
    }
}

fn text(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or_default().trim().to_owned()
}

fn day(s: &str) -> Option<Date> {
    s.get(..10).and_then(|d| d.parse().ok())
}

fn array<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key).and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

/// Reads every open task from a source. `base` is the API's base address
/// (for Microsoft, the Graph base).
///
/// # Errors
/// [`CalendarError::Auth`] when the token is refused; other errors when the
/// service cannot be reached or answers badly.
pub async fn fetch(source: Source, token: &str, base: &str) -> Result<Vec<Imported>> {
    fetch_with(reqwest::Client::builder().timeout(std::time::Duration::from_secs(30)).build()?, source, token, base).await
}

/// [`fetch`] over a shared HTTP client; the token goes on each request.
///
/// # Errors
/// As for [`fetch`].
pub async fn fetch_with(http: reqwest::Client, source: Source, token: &str, base: &str) -> Result<Vec<Imported>> {
    let http = Http { http, token: token.to_owned() };
    let base = url::Url::parse(base)?;
    match source {
        Source::Google => google(&http, &base).await,
        Source::Microsoft => microsoft(&http, &base).await,
        Source::Todoist => todoist(&http, &base).await,
    }
}

async fn google(http: &Http, base: &url::Url) -> Result<Vec<Imported>> {
    let mut out = Vec::new();
    let lists = http.get(base.join("users/@me/lists?maxResults=100")?).await?;
    for list in array(&lists, "items") {
        let (id, name) = (text(list, "id"), text(list, "title"));
        let mut page = String::new();
        loop {
            let mut url = base.join(&format!("lists/{id}/tasks"))?;
            url.query_pairs_mut()
                .append_pair("showCompleted", "false")
                .append_pair("showHidden", "false")
                .append_pair("maxResults", "100");
            if !page.is_empty() {
                url.query_pairs_mut().append_pair("pageToken", &page);
            }
            let v = http.get(url).await?;
            for t in array(&v, "items") {
                let title = text(t, "title");
                if title.is_empty() || text(t, "status") == "completed" || t.get("deleted").and_then(Value::as_bool) == Some(true)
                {
                    continue;
                }
                out.push(Imported {
                    uid: format!("gtask:{}", text(t, "id")),
                    title,
                    notes: text(t, "notes"),
                    due: day(&text(t, "due")),
                    estimate: None,
                    list: name.clone(),
                });
            }
            page = text(&v, "nextPageToken");
            if page.is_empty() {
                break;
            }
        }
    }
    Ok(out)
}

async fn microsoft(http: &Http, base: &url::Url) -> Result<Vec<Imported>> {
    let mut out = Vec::new();
    let lists = http.get(base.join("me/todo/lists")?).await?;
    for list in array(&lists, "value") {
        let (id, name) = (text(list, "id"), text(list, "displayName"));
        let mut url = base.join(&format!("me/todo/lists/{id}/tasks"))?;
        url.query_pairs_mut().append_pair("$filter", "status ne 'completed'").append_pair("$top", "100");
        let mut next = Some(url);
        while let Some(u) = next.take() {
            let v = http.get(u).await?;
            for t in array(&v, "value") {
                let title = text(t, "title");
                if title.is_empty() || text(t, "status") == "completed" {
                    continue;
                }
                let notes =
                    t.get("body").filter(|b| text(b, "contentType") == "text").map(|b| text(b, "content")).unwrap_or_default();
                out.push(Imported {
                    uid: format!("todo:{}", text(t, "id")),
                    title,
                    notes,
                    due: t.get("dueDateTime").and_then(|d| day(&text(d, "dateTime"))),
                    estimate: None,
                    list: name.clone(),
                });
            }
            next = match v.get("@odata.nextLink").and_then(Value::as_str) {
                Some(l) => Some(crate::same_origin(base, l)?),
                None => None,
            };
        }
    }
    Ok(out)
}

async fn todoist(http: &Http, base: &url::Url) -> Result<Vec<Imported>> {
    let mut out = Vec::new();
    let projects = http.get(base.join("projects?limit=200")?).await.unwrap_or(Value::Null);
    let project_name = |id: &str| -> String {
        array(&projects, "results").iter().find(|p| text(p, "id") == id).map(|p| text(p, "name")).unwrap_or_default()
    };
    let mut cursor = String::new();
    loop {
        let mut url = base.join("tasks")?;
        url.query_pairs_mut().append_pair("limit", "200");
        if !cursor.is_empty() {
            url.query_pairs_mut().append_pair("cursor", &cursor);
        }
        let v = http.get(url).await?;
        for t in array(&v, "results") {
            let title = text(t, "content");
            if title.is_empty() || t.get("checked").and_then(Value::as_bool) == Some(true) {
                continue;
            }
            let estimate = t
                .get("duration")
                .filter(|d| text(d, "unit") == "minute")
                .and_then(|d| d.get("amount"))
                .and_then(Value::as_u64)
                .and_then(|m| u16::try_from(m).ok());
            out.push(Imported {
                uid: format!("todoist:{}", text(t, "id")),
                title,
                notes: text(t, "description"),
                due: t.get("due").and_then(|d| day(&text(d, "date"))),
                estimate,
                list: project_name(&text(t, "project_id")),
            });
        }
        cursor = text(&v, "next_cursor");
        if cursor.is_empty() {
            break;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    use jiff::civil::date;

    use super::*;

    fn serve(pages: Vec<(&'static str, &'static str)>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}/", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut s = stream.unwrap();
                let mut buf = vec![0u8; 65536];
                let n = s.read(&mut buf).unwrap();
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let line = req.lines().next().unwrap_or("").to_owned();
                let (code, body) =
                    pages.iter().find(|(p, _)| line.contains(p)).map_or(("401 Unauthorized", "{}"), |(_, b)| ("200 OK", *b));
                let resp = format!(
                    "HTTP/1.1 {code}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                s.write_all(resp.as_bytes()).unwrap();
            }
        });
        base
    }

    #[tokio::test]
    async fn reads_open_tasks_from_each_source() {
        let base = serve(vec![
            ("GET /users/@me/lists", r#"{"items":[{"id":"L1","title":"My Tasks"}]}"#),
            ("pageToken=p2", r#"{"items":[{"id":"t3","title":"Second page","status":"needsAction"}]}"#),
            (
                "GET /lists/L1/tasks",
                r#"{"items":[{"id":"t1","title":"Renew passport","notes":"Photo first","due":"2026-11-27T00:00:00.000Z","status":"needsAction"},{"id":"t2","title":"Done one","status":"completed"},{"id":"t4","title":"","status":"needsAction"}],"nextPageToken":"p2"}"#,
            ),
        ]);
        let g = fetch(Source::Google, "tok", &base).await.unwrap();
        assert_eq!(g.len(), 2, "open tasks over two pages: {g:?}");
        assert_eq!(
            (g[0].uid.as_str(), g[0].due, g[0].notes.as_str(), g[0].list.as_str()),
            ("gtask:t1", Some(date(2026, 11, 27)), "Photo first", "My Tasks"),
            "fields"
        );

        let base = serve(vec![
            ("GET /me/todo/lists ", r#"{"value":[{"id":"A","displayName":"Errands"}]}"#),
            (
                "GET /me/todo/lists/A/tasks",
                r#"{"value":[{"id":"x1","title":"Buy stamps","status":"notStarted","body":{"content":"Ten","contentType":"text"},"dueDateTime":{"dateTime":"2026-11-30T00:00:00.0000000","timeZone":"UTC"}}]}"#,
            ),
        ]);
        let m = fetch(Source::Microsoft, "tok", &base).await.unwrap();
        let want = Imported {
            uid: "todo:x1".into(),
            title: "Buy stamps".into(),
            notes: "Ten".into(),
            due: Some(date(2026, 11, 30)),
            estimate: None,
            list: "Errands".into(),
        };
        assert_eq!(m, [want], "To Do");

        let base = serve(vec![
            ("GET /projects", r#"{"results":[{"id":"P","name":"Studio"}]}"#),
            ("cursor=c2", r#"{"results":[{"id":"9","content":"Mix track","project_id":"P"}],"next_cursor":null}"#),
            (
                "GET /tasks",
                r#"{"results":[{"id":"8","content":"Edit video","description":"Cut 2","project_id":"P","due":{"date":"2026-12-01"},"duration":{"amount":90,"unit":"minute"}}],"next_cursor":"c2"}"#,
            ),
        ]);
        let t = fetch(Source::Todoist, "tok", &base).await.unwrap();
        assert_eq!(t.len(), 2, "two pages");
        assert_eq!(
            (t[0].estimate, t[0].due, t[0].list.as_str()),
            (Some(90), Some(date(2026, 12, 1)), "Studio"),
            "duration and project"
        );

        let base = serve(vec![]);
        assert!(matches!(fetch(Source::Todoist, "bad", &base).await, Err(CalendarError::Auth)), "a refused token");
    }
}
