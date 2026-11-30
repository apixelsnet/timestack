//! IMAP: folders, new messages since the last sync, flags, moving, and
//! waiting for new mail with IDLE. `imaps://host:993` (TLS), or
//! `imap+plain://127.0.0.1:143` for a mail bridge on this PC; a plain
//! connection to anywhere else is refused (`timestack_core::net`).
//!
//! Feature doc: docs/features/14-mail-accounts-and-reading.md

use std::fmt::Debug;
use std::future::Future;
use std::io;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll};
use std::time::Duration;

use async_imap::Session;
use async_imap::types::{Fetch, Flag, NameAttribute};
use futures_util::TryStreamExt;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::TcpStream;
use tokio::time::Sleep;

use crate::{MailError, Result};

/// How long the server may send or take nothing while TimeStack waits on it.
/// Past this the call fails, so a stalled server cannot hold a sync forever.
const QUIET: Duration = Duration::from_secs(120);

/// The most messages one flag change names.
pub const BATCH: usize = 200;

/// Said when the server stopped answering; see [`QUIET`].
pub(crate) const STOPPED: &str = "the mail server stopped answering for 2 minutes";

/// A connection that fails a read or write once the other side has sent or
/// taken nothing for `limit`. Time spent between calls does not count: the
/// clock starts when a read or write first has to wait. Once it has stalled,
/// every later call fails at once: the session is out of step and no use.
#[derive(Debug)]
pub struct Quiet<S> {
    inner: S,
    limit: Duration,
    read: Option<Pin<Box<Sleep>>>,
    write: Option<Pin<Box<Sleep>>>,
    dead: Arc<AtomicBool>,
}

impl<S> Quiet<S> {
    /// Wraps a stream.
    pub fn new(inner: S, limit: Duration) -> Self {
        Self { inner, limit, read: None, write: None, dead: Arc::default() }
    }

    /// A flag that turns true once the connection has stalled.
    pub fn stalled_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.dead)
    }
}

fn stopped() -> io::Error {
    io::Error::new(io::ErrorKind::TimedOut, STOPPED)
}

/// Starts the clock for a wait, or reads it; true once `limit` has passed.
fn stalled(clock: &mut Option<Pin<Box<Sleep>>>, limit: Duration, cx: &mut Context<'_>) -> bool {
    let sleep = clock.get_or_insert_with(|| Box::pin(tokio::time::sleep(limit)));
    if sleep.as_mut().poll(cx).is_ready() {
        *clock = None;
        return true;
    }
    false
}

/// Ends a wait: progress clears the clock; a stall becomes an error and marks the connection dead.
fn settle<T>(
    poll: Poll<io::Result<T>>,
    clock: &mut Option<Pin<Box<Sleep>>>,
    limit: Duration,
    dead: &AtomicBool,
    cx: &mut Context<'_>,
) -> Poll<io::Result<T>> {
    match poll {
        Poll::Ready(r) => {
            *clock = None;
            Poll::Ready(r)
        }
        Poll::Pending if stalled(clock, limit, cx) => {
            dead.store(true, Ordering::Relaxed);
            Poll::Ready(Err(stopped()))
        }
        Poll::Pending => Poll::Pending,
    }
}

