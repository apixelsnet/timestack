//! Sending through SMTP: implicit TLS (`smtps://`, port 465), STARTTLS that
//! must succeed (`smtp://`, port 587), or plain (`smtp+plain://`, only for a
//! mail bridge on this PC; see `timestack_core::net`).
//!
//! Feature doc: docs/features/15-mail-writing.md

use lettre::address::Envelope;
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Tokio1Executor};

use crate::{MailError, Result};

/// Where and how to send.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Server {
    /// Host name.
    pub host: String,
    /// Port.
    pub port: u16,
    /// `smtps`, `smtp` (STARTTLS) or `smtp+plain`.
    pub scheme: String,
}

impl Server {
    /// Reads `smtps://host:465`, `smtp://host:587`, `smtp+plain://host:3025`.
    ///
    /// # Errors
    /// When the address is not one of those forms, carries a user name or
    /// password, or asks for an unencrypted connection to another machine.
    pub fn parse(url: &str) -> Result<Self> {
        let (scheme, rest) = url
            .split_once("://")
            .ok_or_else(|| MailError::Format("the outgoing server is written like smtps://smtp.example.com:465".into()))?;
        let rest = rest.trim_end_matches('/');
        if rest.contains('@') {
            return Err(MailError::Format(crate::imap::NO_CREDENTIALS.into()));
        }
        let (host, port) = match rest.rsplit_once(':') {
            Some((h, p)) => (h.to_owned(), p.parse().map_err(|_| MailError::Format("bad port".into()))?),
            None => (rest.to_owned(), if scheme == "smtps" { 465 } else { 587 }),
        };
        if !matches!(scheme, "smtps" | "smtp" | "smtp+plain") {
            return Err(MailError::Format("the outgoing server starts with smtps:// or smtp://".into()));
        }
        if !timestack_core::net::is_bare_host(&host) {
            return Err(MailError::Format("the outgoing server is written like smtps://smtp.example.com:465".into()));
        }
        if scheme == "smtp+plain" && !timestack_core::net::plain_mail_allowed(&host, timestack_core::net::lan_tests()) {
            return Err(MailError::Format(
                "unencrypted connections are only for a mail bridge on this PC (127.0.0.1); use smtps:// for a server elsewhere"
                    .into(),
            ));
        }
        Ok(Self { host, port, scheme: scheme.to_owned() })
    }
}

/// Sends a raw message to `to` from `from`.
///
/// # Errors
/// When the server cannot be reached or refuses.
pub async fn send(server: &Server, user: &str, password: &str, from: &str, to: &[String], raw: &[u8]) -> Result<()> {
    let creds = Credentials::new(user.to_owned(), password.to_owned());
    let transport: AsyncSmtpTransport<Tokio1Executor> = match server.scheme.as_str() {
        "smtps" => AsyncSmtpTransport::<Tokio1Executor>::relay(&server.host)
            .map_err(|e| MailError::Smtp(e.to_string()))?
            .port(server.port)
            .credentials(creds)
            .build(),
        "smtp" => AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&server.host)
            .map_err(|e| MailError::Smtp(e.to_string()))?
            .port(server.port)
            .credentials(creds)
            .build(),
        _ => AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(server.host.clone())
            .port(server.port)
            .credentials(creds)
            .build(),
    };
    let parse = |a: &str| a.parse::<lettre::Address>().map_err(|e| MailError::Format(format!("{a}: {e}")));
    let recipients = to.iter().map(|a| parse(a)).collect::<Result<Vec<_>>>()?;
    let envelope = Envelope::new(Some(parse(from)?), recipients).map_err(|e| MailError::Smtp(e.to_string()))?;
    transport.send_raw(&envelope, raw).await.map_err(|e| MailError::Smtp(e.to_string()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_forms() {
        assert_eq!(Server::parse("smtps://smtp.example.com").unwrap().port, 465, "default TLS port");
        assert_eq!(Server::parse("smtp://smtp.example.com:2587").unwrap().port, 2587, "explicit port");
        assert!(Server::parse("ftp://x").is_err(), "other schemes refused");
        assert!(Server::parse("smtp+plain://127.0.0.1:3025").is_ok(), "a bridge on this PC");
        assert!(Server::parse("smtp+plain://smtp.example.com:25").is_err(), "plain to another machine refused");
        assert!(Server::parse("smtps://ana:secret@smtp.example.com").is_err(), "credentials in the address refused");
    }
}
