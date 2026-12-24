//! Signing in to Google and Microsoft from a desktop app: OAuth 2.0 with
//! PKCE and a loopback redirect (RFC 8252). The browser opens the
//! provider's page; the provider sends the result to a port on this PC.
//!
//! Feature doc: docs/features/04-google.md, docs/features/05-microsoft.md

use std::time::Duration;

use serde::Deserialize;
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use crate::{CalendarError, Result, USER_AGENT, b64};

/// A sign-in provider's addresses and the app's client.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Provider {
    /// Name shown to people.
    pub name: &'static str,
    /// Authorization page.
    pub auth_url: String,
    /// Token endpoint.
    pub token_url: String,
    /// Client ID registered for TimeStack.
    pub client_id: String,
    /// Google's desktop clients have a secret that is not secret; Microsoft's have none.
    pub client_secret: Option<String>,
    /// Scopes asked for.
    pub scopes: Vec<&'static str>,
    /// The scope that lets TimeStack change tasks (Google Tasks, Microsoft To Do).
    pub tasks_scope: &'static str,
    /// The scope that lets TimeStack read and change contacts. It is asked for
    /// only when an account's contacts are synced ([`Provider::with_contacts`]).
    pub contacts_scope: &'static str,
}

impl Provider {
    /// Google, when a client ID is given.
    #[must_use]
    pub fn google(client_id: &str, client_secret: Option<&str>) -> Self {
        Self {
            name: "Google",
            auth_url: "https://accounts.google.com/o/oauth2/v2/auth".into(),
            token_url: "https://oauth2.googleapis.com/token".into(),
            client_id: client_id.into(),
            client_secret: client_secret.map(str::to_owned),
            scopes: vec![
                "openid",
                "email",
                "https://www.googleapis.com/auth/calendar",
                "https://www.googleapis.com/auth/gmail.modify",
                "https://www.googleapis.com/auth/gmail.send",
                "https://www.googleapis.com/auth/gmail.settings.basic",
                "https://www.googleapis.com/auth/tasks",
            ],
            tasks_scope: "https://www.googleapis.com/auth/tasks",
            contacts_scope: "https://www.googleapis.com/auth/contacts",
        }
    }

    /// The same, asking for contacts too.
    #[must_use]
    pub fn with_contacts(mut self) -> Self {
        self.scopes.push(self.contacts_scope);
        self
    }

    /// Microsoft (work, school and personal accounts), when a client ID is given.
    #[must_use]
    pub fn microsoft(client_id: &str) -> Self {
        Self {
            name: "Microsoft",
            auth_url: "https://login.microsoftonline.com/common/oauth2/v2.0/authorize".into(),
            token_url: "https://login.microsoftonline.com/common/oauth2/v2.0/token".into(),
            client_id: client_id.into(),
            client_secret: None,
            scopes: vec![
                "openid",
                "email",
                "offline_access",
                "User.Read",
                "Calendars.ReadWrite",
                "Mail.ReadWrite",
                "Mail.Send",
                "MailboxSettings.ReadWrite",
                "Tasks.ReadWrite",
            ],
            tasks_scope: "Tasks.ReadWrite",
            contacts_scope: "Contacts.ReadWrite",
        }
    }
}

/// Tokens from a provider.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Tokens {
    /// For API calls; lasts about an hour.
    pub access_token: String,
    /// For new access tokens; kept in the secret store.
    #[serde(default)]
    pub refresh_token: Option<String>,
    /// Seconds until the access token ends.
    #[serde(default)]
    pub expires_in: Option<i64>,
    /// OpenID Connect ID token, with the account's email address.
    #[serde(default)]
    pub id_token: Option<String>,
    /// The scopes granted, separated by spaces, when the provider says.
    #[serde(default)]
    pub scope: Option<String>,
}

/// Whether `scope` (as a token response gives it) grants `wanted`. Microsoft
/// gives its scopes with the API's address in front
/// (`https://graph.microsoft.com/Tasks.ReadWrite`) and in any case.
#[must_use]
pub fn grants(scope: &str, wanted: &str) -> bool {
    let wanted = wanted.to_ascii_lowercase();
    scope.split_whitespace().map(str::to_ascii_lowercase).any(|s| s == wanted || s.ends_with(&format!("/{wanted}")))
}

impl Tokens {
    /// Whether these tokens let TimeStack change tasks; `None` when the
    /// provider did not say which scopes it granted.
    #[must_use]
    pub fn can_change_tasks(&self, p: &Provider) -> Option<bool> {
        self.scope.as_deref().map(|s| grants(s, p.tasks_scope))
    }