impl<S: AsyncRead + Unpin> AsyncRead for Quiet<S> {
    fn poll_read(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        if this.dead.load(Ordering::Relaxed) {
            return Poll::Ready(Err(stopped()));
        }
        let poll = Pin::new(&mut this.inner).poll_read(cx, buf);
        settle(poll, &mut this.read, this.limit, &this.dead, cx)
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for Quiet<S> {
    fn poll_write(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        if this.dead.load(Ordering::Relaxed) {
            return Poll::Ready(Err(stopped()));
        }
        let poll = Pin::new(&mut this.inner).poll_write(cx, buf);
        settle(poll, &mut this.write, this.limit, &this.dead, cx)
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        if this.dead.load(Ordering::Relaxed) {
            return Poll::Ready(Err(stopped()));
        }
        let poll = Pin::new(&mut this.inner).poll_flush(cx);
        settle(poll, &mut this.write, this.limit, &this.dead, cx)
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().inner).poll_shutdown(cx)
    }
}

/// The other side closed the connection.
pub(crate) fn ended() -> io::Error {
    io::Error::new(io::ErrorKind::UnexpectedEof, "the connection to the mail server was lost")
}

/// A connection whose end is an error. async-imap takes the end of the
/// stream for the end of an answer, so a closed connection read as an empty
/// folder, and TimeStack removed that folder's mail from this PC.
#[derive(Debug)]
struct Open<S>(S);

impl<S: AsyncRead + Unpin> AsyncRead for Open<S> {
    fn poll_read(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        let (room, before) = (buf.remaining(), buf.filled().len());
        let poll = Pin::new(&mut self.get_mut().0).poll_read(cx, buf);
        if matches!(poll, Poll::Ready(Ok(()))) && room > 0 && buf.filled().len() == before {
            return Poll::Ready(Err(ended()));
        }
        poll
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for Open<S> {
    fn poll_write(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.get_mut().0).poll_write(cx, buf)
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().0).poll_flush(cx)
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().0).poll_shutdown(cx)
    }
}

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
pub struct Conn {
    session: Sess,
    stalled: Arc<AtomicBool>,
    lost: bool,
    /// Messages in the selected folder when it was selected.
    exists: u32,
}

enum Sess {
    /// TLS.
    Tls(Box<Session<Open<async_native_tls::TlsStream<Quiet<TcpStream>>>>>),
    /// Plain, for local test servers.
    Plain(Session<Open<Quiet<TcpStream>>>),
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
    connect_quiet(server, user, password, QUIET).await
}

