//! Reading mail kept by other apps: mbox files (Thunderbird's Local Folders,
//! exports) split into messages, and Thunderbird's account settings
//! (`prefs.js`) turned into IMAP and SMTP addresses to add.
//!
//! Feature doc: docs/features/29-storage-backup-and-import.md

use std::collections::HashMap;

/// Splits an mbox file into raw messages. A message starts at a line
/// beginning `From ` at the start of the file or after a blank line;
/// `>From ` lines inside are turned back into `From `.
#[must_use]
pub fn split_mbox(data: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut cur: Option<Vec<u8>> = None;
    let mut prev_blank = true;
    for line in data.split_inclusive(|b| *b == b'\n') {
        if prev_blank && line.starts_with(b"From ") {
            if let Some(mut m) = cur.take() {
                trim_end(&mut m);
                out.push(m);
            }
            cur = Some(Vec::new());
            prev_blank = false;
            continue;
        }
        let body = cur.get_or_insert_with(Vec::new);
        let unquoted =
            line.strip_prefix(b">").filter(|l| l.iter().position(|b| *b != b'>').is_some_and(|i| l[i..].starts_with(b"From ")));
        body.extend_from_slice(unquoted.unwrap_or(line));
        prev_blank = line == b"\n" || line == b"\r\n";
    }
    if let Some(mut m) = cur {
        trim_end(&mut m);
        out.push(m);
    }
    out.retain(|m| !m.iter().all(u8::is_ascii_whitespace));
    out
}

fn trim_end(m: &mut Vec<u8>) {
    while m.last().is_some_and(u8::is_ascii_whitespace) {
        m.pop();
    }
    m.extend_from_slice(b"\r\n");
}

/// An IMAP account found in Thunderbird's settings.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct TbAccount {
    /// The account's name in Thunderbird.
    pub name: String,
    /// The email address.
    pub address: String,
    /// `imaps://host:port` (or `imap://` for STARTTLS).
    pub imap: String,
    /// `smtps://host:port` (or `smtp://` for STARTTLS), when known.
    pub smtp: String,
}

/// Reads `user_pref("key", value);` lines.
fn prefs(text: &str) -> HashMap<String, String> {
    text.lines()
        .filter_map(|l| {
            let inner = l.trim().strip_prefix("user_pref(")?.strip_suffix(");")?;
            let (k, v) = inner.split_once(',')?;
            Some((k.trim().trim_matches('"').to_owned(), v.trim().trim_matches('"').to_owned()))
        })
        .collect()
}

/// The IMAP accounts in a Thunderbird profile's `prefs.js`.
#[must_use]
pub fn thunderbird_accounts(prefs_js: &str) -> Vec<TbAccount> {
    let p = prefs(prefs_js);
    let get = |k: String| p.get(&k).cloned().unwrap_or_default();
    let list = get("mail.accountmanager.accounts".to_owned());
    let mut out = Vec::new();
    for acct in list.split(',').map(str::trim).filter(|a| !a.is_empty()) {
        let server = get(format!("mail.account.{acct}.server"));
        if get(format!("mail.server.{server}.type")) != "imap" {
            continue;
        }
        let host = get(format!("mail.server.{server}.hostname"));
        let port = get(format!("mail.server.{server}.port"));
        // socketType 3 is SSL/TLS; 2 is STARTTLS.
        let tls = get(format!("mail.server.{server}.socketType")) != "2";
        let identity = get(format!("mail.account.{acct}.identities")).split(',').next().unwrap_or_default().trim().to_owned();
        let address = get(format!("mail.identity.{identity}.useremail"));
        let smtp_id = get(format!("mail.identity.{identity}.smtpServer"));
        let smtp_host = get(format!("mail.smtpserver.{smtp_id}.hostname"));
        let smtp_port = get(format!("mail.smtpserver.{smtp_id}.port"));
        let smtp_tls = get(format!("mail.smtpserver.{smtp_id}.try_ssl")) != "2";
        if host.is_empty() {
            continue;
        }
        let imap = format!(
            "{}://{host}:{}",
            if tls { "imaps" } else { "imap" },
            if port.is_empty() { if tls { "993" } else { "143" } } else { &port }
        );
        let smtp = if smtp_host.is_empty() {
            String::new()
        } else {
            let sp = if smtp_port.is_empty() || smtp_port == "0" { if smtp_tls { "465" } else { "587" } } else { &smtp_port };
            format!("{}://{smtp_host}:{sp}", if smtp_tls { "smtps" } else { "smtp" })
        };
        let name = get(format!("mail.server.{server}.name"));
        out.push(TbAccount { name: if name.is_empty() { address.clone() } else { name }, address, imap, smtp });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mbox_splits_and_unquotes() {
        let mbox = b"From a@example.com Tue Nov 24 10:00:00 2026\nSubject: One\n\nHello\n>From the start\n\nFrom b@example.com Tue Nov 24 11:00:00 2026\nSubject: Two\n\nText first,\nFrom here on, a sentence.\n";
        let msgs = split_mbox(mbox);
        assert_eq!(
            msgs.len(),
            2,
            "two messages, not three: {:?}",
            msgs.iter().map(|m| String::from_utf8_lossy(m).into_owned()).collect::<Vec<_>>()
        );
        let one = String::from_utf8_lossy(&msgs[0]);
        assert!(one.starts_with("Subject: One") && one.contains("\nFrom the start"), "unquoted: {one}");
        assert!(String::from_utf8_lossy(&msgs[1]).contains("From here on"), "a From line after text stays");
        assert!(split_mbox(b"").is_empty(), "empty");
    }

    #[test]
    fn thunderbird_imap_accounts() {
        let prefs = r#"
user_pref("mail.accountmanager.accounts", "account1,account2,account3");
user_pref("mail.account.account1.server", "server1");
user_pref("mail.account.account1.identities", "id1");
user_pref("mail.account.account2.server", "server2");
user_pref("mail.account.account3.server", "server3");
user_pref("mail.account.account3.identities", "id3");
user_pref("mail.server.server1.type", "imap");
user_pref("mail.server.server1.hostname", "imap.fastmail.com");
user_pref("mail.server.server1.port", 993);
user_pref("mail.server.server1.socketType", 3);
user_pref("mail.server.server1.name", "Fastmail");
user_pref("mail.server.server2.type", "none");
user_pref("mail.server.server3.type", "imap");
user_pref("mail.server.server3.hostname", "mail.example.org");
user_pref("mail.server.server3.socketType", 2);
user_pref("mail.identity.id1.useremail", "ana@fastmail.example");
user_pref("mail.identity.id1.smtpServer", "smtp1");
user_pref("mail.smtpserver.smtp1.hostname", "smtp.fastmail.com");
user_pref("mail.smtpserver.smtp1.port", 465);
user_pref("mail.identity.id3.useremail", "ana@example.org");
"#;
        let a = thunderbird_accounts(prefs);
        assert_eq!(a.len(), 2, "Local Folders is not an IMAP account");
        assert_eq!(
            a[0],
            TbAccount {
                name: "Fastmail".into(),
                address: "ana@fastmail.example".into(),
                imap: "imaps://imap.fastmail.com:993".into(),
                smtp: "smtps://smtp.fastmail.com:465".into()
            },
            "TLS account"
        );
        assert_eq!(
            (a[1].imap.as_str(), a[1].smtp.as_str(), a[1].name.as_str()),
            ("imap://mail.example.org:143", "", "ana@example.org"),
            "STARTTLS, no SMTP"
        );
    }
}
