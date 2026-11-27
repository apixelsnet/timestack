//! IMAP: folders, new messages since the last sync, flags, moving, and
//! waiting for new mail with IDLE. `imaps://host:993` (TLS), or
//! `imap+plain://127.0.0.1:143` for a mail bridge on this PC; a plain
//! connection to anywhere else is refused (`timestack_core::net`).
//!
//! Feature doc: docs/features/14-mail-accounts-and-reading.md

use std::fmt::Debug;
use std::time::Duration;

use async_imap::Session;
use async_imap::types::{Fetch, Flag, NameAttribute};
use futures_util::TryStreamExt;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;

use crate::{MailError, Result};

/// A folder and what it is for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folder {
    /// The server's name, such as `INBOX` or `[Gmail]/Sent Mail`.
    pub path: String,
    /// `inbox`, `sent`, `drafts`, `archive`, `trash`, `spam`, or the path.
    pub role: String,
}

/// A message read from a folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fetched {
    /// Its UID in the folder.
    pub uid: u32,
    /// Read.
    pub seen: bool,
    /// Flagged.
    pub flagged: bool,
    /// The raw message, when asked for.
    pub raw: Option<Vec<u8>>,
}

/// Where to connect.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Server {
    /// Host name.
    pub host: String,
    /// Port.
    pub port: u16,
    /// TLS from the start.
    pub tls: bool,
}

impl Server {
    /// Reads `imaps://host:993` or `imap+plain://127.0.0.1:143`.
    ///
    /// # Errors
    /// When the address is not one of those forms, carries a user name or
    /// password, or asks for an unencrypted connection to another machine.
    pub fn parse(url: &str) -> Result<Self> {
        let (scheme, rest) = url
            .split_once("://")
            .ok_or_else(|| MailError::Format("the incoming server is written like imaps://imap.example.com:993".into()))?;
        let tls = match scheme {
            "imaps" => true,
            "imap+plain" => false,
            _ => return Err(MailError::Format("the incoming server starts with imaps://".into())),
        };
        let rest = rest.trim_end_matches('/');
        if rest.contains('@') {
            return Err(MailError::Format(NO_CREDENTIALS.into()));
        }
        let (host, port) = match rest.rsplit_once(':') {
            Some((h, p)) => (h.to_owned(), p.parse().map_err(|_| MailError::Format("bad port".into()))?),
            None => (rest.to_owned(), if tls { 993 } else { 143 }),
        };
        if !timestack_core::net::is_bare_host(&host) {
            return Err(MailError::Format("the incoming server is written like imaps://imap.example.com:993".into()));
        }
        if !tls && !timestack_core::net::plain_mail_allowed(&host, timestack_core::net::lan_tests()) {
            return Err(MailError::Format(
                "unencrypted connections are only for a mail bridge on this PC (127.0.0.1); use imaps:// for a server elsewhere"
                    .into(),
            ));
        }
        Ok(Self { host, port, tls })
    }
}

/// Said when a server address carries a user name or password.
pub(crate) const NO_CREDENTIALS: &str = "leave the user name and password out of the server address; they have their own fields";

/// An IMAP session over TLS or plain TCP.
pub enum Conn {
    /// TLS.
    Tls(Box<Session<async_native_tls::TlsStream<TcpStream>>>),
    /// Plain, for local test servers.
    Plain(Session<TcpStream>),
}

async fn login<T: AsyncRead + AsyncWrite + Unpin + Debug + Send>(stream: T, user: &str, password: &str) -> Result<Session<T>> {
    let mut client = async_imap::Client::new(stream);
    let _greeting = client.read_response().await?;
    client.login(user, password).await.map_err(|(e, _)| {
        // A NO to LOGIN is a refused user name or password (RFC 3501
        // 6.2.3), whatever words the server uses for it.
        if matches!(e, async_imap::error::Error::No(_)) {
            return MailError::Auth;
        }
        let text = e.to_string();
        let lower = text.to_lowercase();
        if lower.contains("auth") || lower.contains("login") || lower.contains("credentials") {
            MailError::Auth
        } else {
            MailError::Imap(text)
        }
    })
}