    /// Whether these tokens let TimeStack read and change contacts; `None`
    /// when the provider did not say which scopes it granted.
    #[must_use]
    pub fn can_change_contacts(&self, p: &Provider) -> Option<bool> {
        self.scope.as_deref().map(|s| grants(s, p.contacts_scope))
    }

    /// The email address in the ID token, if any.
    #[must_use]
    pub fn email(&self) -> Option<String> {
        let payload = self.id_token.as_deref()?.split('.').nth(1)?;
        let json: serde_json::Value = serde_json::from_slice(&b64::decode(payload)?).ok()?;
        json.get("email").or_else(|| json.get("preferred_username")).and_then(|v| v.as_str()).map(str::to_owned)
    }
}

/// A PKCE verifier and its S256 challenge.
#[derive(Clone, Debug)]
pub struct Pkce {
    /// Sent with the token request.
    pub verifier: String,
    /// Sent with the authorization request.
    pub challenge: String,
}

/// Random text from 32 random bytes.
///
/// # Errors
/// When the system has no random source.
pub fn random_token() -> Result<String> {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).map_err(|e| CalendarError::SignIn(e.to_string()))?;
    Ok(b64::encode(&b))
}

impl Pkce {
    /// A new pair.
    ///
    /// # Errors
    /// When the system has no random source.
    pub fn new() -> Result<Self> {
        let verifier = random_token()?;
        let challenge = b64::encode(&Sha256::digest(verifier.as_bytes()));
        Ok(Self { verifier, challenge })
    }
}

/// The address to open in the browser.
///
/// # Errors
/// When the provider's address is not a URL.
pub fn auth_link(p: &Provider, redirect: &str, pkce: &Pkce, state: &str, login_hint: Option<&str>) -> Result<url::Url> {
    let mut u = url::Url::parse(&p.auth_url)?;
    {
        let mut q = u.query_pairs_mut();
        q.append_pair("client_id", &p.client_id)
            .append_pair("redirect_uri", redirect)
            .append_pair("response_type", "code")
            .append_pair("scope", &p.scopes.join(" "))
            .append_pair("code_challenge", &pkce.challenge)
            .append_pair("code_challenge_method", "S256")
            .append_pair("state", state)
            .append_pair("access_type", "offline")
            .append_pair("prompt", "consent");
        if let Some(h) = login_hint {
            q.append_pair("login_hint", h);
        }
    }
    Ok(u)
}

/// A port on this PC waiting for the provider's redirect.
pub struct Loopback {
    listener: TcpListener,
    /// `http://127.0.0.1:<port>/`.
    pub redirect: String,
    /// The words of the page the browser shows after the redirect.
    pub words: PageWords,
}

/// The words of the page the browser shows after the redirect, in the
/// language the window shows. English unless the app gives others.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageWords {
    /// Its language tag, such as `de`.
    pub lang: String,
    /// Whether it is written right to left.
    pub rtl: bool,
    /// The title after a sign-in that worked.
    pub done_title: String,
    /// The line under it.
    pub done_body: String,
    /// The title after a sign-in that did not finish.
    pub fail_title: String,
    /// The line under it.
    pub fail_body: String,
}

impl Default for PageWords {
    fn default() -> Self {
        Self {
            lang: "en".into(),
            rtl: false,
            done_title: "You are signed in".into(),
            done_body: "Your calendars and mail appear in TimeStack in a moment. You can close this tab.".into(),
            fail_title: "Sign-in did not finish".into(),
            fail_body: "Go back to TimeStack and try again. You can close this tab.".into(),
        }
    }
}

/// The page's look (docs/features/11-design.md): the lock screen's layout,
/// a 56 px tile, a 28 px title, Fluent neutrals, light or dark as Windows is set.
const PAGE_STYLE: &str = concat!(
    ":root{--bg:#F3F3F3;--fg:#1B1B1B;--muted:#5C5C5C;--accent:#005FB8;--on-accent:#FFFFFF;",
    "--danger:#C42B1C;--on-danger:#FFFFFF;color-scheme:light dark}",
    "@media (prefers-color-scheme:dark){:root{--bg:#202020;--fg:#FFFFFF;--muted:#C5C5C5;",
    "--accent:#60CDFF;--on-accent:#000000;--danger:#FF99A4;--on-danger:#000000}}",
    "html,body{height:100%;margin:0}",
    "body{display:grid;place-items:center;background:var(--bg);color:var(--fg);",
    "font:14px/1.45 \"Segoe UI Variable Text\",\"Segoe UI\",system-ui,sans-serif;-webkit-font-smoothing:antialiased}",
    "main{display:flex;flex-direction:column;align-items:center;gap:10px;text-align:center;padding:32px;max-width:440px}",
    ".tile{width:56px;height:56px;border-radius:8px;display:grid;place-items:center;",
    "background:var(--accent);color:var(--on-accent)}",
    ".tile.bad{background:var(--danger);color:var(--on-danger)}",
    "h1{margin:8px 0 0;font:600 28px/1.25 \"Segoe UI Variable Display\",\"Segoe UI\",system-ui,sans-serif;",
    "letter-spacing:-.4px}",
    "p{margin:0;color:var(--muted)}",
);

