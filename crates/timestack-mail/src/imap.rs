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
use async_imap::imap_proto::rfc4315::UidSetMember;
use async_imap::imap_proto::{AttributeValue, Capability, MailboxDatum, Response, ResponseCode, Status};
use async_imap::types::NameAttribute;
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

/// Said when an email is no longer in the folder TimeStack has it in.
const NOT_THERE: &str = "This email is no longer where TimeStack last saw it. Use Refresh in Mail, then try again.";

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
    /// What separates a folder from the one it is in, such as `/` or `.`.
    pub sep: Option<char>,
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
    /// The server says which UID a moved message got (UIDPLUS, RFC 4315).
    says_uid: bool,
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
    Ok(Conn { session, stalled, lost: false, exists: 0, says_uid: false })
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

/// Runs a command, hands each answer to `each`, and checks how the server
/// ended it. async-imap's own fetch and search leave that out, so a refusal
/// looked like an answer with nothing in it.
async fn run<T, F>(s: &mut Session<T>, command: &str, mut each: F) -> Result<()>
where
    T: AsyncRead + AsyncWrite + Unpin + Debug + Send,
    F: FnMut(&Response<'_>) + Send,
{
    let id = s.run_command(command).await?;
    while let Some(data) = s.read_response().await? {
        let answer = data.parsed();
        each(answer);
        if let Response::Done { tag, status, outcome } = answer
            && *tag == id
        {
            return match status {
                Status::Ok => Ok(()),
                _ => Err(MailError::Imap(outcome.information.as_deref().unwrap_or("it refused the request").to_owned())),
            };
        }
    }
    Err(MailError::Io(ended()))
}

fn fetched(attrs: &[AttributeValue<'_>]) -> Option<Fetched> {
    let mut uid = None;
    let mut f = Fetched { uid: 0, seen: false, flagged: false, raw: None };
    for a in attrs {
        match a {
            AttributeValue::Uid(u) => uid = Some(*u),
            AttributeValue::Flags(flags) => {
                f.seen = flags.iter().any(|x| x.eq_ignore_ascii_case("\\Seen"));
                f.flagged = flags.iter().any(|x| x.eq_ignore_ascii_case("\\Flagged"));
            }
            AttributeValue::BodySection { section: None, data: Some(raw), .. } | AttributeValue::Rfc822(Some(raw)) => {
                f.raw = Some(raw.to_vec());
            }
            _ => {}
        }
    }
    Some(Fetched { uid: uid?, ..f })
}

/// The UID one moved or copied message got, from the server's COPYUID.
fn copied_to(answer: &Response<'_>) -> Option<u32> {
    let (Response::Done { outcome, .. } | Response::Data { outcome, .. }) = answer else { return None };
    match &outcome.code {
        Some(ResponseCode::CopyUid(_, _, to)) => match to.as_slice() {
            [UidSetMember::Uid(uid)] => Some(*uid),
            [UidSetMember::UidRange(r)] if r.start() == r.end() => Some(*r.start()),
            _ => None,
        },
        _ => None,
    }
}

/// A folder that only shows emails of other folders, such as Gmail's Starred
/// and Important: its emails are read where they are.
fn is_view(a: &NameAttribute<'_>) -> bool {
    match a {
        NameAttribute::Flagged => true,
        NameAttribute::Extension(e) => e.eq_ignore_ascii_case(r"\Important"),
        _ => false,
    }
}

/// A folder's name as people read it: IMAP sends names other than ASCII in
/// modified UTF-7 (RFC 3501 5.1.3), such as `Entw&APw-rfe` for Entwürfe.
#[must_use]
pub fn decode_name(raw: &str) -> String {
    let mut out = String::new();
    let mut rest = raw;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let Some(end) = after.find('-') else {
            out.push_str(&rest[at..]);
            return out;
        };
        let run = &after[..end];
        if run.is_empty() {
            out.push('&');
        } else {
            let units: Option<Vec<u16>> = crate::b64::decode(&run.replace(',', "/"))
                .filter(|b| b.len() % 2 == 0)
                .map(|b| b.chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect());
            match units.and_then(|u| String::from_utf16(&u).ok()) {
                Some(s) => out.push_str(&s),
                None => {
                    out.push('&');
                    out.push_str(run);
                    out.push('-');
                }
            }
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

/// A folder's name as IMAP sends it: the opposite of [`decode_name`].
#[must_use]
pub fn encode_name(name: &str) -> String {
    let mut out = String::new();
    let mut wide: Vec<u16> = Vec::new();
    let flush = |wide: &mut Vec<u16>, out: &mut String| {
        if !wide.is_empty() {
            let bytes: Vec<u8> = wide.iter().flat_map(|u| u.to_be_bytes()).collect();
            out.push('&');
            out.push_str(&crate::b64::encode(&bytes).trim_end_matches('=').replace('/', ","));
            out.push('-');
            wide.clear();
        }
    };
    for c in name.chars() {
        if (' '..='~').contains(&c) {
            flush(&mut wide, &mut out);
            if c == '&' {
                out.push_str("&-");
            } else {
                out.push(c);
            }
        } else {
            wide.extend(c.encode_utf16(&mut [0; 2]).iter());
        }
    }
    flush(&mut wide, &mut out);
    out
}

/// A folder's name as a quoted string (RFC 3501 4.3). One with a line break
/// is refused: the rest of it would be sent as another command.
fn quoted(name: &str) -> Result<String> {
    if name.contains(['\r', '\n', '\0']) {
        return Err(MailError::Format("the folder's name has a line break".into()));
    }
    Ok(format!("\"{}\"", name.replace('\\', "\\\\").replace('"', "\\\"")))
}

/// The search for a Message-ID. The sender of an email chooses it, so one
/// that could end the quoted string or the command is not searched for.
fn message_id_query(message_id: &str) -> Option<String> {
    let safe = |c: char| c.is_ascii_graphic() && !matches!(c, '"' | '\\');
    (!message_id.is_empty() && message_id.len() <= 500 && message_id.chars().all(safe))
        .then(|| format!("HEADER Message-ID \"{message_id}\" UNDELETED"))
}

fn uid_set(uids: &[u32]) -> String {
    uids.iter().map(u32::to_string).collect::<Vec<_>>().join(",")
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
    /// When the server refuses, or lists none: every account has an INBOX,
    /// and async-imap answers a refusal with nothing.
    pub async fn folders(&mut self) -> Result<Vec<Folder>> {
        with_session!(self, s => {
            let names: Vec<_> = s.list(Some(""), Some("*")).await?.try_collect().await?;
            if names.is_empty() {
                return Err(MailError::Imap("it did not list the mailbox's folders".into()));
            }
            Ok(names
                .iter()
                .filter(|n| !n.attributes().iter().any(|a| matches!(a, NameAttribute::NoSelect) || is_view(a)))
                .map(|n| Folder {
                    path: n.name().to_owned(),
                    role: role(n.name(), n.attributes()),
                    sep: n.delimiter().and_then(|d| d.chars().next()),
                })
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

    /// UIDs in the selected folder that match a search, in order.
    async fn search(&mut self, query: &str) -> Result<Vec<u32>> {
        let command = format!("UID SEARCH {query}");
        let mut uids = Vec::new();
        let found = with_session!(self, s => run(s, &command, |answer| {
            if let Response::MailboxData(MailboxDatum::Search(some)) = answer {
                uids.extend(some);
            }
        }).await);
        match found {
            // Some servers refuse a search in a folder that has no messages.
            Err(MailError::Imap(_)) if self.exists == 0 => return Ok(Vec::new()),
            other => other?,
        }
        uids.sort_unstable();
        uids.dedup();
        Ok(uids)
    }

    /// UIDs after `last`, in order. Only those since `since` (such as
    /// `01-Nov-2026`) when `last` is 0, and while the folder is still being
    /// read for the first time (`filling`).
    ///
    /// # Errors
    /// When the server refuses.
    pub async fn new_uids(&mut self, last: u32, since: &str, filling: bool) -> Result<Vec<u32>> {
        let mut uids = self.search(&new_mail_query(last, since, filling)).await?;
        uids.retain(|u| *u > last);
        Ok(uids)
    }

    /// UIDs of every message since a day. Those marked as deleted are left
    /// out: some servers keep them in the folder until it is cleaned up.
    ///
    /// # Errors
    /// When the server refuses.
    pub async fn uids_since(&mut self, since: &str) -> Result<Vec<u32>> {
        self.search(&format!("SINCE {since} UNDELETED")).await
    }

    /// Whether the server is Gmail's. There, the folder with all mail also
    /// holds what is in the inbox and in Sent.
    ///
    /// # Errors
    /// When the server refuses.
    pub async fn is_gmail(&mut self) -> Result<bool> {
        let mut gmail = false;
        with_session!(self, s => run(s, "CAPABILITY", |answer| {
            if let Response::Capabilities(all) = answer {
                gmail |= all.iter().any(|c| matches!(c, Capability::Atom(a) if a.eq_ignore_ascii_case("X-GM-EXT-1")));
            }
        }).await)?;
        Ok(gmail)
    }

    /// As [`Conn::uids_since`], in Gmail's folder with all mail: only messages
    /// that are not in the inbox, Sent or Drafts too.
    ///
    /// # Errors
    /// When the server refuses.
    pub async fn gmail_archived_since(&mut self, since: &str) -> Result<Vec<u32>> {
        self.search(&format!("SINCE {since} UNDELETED X-GM-RAW \"-in:inbox -in:sent -in:drafts\"")).await
    }

    /// Which of these messages are still in the folder, and not marked as deleted.
    ///
    /// # Errors
    /// When the server refuses.
    pub async fn still_there(&mut self, uids: &[u32]) -> Result<Vec<u32>> {
        let mut there = Vec::new();
        for some in uids.chunks(BATCH) {
            there.extend(self.search(&format!("UID {} UNDELETED", uid_set(some))).await?);
        }
        Ok(there)
    }

    /// The newest message with this Message-ID in another folder, which
    /// becomes the selected one. `None` when there is none, or when the
    /// Message-ID is not one to search for.
    ///
    /// # Errors
    /// When the server refuses.
    pub async fn find(&mut self, path: &str, message_id: &str) -> Result<Option<u32>> {
        let Some(query) = message_id_query(message_id) else { return Ok(None) };
        self.select(path).await?;
        Ok(self.search(&query).await?.last().copied())
    }

    /// Messages by UID, with their flags and raw form. A server can leave
    /// some out, or send them without their raw form.
    ///
    /// # Errors
    /// When the server refuses, even if only for one of them.
    pub async fn fetch(&mut self, uids: &[u32]) -> Result<Vec<Fetched>> {
        if uids.is_empty() {
            return Ok(Vec::new());
        }
        self.fetch_all(&format!("UID FETCH {} (UID FLAGS BODY.PEEK[])", uid_set(uids))).await
    }

    async fn fetch_all(&mut self, command: &str) -> Result<Vec<Fetched>> {
        let mut all = Vec::new();
        with_session!(self, s => run(s, command, |answer| {
            if let Response::Fetch(_, attrs) = answer {
                all.extend(fetched(attrs));
            }
        }).await)?;
        Ok(all)
    }

    /// Flags of every message from `from` on, to notice changes and removals.
    ///
    /// # Errors
    /// When the server refuses, or lists nothing in a folder that has messages:
    /// the range always takes in the last one (RFC 3501 6.4.8), and nothing
    /// would read as all of them removed.
    pub async fn flags_from(&mut self, from: u32) -> Result<Vec<Fetched>> {
        let all = match self.fetch_all(&format!("UID FETCH {}:* (UID FLAGS)", from.max(1))).await {
            // Some servers refuse this in a folder that has no messages.
            Err(MailError::Imap(_)) if self.exists == 0 => Vec::new(),
            other => other?,
        };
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
        let set = uid_set(uids);
        let command = format!("UID STORE {set} {}FLAGS.SILENT ({flag})", if add { "+" } else { "-" });
        with_session!(self, s => Ok(s.run_command_and_check_ok(&command).await?))
    }

    /// Moves a message of the selected folder to another one (MOVE, or COPY
    /// and delete). Returns its UID there, when the server says it.
    ///
    /// # Errors
    /// When the server refuses, or the message is not in the folder: a
    /// server answers OK to moving one that is not there (RFC 3501 6.4.8).
    pub async fn move_to(&mut self, uid: u32, to: &str) -> Result<Option<u32>> {
        let to = quoted(to)?;
        let not_there = || MailError::Format(NOT_THERE.into());
        // A server that says the new UID says none when nothing was moved, so it is not asked first.
        if !self.says_uid && self.search(&format!("UID {uid}")).await?.is_empty() {
            return Err(not_there());
        }
        let mut new = None;
        match self.run_move(&format!("UID MOVE {uid} {to}"), &mut new).await {
            Err(MailError::Imap(_)) => {
                self.run_move(&format!("UID COPY {uid} {to}"), &mut new).await?;
                if self.says_uid && new.is_none() {
                    return Err(not_there());
                }
                self.set_flags(&[uid], true, "\\Deleted").await?;
                // Without UIDPLUS the message stays, marked as deleted.
                match self.run_move(&format!("UID EXPUNGE {uid}"), &mut None).await {
                    Err(MailError::Imap(_)) => {}
                    other => other?,
                }
            }
            other => other?,
        }
        if self.says_uid && new.is_none() { Err(not_there()) } else { Ok(new) }
    }

    /// Runs a command that moves one message, and keeps the UID it got.
    async fn run_move(&mut self, command: &str, new: &mut Option<u32>) -> Result<()> {
        with_session!(self, s => run(s, command, |answer| *new = copied_to(answer).or(*new)).await)?;
        self.says_uid |= new.is_some();
        Ok(())
    }

    /// Makes a folder. `path` is as IMAP sends it ([`encode_name`]).
    ///
    /// # Errors
    /// When the server refuses, such as for a name already used.
    pub async fn create(&mut self, path: &str) -> Result<()> {
        let command = format!("CREATE {}", quoted(path)?);
        with_session!(self, s => run(s, &command, |_| {}).await)
    }

    /// Renames a folder, with the folders in it.
    ///
    /// # Errors
    /// When the server refuses.
    pub async fn rename(&mut self, from: &str, to: &str) -> Result<()> {
        let command = format!("RENAME {} {}", quoted(from)?, quoted(to)?);
        with_session!(self, s => run(s, &command, |_| {}).await)
    }

    /// Deletes a folder and the emails in it.
    ///
    /// # Errors
    /// When the server refuses, such as for a folder with folders in it.
    pub async fn delete(&mut self, path: &str) -> Result<()> {
        let command = format!("DELETE {}", quoted(path)?);
        with_session!(self, s => run(s, &command, |_| {}).await)
    }

    /// Adds a raw message to a folder (a sent copy, a draft).
    ///
    /// # Errors
    /// When the server refuses.
    pub async fn append(&mut self, folder: &str, raw: &[u8], seen: bool) -> Result<()> {
        with_session!(self, s => Ok(s.append(folder, if seen { Some("(\\Seen)") } else { None }, None, raw).await?))
    }

    /// Puts a draft in the Drafts folder `folder`, in place of its earlier
    /// copies: those with the same Message-ID. The new copy is added first, so
    /// a draft is never missing from the server between the two.
    ///
    /// # Errors
    /// When the server refuses.
    pub async fn save_draft(&mut self, folder: &str, raw: &[u8], message_id: &str) -> Result<()> {
        with_session!(self, s => Ok(s.append(folder, Some("(\\Seen \\Draft)"), None, raw).await?))?;
        let Some(query) = message_id_query(message_id) else { return Ok(()) };
        self.select(folder).await?;
        let mut copies = self.search(&query).await?;
        // The newest has the highest UID.
        copies.pop();
        self.remove(&copies).await
    }

    /// Deletes the copies of a draft (by its Message-ID) from the folder
    /// `folder`. Returns how many there were.
    ///
    /// # Errors
    /// When the server refuses.
    pub async fn remove_draft(&mut self, folder: &str, message_id: &str) -> Result<usize> {
        let Some(query) = message_id_query(message_id) else { return Ok(0) };
        self.select(folder).await?;
        let copies = self.search(&query).await?;
        self.remove(&copies).await?;
        Ok(copies.len())
    }

    /// Deletes messages of the selected folder: only these, where the server
    /// knows UID EXPUNGE (UIDPLUS); else they stay marked as deleted, which
    /// most apps hide, rather than removing others marked so elsewhere.
    async fn remove(&mut self, uids: &[u32]) -> Result<()> {
        if uids.is_empty() {
            return Ok(());
        }
        self.set_flags(uids, true, "\\Deleted").await?;
        match self.run_move(&format!("UID EXPUNGE {}", uid_set(uids)), &mut None).await {
            Err(MailError::Imap(_)) => Ok(()),
            other => other,
        }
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
    fn folder_names_in_modified_utf7() {
        for (raw, name) in [
            ("Entw&APw-rfe", "Entwürfe"),
            ("&ZeVnLIqe-", "日本語"),
            ("Tom &- Jerry", "Tom & Jerry"),
            ("Projects/2026", "Projects/2026"),
            ("&2D3eAA-", "😀"),
        ] {
            assert_eq!(decode_name(raw), name, "decoded {raw}");
            assert_eq!(encode_name(name), raw, "encoded {name}");
        }
        assert_eq!(decode_name("Broken &abc"), "Broken &abc", "an unended run stays as sent");
        assert!(is_view(&NameAttribute::Flagged), "Gmail's Starred");
        assert!(is_view(&NameAttribute::Extension(r"\Important".into())), "Gmail's Important");
        assert!(!is_view(&NameAttribute::Archive), "a folder of its own");
    }

    #[test]
    fn an_unfinished_first_read_goes_on_from_where_it_stopped() {
        assert_eq!(new_mail_query(0, "01-Nov-2026", true), "SINCE 01-Nov-2026", "nothing read yet");
        assert_eq!(new_mail_query(0, "01-Nov-2026", false), "SINCE 01-Nov-2026", "a folder that was empty");
        assert_eq!(new_mail_query(40, "01-Nov-2026", true), "UID 41:* SINCE 01-Nov-2026", "the rest, still by day");
        assert_eq!(new_mail_query(40, "01-Nov-2026", false), "UID 41:*", "everything new after the first read");
    }

    #[test]
    fn names_and_message_ids_cannot_add_a_command() {
        assert_eq!(quoted(r#"Old "mail" \ 2026"#).unwrap(), r#""Old \"mail\" \\ 2026""#, "quotes and backslashes");
        assert!(quoted("a\r\nA1 DELETE INBOX").is_err(), "a line break is refused");
        let query = message_id_query("a.b+c@example.com").unwrap();
        assert_eq!(query, r#"HEADER Message-ID "a.b+c@example.com" UNDELETED"#, "an ordinary one");
        let long = "a".repeat(501);
        for bad in ["", "a\" UNSEEN", "a\\", "a b", "a\r\nA1 DELETE INBOX", "caf\u{e9}@x", long.as_str()] {
            assert_eq!(message_id_query(bad), None, "{bad:?} is not searched for");
        }
    }

    /// A session with a server on this PC that has 3 messages in each folder.
    /// `answer` gives what it says to a command before its tagged answer, and
    /// that answer without its tag.
    async fn scripted(answer: impl Fn(&str) -> (String, &'static str) + Send + 'static) -> Conn {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let mut stream = BufReader::new(stream);
            stream.write_all(b"* OK ready\r\n").await.unwrap();
            let mut line = String::new();
            while stream.read_line(&mut line).await.unwrap_or(0) > 0 {
                let (tag, command) = line.trim_end().split_once(' ').unwrap();
                let (first, last) = if command.starts_with("SELECT") {
                    ("* 3 EXISTS\r\n* OK [UIDVALIDITY 7] ok\r\n".to_owned(), "OK done")
                } else {
                    answer(command)
                };
                stream.write_all(format!("{first}{tag} {last}\r\n").as_bytes()).await.unwrap();
                line.clear();
            }
        });
        // The server takes any password, so each session gets a random one.
        let password = timestack_core::Id::generate().unwrap().to_string();
        let mut conn = connect(&Server { host: "127.0.0.1".into(), port, tls: false }, "ana", &password).await.unwrap();
        conn.select("INBOX").await.unwrap();
        conn
    }

    #[tokio::test]
    async fn emails_come_with_flags_and_a_partial_refusal_is_an_error() {
        let mut conn = scripted(|command| {
            let one = "* 1 FETCH (UID 1 FLAGS (\\Seen \\Flagged) BODY[] {2}\r\nHi)\r\n";
            match command {
                c if c.starts_with("UID FETCH 1,2 ") => (one.to_owned(), "NO some could not be read"),
                c if c.starts_with("UID FETCH 1 ") => (one.to_owned(), "OK done"),
                c if c.starts_with("UID FETCH 2 ") => ("* 2 FETCH (UID 2 FLAGS () BODY[] NIL)\r\n".to_owned(), "OK done"),
                "UID SEARCH UID 1,2 UNDELETED" => ("* SEARCH 2\r\n".to_owned(), "OK done"),
                _ => (String::new(), "OK done"),
            }
        })
        .await;
        let e = conn.fetch(&[1, 2]).await.unwrap_err().to_string();
        assert!(e.contains("some could not be read"), "the server's reason: {e}");
        assert!(!conn.lost(), "the connection goes on");
        let one = Fetched { uid: 1, seen: true, flagged: true, raw: Some(b"Hi".to_vec()) };
        assert_eq!(conn.fetch(&[1]).await.unwrap(), [one], "the email alone");
        let bare = Fetched { uid: 2, seen: false, flagged: false, raw: None };
        assert_eq!(conn.fetch(&[2]).await.unwrap(), [bare], "an email sent without its raw form");
        assert_eq!(conn.still_there(&[1, 2]).await.unwrap(), [2], "those not deleted");
    }

    #[tokio::test]
    async fn gmail_is_known_by_its_extension_and_its_archive_leaves_out_other_folders() {
        let mut conn = scripted(|command| match command {
            "CAPABILITY" => ("* CAPABILITY IMAP4rev1 IDLE X-GM-EXT-1\r\n".to_owned(), "OK done"),
            r#"UID SEARCH SINCE 01-Jan-1970 UNDELETED X-GM-RAW "-in:inbox -in:sent -in:drafts""# => {
                ("* SEARCH 9 4\r\n".to_owned(), "OK done")
            }
            _ => (String::new(), "OK done"),
        })
        .await;
        assert!(conn.is_gmail().await.unwrap(), "says so");
        assert_eq!(conn.gmail_archived_since("01-Jan-1970").await.unwrap(), [4, 9], "only archived email, in order");
        let mut other = scripted(|command| match command {
            "CAPABILITY" => ("* CAPABILITY IMAP4rev1 IDLE\r\n".to_owned(), "OK done"),
            _ => (String::new(), "OK done"),
        })
        .await;
        assert!(!other.is_gmail().await.unwrap(), "another server");
    }

    #[tokio::test]
    async fn a_move_says_where_the_email_went_or_that_it_was_not_there() {
        // Says the new UID in an answer of its own (RFC 6851), as most servers do.
        let mut conn = scripted(|command| match command {
            "UID SEARCH UID 5" => ("* SEARCH 5\r\n".to_owned(), "OK done"),
            r#"UID MOVE 5 "Archive""# => ("* OK [COPYUID 7 5 90] moved\r\n* 1 EXPUNGE\r\n".to_owned(), "OK done"),
            _ => (String::new(), "OK done"),
        })
        .await;
        assert!(conn.move_to(6, "Archive").await.is_err(), "not in the folder, before the server has said a UID");
        assert_eq!(conn.move_to(5, "Archive").await.unwrap(), Some(90), "its UID in the other folder");
        assert!(conn.move_to(6, "Archive").await.is_err(), "not in the folder, after it");

        // Knows neither MOVE nor UIDPLUS: the email is found by its Message-ID.
        let mut conn = scripted(|command| match command {
            "UID SEARCH UID 5" => ("* SEARCH 5\r\n".to_owned(), "OK done"),
            c if c.starts_with("UID MOVE") || c.starts_with("UID EXPUNGE") => (String::new(), "BAD unknown command"),
            r#"UID SEARCH HEADER Message-ID "a@x" UNDELETED"# => ("* SEARCH 12 90\r\n".to_owned(), "OK done"),
            _ => (String::new(), "OK done"),
        })
        .await;
        assert_eq!(conn.move_to(5, "Archive").await.unwrap(), None, "moved, without saying where");
        assert!(conn.move_to(6, "Archive").await.is_err(), "not in the folder");
        assert_eq!(conn.find("Archive", "a@x").await.unwrap(), Some(90), "the newest with its Message-ID");
        assert_eq!(conn.find("Archive", "a\" x").await.unwrap(), None, "not searched for");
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
                let refused = ["Locked", "LIST", "FETCH", "SEARCH", "STORE"].iter().any(|c| line.contains(c));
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
            assert!(conn.folders().await.is_err(), "a refused list is not a mailbox without folders");
            assert!(conn.flags_from(1).await.is_err(), "refused flags are not an empty folder");
            assert!(conn.fetch(&[1, 2]).await.is_err(), "refused emails are not emails that are gone");
            assert!(conn.new_uids(1, "01-Nov-2026", false).await.is_err(), "a refused search is not one without new mail");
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

    /// Drafts saved again and removed on a real IMAP server. Runs only with a
    /// test server (GreenMail, sign-in off) in `TIMESTACK_TEST_IMAP`, such as
    /// `imap+plain://127.0.0.1:3143`: `cargo test -p timestack-mail -- --ignored`.
    #[tokio::test]
    #[ignore = "needs a test IMAP server in TIMESTACK_TEST_IMAP"]
    async fn a_draft_saved_again_keeps_one_copy_on_a_test_server() {
        let Ok(url) = std::env::var("TIMESTACK_TEST_IMAP") else { return };
        let server = Server::parse(&url).unwrap();
        let user = format!("drafts-{}@e2e.test", std::process::id());
        // GreenMail with sign-in off takes any password: the address stands in for one.
        let mut c = connect(&server, &user, &user).await.unwrap();
        let _ = c.create("Drafts").await;
        let mid = format!("d{}@e2e.test", std::process::id());
        let raw =
            |body: &str| format!("From: {user}\r\nTo: b@e2e.test\r\nSubject: Plan\r\nMessage-ID: <{mid}>\r\n\r\n{body}\r\n");
        c.save_draft("Drafts", raw("first").as_bytes(), &mid).await.unwrap();
        c.save_draft("Drafts", raw("second").as_bytes(), &mid).await.unwrap();
        c.select("Drafts").await.unwrap();
        let left = c.search(&message_id_query(&mid).unwrap()).await.unwrap();
        assert_eq!(left.len(), 1, "one copy");
        let kept = c.fetch(&left).await.unwrap();
        let text = String::from_utf8_lossy(kept[0].raw.as_deref().unwrap_or_default()).to_string();
        assert!(text.contains("second"), "the newest: {text}");
        assert!(kept[0].seen, "read, as a draft");
        assert_eq!(c.remove_draft("Drafts", &mid).await.unwrap(), 1, "removed");
        assert_eq!(c.remove_draft("Drafts", &mid).await.unwrap(), 0, "nothing left");
        c.logout().await;
    }
}