/// Connects and signs in; a read or write that waits longer than `quiet` fails.
async fn connect_quiet(server: &Server, user: &str, password: &str, quiet: Duration) -> Result<Conn> {
    let tcp = tokio::time::timeout(Duration::from_secs(20), TcpStream::connect((server.host.as_str(), server.port)))
        .await
        .map_err(|_| MailError::Imap(format!("{} did not answer", server.host)))??;
    let tcp = Quiet::new(tcp, quiet);
    let stalled = tcp.stalled_flag();
    let session = if server.tls {
        let tls = async_native_tls::TlsConnector::new()
            .connect(server.host.as_str(), tcp)
            .await
            .map_err(|e| MailError::Imap(e.to_string()))?;
        Sess::Tls(Box::new(login(Open(tls), user, password).await?))
    } else {
        Sess::Plain(login(Open(tcp), user, password).await?)
    };
    Ok(Conn { session, stalled, lost: false, exists: 0 })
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

/// Names a command's result type, so `?` works inside `with_session!`.
async fn command<T>(work: impl Future<Output = Result<T>>) -> Result<T> {
    work.await
}

/// Runs a command on the session. After a network failure, or the server's
/// BYE (which async-imap reports as one), the connection is lost, and later
/// commands fail at once: async-imap would answer them with nothing, as if the
/// folders were empty. A command the server only refused leaves it as it was.
macro_rules! with_session {
    ($conn:expr, $s:ident => $body:expr) => {{
        let result = if $conn.lost() {
            Err(MailError::Io(ended()))
        } else {
            command(async {
                match &mut $conn.session {
                    Sess::Tls($s) => $body,
                    Sess::Plain($s) => $body,
                }
            })
            .await
        };
        $conn.lost |= matches!(result, Err(MailError::Io(_)));
        result
    }};
}

/// The search for a folder's new messages: after `last`, and while the folder
/// is still being read for the first time (`filling`) or nothing of it was
/// read, only those since a day.
fn new_mail_query(last: u32, since: &str, filling: bool) -> String {
    match (last, filling) {
        (0, _) => format!("SINCE {since}"),
        (_, true) => format!("UID {}:* SINCE {since}", last.saturating_add(1)),
        (_, false) => format!("UID {}:*", last.saturating_add(1)),
    }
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
    /// The server stopped answering: the session is no use, and every later call fails at once.
    #[must_use]
    pub fn stalled(&self) -> bool {
        self.stalled.load(Ordering::Relaxed)
    }

    /// The connection ended: the network dropped it, the server said BYE or
    /// it stalled. The session is no use; connect again to go on.
    #[must_use]
    pub fn lost(&self) -> bool {
        self.lost || self.stalled()
    }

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
        let folder = with_session!(self, s => Ok(s.select(path).await?))?;
        self.exists = folder.exists;
        Ok(folder.uid_validity.unwrap_or(0))
    }

    /// UIDs after `last`, in order. Only those since `since` (such as
    /// `01-Nov-2026`) when `last` is 0, and while the folder is still being
    /// read for the first time (`filling`).
    ///
    /// # Errors
    /// When the server refuses.
    pub async fn new_uids(&mut self, last: u32, since: &str, filling: bool) -> Result<Vec<u32>> {
        let query = new_mail_query(last, since, filling);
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
    /// When the server refuses, or lists nothing in a folder that has messages:
    /// the range always takes in the last one (RFC 3501 6.4.8), and async-imap
    /// answers a refusal with nothing, which would read as all of them removed.
    pub async fn flags_from(&mut self, from: u32) -> Result<Vec<Fetched>> {
        let all: Vec<Fetched> = with_session!(self, s => {
            let all: Vec<Fetch> = s.uid_fetch(format!("{}:*", from.max(1)), "(UID FLAGS)").await?.try_collect().await?;
            Ok(all.iter().filter_map(|f| fetched(f, false)).collect())
        })?;
        if all.is_empty() && self.exists > 0 {
            return Err(MailError::Imap("it did not list the folder's messages".into()));
        }
        Ok(all.into_iter().filter(|f| f.uid >= from).collect())
    }

    /// Adds or removes a flag such as `\Seen` on messages of the selected
    /// folder, in one command. At most [`BATCH`] at a time, so the command
    /// stays short enough for every server.
    ///
    /// # Errors
    /// When the server refuses. async-imap's own `uid_store` leaves out the
    /// server's answer, so a refused change looked like one that was made.
    pub async fn set_flags(&mut self, uids: &[u32], add: bool, flag: &str) -> Result<()> {
        if uids.is_empty() {
            return Ok(());
        }
        let set = uids.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
        let command = format!("UID STORE {set} {}FLAGS.SILENT ({flag})", if add { "+" } else { "-" });
        with_session!(self, s => Ok(s.run_command_and_check_ok(&command).await?))
    }

    /// Moves a message to another folder (MOVE, or COPY and delete).
    ///
    /// # Errors
    /// When the server refuses.
    pub async fn move_to(&mut self, uid: u32, to: &str) -> Result<()> {
        with_session!(self, s => {
            if s.uid_mv(uid.to_string(), to).await.is_err() {
                s.uid_copy(uid.to_string(), to).await?;
                s.run_command_and_check_ok(&format!("UID STORE {uid} +FLAGS.SILENT (\\Deleted)")).await?;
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
        let _: Result<()> = with_session!(self, s => Ok(s.logout().await?));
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
    // IDLE is quiet on purpose until `timeout`; only silence past it is a stall.
    match connect_quiet(server, user, password, timeout + QUIET).await?.session {
        Sess::Tls(s) => idle(*s, timeout).await,
        Sess::Plain(s) => idle(s, timeout).await,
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

    #[test]
    fn an_unfinished_first_read_goes_on_from_where_it_stopped() {
        assert_eq!(new_mail_query(0, "01-Nov-2026", true), "SINCE 01-Nov-2026", "nothing read yet");
        assert_eq!(new_mail_query(0, "01-Nov-2026", false), "SINCE 01-Nov-2026", "a folder that was empty");
        assert_eq!(new_mail_query(40, "01-Nov-2026", true), "UID 41:* SINCE 01-Nov-2026", "the rest, still by day");
        assert_eq!(new_mail_query(40, "01-Nov-2026", false), "UID 41:*", "everything new after the first read");
    }

    /// A server on this PC for one session: signs in, has 3 messages in each
    /// folder but refuses to list or change them, refuses the folder `Locked`,
    /// and ends the session on `Gone`, saying `last_words` first.
    async fn ending_server(last_words: &'static str) -> Server {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let mut stream = BufReader::new(stream);
            stream.write_all(b"* OK ready\r\n").await.unwrap();
            let mut line = String::new();
            while stream.read_line(&mut line).await.unwrap() > 0 {
                let tag = line.split(' ').next().unwrap_or_default().to_owned();
                if line.contains("Gone") {
                    stream.write_all(last_words.as_bytes()).await.unwrap();
                    return;
                }
                if line.contains("SELECT") {
                    stream.write_all(b"* 3 EXISTS\r\n* OK [UIDVALIDITY 7] ok\r\n").await.unwrap();
                }
                let refused = ["Locked", "FETCH", "STORE"].iter().any(|c| line.contains(c));
                let said = if refused { "NO not this one" } else { "OK done" };
                stream.write_all(format!("{tag} {said}\r\n").as_bytes()).await.unwrap();
                line.clear();
            }
        });
        Server { host: "127.0.0.1".into(), port, tls: false }
    }

    #[tokio::test]
    async fn a_dropped_connection_is_lost_and_a_refusal_is_not() {
        for last_words in ["", "* BYE System Error\r\n"] {
            let server = ending_server(last_words).await;
            // The server takes any password, so each session gets a random one.
            let password = timestack_core::Id::generate().unwrap().to_string();
            let mut conn = connect(&server, "ana", &password).await.unwrap();
            assert_eq!(conn.select("INBOX").await.unwrap(), 7, "selected");
            assert!(conn.flags_from(1).await.is_err(), "refused flags are not an empty folder");
            assert!(conn.set_flags(&[1, 2], true, "\\Seen").await.is_err(), "a refused change is not a change made");
            assert!(conn.set_flags(&[], true, "\\Seen").await.is_ok(), "nothing to change, nothing sent");
            assert!(conn.select("Locked").await.is_err(), "the folder is refused");
            assert!(!conn.lost(), "a refusal leaves the connection as it was");
            assert!(conn.select("Gone").await.is_err(), "the session ends ({last_words:?})");
            assert!(conn.lost(), "the connection is lost ({last_words:?})");
            assert!(!conn.stalled(), "which is not a stall");
            assert!(conn.select("INBOX").await.is_err(), "not an empty folder after that ({last_words:?})");
            assert!(conn.new_uids(1, "01-Nov-2026", false).await.is_err(), "nor one without new mail ({last_words:?})");
        }
    }

    #[tokio::test]
    async fn a_silent_server_fails_the_read() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let (near, mut far) = tokio::io::duplex(64);
        let mut quiet = Quiet::new(near, Duration::from_millis(50));
        far.write_all(b"* OK\r\n").await.unwrap();
        let mut buf = [0u8; 6];
        quiet.read_exact(&mut buf).await.unwrap();
        assert_eq!(&buf, b"* OK\r\n", "data that arrives is read");
        // Time between calls does not count against the next read.
        tokio::time::sleep(Duration::from_millis(80)).await;
        far.write_all(b"x").await.unwrap();
        assert_eq!(quiet.read_u8().await.unwrap(), b'x', "the clock starts when a read waits");
        let e = quiet.read_u8().await.unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::TimedOut, "silence past the limit fails");
        assert_eq!(e.to_string(), STOPPED, "in plain words");
        assert!(quiet.stalled_flag().load(Ordering::Relaxed), "the stall is marked");
        far.write_all(b"late").await.unwrap();
        let again = tokio::time::timeout(Duration::from_millis(20), quiet.read_u8()).await;
        assert!(
            matches!(again, Ok(Err(ref e)) if e.kind() == io::ErrorKind::TimedOut),
            "a stalled connection fails at once after"
        );
        drop(far);
    }
}