/// Text put into the page, with the characters HTML gives meaning to escaped.
fn esc(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The page the browser shows after the redirect: a check mark when the
/// sign-in worked, an exclamation mark when it did not.
fn page(ok: bool, w: &PageWords) -> String {
    let (tile, icon, title, body) = if ok {
        ("", "<path d=\"m3.5 8.5 3 3 6-7\"/>", &w.done_title, &w.done_body)
    } else {
        (" bad", "<path d=\"M8 4v5\"/><path d=\"M8 11.75v.25\"/>", &w.fail_title, &w.fail_body)
    };
    format!(
        concat!(
            "<!doctype html><html lang=\"{lang}\" dir={dir}><meta charset=utf-8>",
            "<meta name=viewport content=\"width=device-width,initial-scale=1\"><title>TimeStack</title><style>{style}",
            "</style><main><div class=\"tile{tile}\"><svg width=28 height=28 viewBox=\"0 0 16 16\" fill=none ",
            "stroke=currentColor stroke-width=1.5 stroke-linecap=round stroke-linejoin=round aria-hidden=true>{icon}",
            "</svg></div><h1>{title}</h1><p>{body}</p></main>"
        ),
        lang = esc(&w.lang),
        dir = if w.rtl { "rtl" } else { "ltr" },
        style = PAGE_STYLE,
        tile = tile,
        icon = icon,
        title = esc(title),
        body = esc(body),
    )
}

impl Loopback {
    /// Listens on a free port.
    ///
    /// # Errors
    /// When no port can be opened.
    pub async fn bind() -> Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await.map_err(|e| CalendarError::SignIn(e.to_string()))?;
        let port = listener.local_addr().map_err(|e| CalendarError::SignIn(e.to_string()))?.port();
        Ok(Self { listener, redirect: format!("http://127.0.0.1:{port}/"), words: PageWords::default() })
    }

    /// Waits for the redirect and returns its code, after checking `state`.
    /// Requests without a code (a browser asking for a favicon) are answered and skipped.
    ///
    /// # Errors
    /// When the provider reports an error, the state does not match, or `timeout` passes.
    pub async fn code(self, state: &str, timeout: Duration) -> Result<String> {
        let wait = async {
            loop {
                let (mut sock, _) = self.listener.accept().await.map_err(|e| CalendarError::SignIn(e.to_string()))?;
                let mut buf = vec![0u8; 8192];
                let n = sock.read(&mut buf).await.map_err(|e| CalendarError::SignIn(e.to_string()))?;
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let path = req.lines().next().and_then(|l| l.split_whitespace().nth(1)).unwrap_or("/").to_owned();
                let query = path.split_once('?').map_or("", |(_, q)| q).to_owned();
                let pairs: Vec<(String, String)> = url::form_urlencoded::parse(query.as_bytes()).into_owned().collect();
                let get = |k: &str| pairs.iter().find(|(a, _)| a == k).map(|(_, v)| v.clone());
                let (code, error) = (get("code"), get("error"));
                if code.is_none() && error.is_none() {
                    let _ = sock.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
                    continue;
                }
                let ok = code.is_some() && get("state").as_deref() == Some(state);
                let page = page(ok, &self.words);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
                    page.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
                if let Some(e) = error {
                    return Err(CalendarError::SignIn(e));
                }
                return match code {
                    Some(c) if ok => Ok(c),
                    _ => Err(CalendarError::SignIn("the answer did not match this sign-in".into())),
                };
            }
        };
        tokio::time::timeout(timeout, wait).await.map_err(|_| CalendarError::SignIn("no answer within 5 minutes".into()))?
    }
}

async fn token_request(http: &reqwest::Client, p: &Provider, form: &[(&str, &str)]) -> Result<Tokens> {
    let mut form: Vec<(&str, &str)> = form.to_vec();
    form.push(("client_id", &p.client_id));
    if let Some(s) = &p.client_secret {
        form.push(("client_secret", s));
    }
    let resp = http.post(&p.token_url).header(reqwest::header::USER_AGENT, USER_AGENT).form(&form).send().await?;
    let status = resp.status().as_u16();
    let text = crate::read_text(resp, crate::MAX_TOKEN_BYTES).await?;
    if status == 400 || status == 401 {
        return Err(if text.contains("invalid_grant") {
            CalendarError::Auth
        } else {
            CalendarError::SignIn(text.chars().take(200).collect())
        });
    }
    if !(200..300).contains(&status) {
        return Err(CalendarError::Status(status));
    }
    Ok(serde_json::from_str(&text)?)
}