/// Connects and signs in.
///
/// # Errors
/// When the server cannot be reached or refuses the sign-in.
pub async fn connect(server: &Server, user: &str, password: &str) -> Result<Conn> {
    let tcp = tokio::time::timeout(Duration::from_secs(20), TcpStream::connect((server.host.as_str(), server.port)))
        .await
        .map_err(|_| MailError::Imap(format!("{} did not answer", server.host)))??;
    if server.tls {
        let tls = async_native_tls::TlsConnector::new()
            .connect(server.host.as_str(), tcp)
            .await
            .map_err(|e| MailError::Imap(e.to_string()))?;
        Ok(Conn::Tls(Box::new(login(tls, user, password).await?)))
    } else {
        Ok(Conn::Plain(login(tcp, user, password).await?))
    }
}

fn role(path: &str, attrs: &[NameAttribute<'_>]) -> String {
    for a in attrs {
        let r = match a {
            NameAttribute::Sent => "sent",
            NameAttribute::Drafts => "drafts",
            NameAttribute::Trash => "trash",
            NameAttribute::Junk => "spam",
            NameAttribute::Archive | NameAttribute::All => "archive",
            _ => continue,
        };
        return r.to_owned();
    }
    let lower = path.to_lowercase();
    let last = lower.rsplit(['/', '.']).next().unwrap_or(&lower);
    match last {
        "inbox" => "inbox",
        "sent" | "sent items" | "sent mail" | "sent messages" => "sent",
        "drafts" => "drafts",
        "trash" | "deleted items" | "deleted messages" | "bin" => "trash",
        "spam" | "junk" | "junk e-mail" => "spam",
        "archive" | "archives" | "all mail" => "archive",
        _ => return path.to_owned(),
    }
    .to_owned()
}

macro_rules! with_session {
    ($conn:expr, $s:ident => $body:expr) => {
        match $conn {
            Conn::Tls($s) => $body,
            Conn::Plain($s) => $body,
        }
    };
}

fn fetched(f: &Fetch, with_body: bool) -> Option<Fetched> {
    let flags: Vec<Flag<'_>> = f.flags().collect();
    Some(Fetched {
        uid: f.uid?,
        seen: flags.iter().any(|x| matches!(x, Flag::Seen)),
        flagged: flags.iter().any(|x| matches!(x, Flag::Flagged)),
        raw: if with_body { f.body().map(<[u8]>::to_vec) } else { None },
    })
}

impl Conn {
    /// Selectable folders with their roles.
    ///
    /// # Errors
    /// When the server refuses.
    pub async fn folders(&mut self) -> Result<Vec<Folder>> {
        with_session!(self, s => {
            let names: Vec<_> = s.list(Some(""), Some("*")).await?.try_collect().await?;
            Ok(names
                .iter()
                .filter(|n| !n.attributes().iter().any(|a| matches!(a, NameAttribute::NoSelect)))
                .map(|n| Folder { path: n.name().to_owned(), role: role(n.name(), n.attributes()) })
                .collect())
        })
    }

    /// Selects a folder; returns its UIDVALIDITY.
    ///
    /// # Errors
    /// When the folder does not exist.
    pub async fn select(&mut self, path: &str) -> Result<u32> {
        with_session!(self, s => Ok(s.select(path).await?.uid_validity.unwrap_or(0)))
    }

    /// UIDs after `last` (or since `since`, such as `01-Nov-2026`, when `last` is 0).
    ///
    /// # Errors
    /// When the server refuses.
    pub async fn new_uids(&mut self, last: u32, since: &str) -> Result<Vec<u32>> {
        let query = if last == 0 { format!("SINCE {since}") } else { format!("UID {}:*", last + 1) };
        with_session!(self, s => {
            let mut uids: Vec<u32> = s.uid_search(&query).await?.into_iter().filter(|u| *u > last).collect();
            uids.sort_unstable();
            Ok(uids)
        })
    }

    /// Messages by UID, with their raw form when `body`.
    ///
    /// # Errors
    /// When the server refuses.
    pub async fn fetch(&mut self, uids: &[u32], body: bool) -> Result<Vec<Fetched>> {
        if uids.is_empty() {
            return Ok(Vec::new());
        }
        let set = uids.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
        let query = if body { "(UID FLAGS BODY.PEEK[])" } else { "(UID FLAGS)" };
        with_session!(self, s => {
            let all: Vec<Fetch> = s.uid_fetch(&set, query).await?.try_collect().await?;
            Ok(all.iter().filter_map(|f| fetched(f, body)).collect())
        })
    }

    /// Flags of every message from `from` on, to notice changes and removals.
    ///
    /// # Errors
    /// When the server refuses.
    pub async fn flags_from(&mut self, from: u32) -> Result<Vec<Fetched>> {
        with_session!(self, s => {
            let all: Vec<Fetch> = s.uid_fetch(format!("{}:*", from.max(1)), "(UID FLAGS)").await?.try_collect().await?;
            Ok(all.iter().filter_map(|f| fetched(f, false)).filter(|f| f.uid >= from).collect())
        })
    }

    /// Adds or removes a flag such as `\Seen`.
    ///
    /// # Errors
    /// When the server refuses.
    pub async fn set_flag(&mut self, uid: u32, add: bool, flag: &str) -> Result<()> {
        let q = format!("{}FLAGS ({flag})", if add { "+" } else { "-" });
        with_session!(self, s => {
            let _: Vec<Fetch> = s.uid_store(uid.to_string(), q).await?.try_collect().await?;
            Ok(())
        })
    }

    /// Moves a message to another folder (MOVE, or COPY and delete).
    ///
    /// # Errors
    /// When the server refuses.
    pub async fn move_to(&mut self, uid: u32, to: &str) -> Result<()> {
        with_session!(self, s => {
            if s.uid_mv(uid.to_string(), to).await.is_err() {
                s.uid_copy(uid.to_string(), to).await?;
                let _: Vec<Fetch> = s.uid_store(uid.to_string(), "+FLAGS (\\Deleted)").await?.try_collect().await?;
                let _: Vec<_> = s.uid_expunge(uid.to_string()).await?.try_collect().await?;
            }
            Ok(())
        })
    }

    /// Adds a raw message to a folder (a sent copy, a draft).
    ///
    /// # Errors
    /// When the server refuses.
    pub async fn append(&mut self, folder: &str, raw: &[u8], seen: bool) -> Result<()> {
        with_session!(self, s => Ok(s.append(folder, if seen { Some("(\\Seen)") } else { None }, None, raw).await?))
    }

    /// Ends the session.
    pub async fn logout(&mut self) {
        with_session!(self, s => { let _ = s.logout().await; })
    }
}

/// Waits until the server reports something new in INBOX, or `timeout`
/// passes. Returns whether something arrived.
///
/// # Errors
/// When the server cannot be reached or does not support IDLE.
pub async fn wait_for_mail(server: &Server, user: &str, password: &str, timeout: Duration) -> Result<bool> {
    async fn idle<T: AsyncRead + AsyncWrite + Unpin + Debug + Send>(mut s: Session<T>, timeout: Duration) -> Result<bool> {
        s.select("INBOX").await?;
        let mut handle = s.idle();
        handle.init().await?;
        let got = {
            let (wait, _stop) = handle.wait_with_timeout(timeout);
            matches!(wait.await?, async_imap::extensions::idle::IdleResponse::NewData(_))
        };
        let mut s = handle.done().await?;
        let _ = s.logout().await;
        Ok(got)
    }
    match connect(server, user, password).await? {
        Conn::Tls(s) => idle(*s, timeout).await,
        Conn::Plain(s) => idle(s, timeout).await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn servers_and_roles() {
        assert_eq!(
            Server::parse("imaps://imap.example.com").unwrap(),
            Server { host: "imap.example.com".into(), port: 993, tls: true },
            "TLS default"
        );
        assert_eq!(Server::parse("imap+plain://127.0.0.1:3143").unwrap().port, 3143, "plain with port");
        assert!(Server::parse("imap+plain://imap.example.com:143").is_err(), "plain to another machine refused");
        let e = Server::parse("imaps://ana:secret@imap.example.com:993").unwrap_err().to_string();
        assert!(!e.contains("secret"), "credentials in the address refused without repeating them");
        assert!(Server::parse("http://x").is_err(), "other schemes refused");
        assert_eq!(role("INBOX", &[]), "inbox", "inbox");
        assert_eq!(role("[Gmail]/Sent Mail", &[]), "sent", "gmail sent by name");
        assert_eq!(role("Stuff", &[NameAttribute::Trash]), "trash", "special-use flag");
        assert_eq!(role("Projects/2026", &[]), "Projects/2026", "other folders keep their path");
    }
}