/// Trades the redirect's code for tokens.
///
/// # Errors
/// When the provider refuses the code.
pub async fn exchange(http: &reqwest::Client, p: &Provider, code: &str, redirect: &str, pkce: &Pkce) -> Result<Tokens> {
    token_request(
        http,
        p,
        &[("grant_type", "authorization_code"), ("code", code), ("redirect_uri", redirect), ("code_verifier", &pkce.verifier)],
    )
    .await
}

/// A new access token from a refresh token.
///
/// # Errors
/// [`CalendarError::Auth`] when the refresh token is no longer valid (the
/// person must sign in again); others when the provider cannot be reached.
pub async fn refresh(http: &reqwest::Client, p: &Provider, refresh_token: &str) -> Result<Tokens> {
    token_request(http, p, &[("grant_type", "refresh_token"), ("refresh_token", refresh_token)]).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_and_links() {
        let p = Pkce::new().unwrap();
        assert_eq!(p.verifier.len(), 43, "32 bytes in base64url");
        assert_eq!(p.challenge.len(), 43, "SHA-256 in base64url");
        let g = Provider::google("id1", Some("s"));
        let link = auth_link(&g, "http://127.0.0.1:5000/", &p, "st", Some("a@b.c")).unwrap();
        let q: Vec<(String, String)> = link.query_pairs().into_owned().collect();
        assert!(q.contains(&("code_challenge_method".into(), "S256".into())), "S256");
        assert!(q.contains(&("redirect_uri".into(), "http://127.0.0.1:5000/".into())), "loopback");
        assert!(q.iter().any(|(k, v)| k == "scope" && v.contains("calendar")), "calendar scope");
        assert!(!g.scopes.contains(&g.contacts_scope), "contacts are not asked for");
        assert!(g.clone().with_contacts().scopes.contains(&g.contacts_scope), "until they are synced");
    }

    #[test]
    fn tells_whether_tasks_can_be_changed() {
        let g = Provider::google("id1", None);
        let m = Provider::microsoft("id2");
        let read = "openid https://www.googleapis.com/auth/calendar https://www.googleapis.com/auth/tasks.readonly";
        assert!(!grants(read, g.tasks_scope), "read-only tasks of an account added before 1.2");
        assert!(grants(&format!("{read} https://www.googleapis.com/auth/tasks"), g.tasks_scope), "renewed");
        assert!(
            grants("https://graph.microsoft.com/tasks.readwrite https://graph.microsoft.com/User.Read openid", m.tasks_scope),
            "Microsoft, with its address and in lower case"
        );
        assert!(!grants(
            "https://graph.microsoft.com/Tasks.Read https://graph.microsoft.com/Tasks.ReadWrite.Shared",
            m.tasks_scope
        ));
        let unknown = Tokens { access_token: "a".into(), refresh_token: None, expires_in: None, id_token: None, scope: None };
        assert_eq!(unknown.can_change_tasks(&g), None, "not said");
    }

    #[test]
    fn email_from_id_token() {
        let payload = b64::encode(br#"{"email":"ana@example.com"}"#);
        let t = Tokens {
            access_token: "a".into(),
            refresh_token: None,
            expires_in: None,
            id_token: Some(format!("x.{payload}.y")),
            scope: None,
        };
        assert_eq!(t.email().as_deref(), Some("ana@example.com"), "email read");
    }

    #[tokio::test]
    async fn loopback_returns_the_code_and_checks_state() {
        let lb = Loopback::bind().await.unwrap();
        let redirect = lb.redirect.clone();
        let task = tokio::spawn(async move { lb.code("s1", Duration::from_secs(5)).await });
        let http = reqwest::Client::new();
        let _ = http.get(format!("{redirect}favicon.ico")).send().await;
        let page = http.get(format!("{redirect}?state=s1&code=c-42")).send().await.unwrap().text().await.unwrap();
        assert!(page.contains("signed in"), "done page");
        assert!(page.contains("prefers-color-scheme:dark"), "done page follows the Windows theme");
        assert_eq!(task.await.unwrap().unwrap(), "c-42", "code returned");

        let lb = Loopback::bind().await.unwrap();
        let redirect = lb.redirect.clone();
        let task = tokio::spawn(async move { lb.code("s1", Duration::from_secs(5)).await });
        let _ = http.get(format!("{redirect}?state=other&code=c")).send().await;
        assert!(task.await.unwrap().is_err(), "wrong state refused");
    }
}
