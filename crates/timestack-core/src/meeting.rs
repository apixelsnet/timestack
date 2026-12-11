//! Online meeting links: which links join a call, and finding one in an
//! event's place or notes.
//!
//! Feature doc: docs/features/41-meeting-links-and-travel.md

/// Hosts of call services whose links are offered as Join. A link counts
/// when its host is one of these or ends with `.` and one of these.
pub const HOSTS: [&str; 14] = [
    "teams.microsoft.com",
    "teams.cloud.microsoft",
    "teams.microsoft.us",
    "teams.live.com",
    "zoom.us",
    "zoomgov.com",
    "meet.google.com",
    "webex.com",
    "meet.jit.si",
    "whereby.com",
    "gotomeeting.com",
    "meet.goto.com",
    "chime.aws",
    "bluejeans.com",
];

/// The longest link kept.
pub const MAX_LINK: usize = 2048;

/// The host of an `https://` link, lower case, without user info or port;
/// `None` for anything else.
#[must_use]
pub fn host_of(link: &str) -> Option<String> {
    let rest = link.strip_prefix("https://")?;
    let auth = rest.split(['/', '?', '#']).next()?;
    // Links that carry a user name (`https://zoom.us@evil.example`) are not trusted.
    if auth.contains('@') || auth.contains('\\') {
        return None;
    }
    let host = match auth.rsplit_once(':') {
        Some((h, port)) if port.bytes().all(|b| b.is_ascii_digit()) => h,
        _ => auth,
    };
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    (!host.is_empty() && host.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')).then_some(host)
}

fn is_host(host: &str, known: &str) -> bool {
    host == known || host.strip_suffix(known).is_some_and(|rest| rest.ends_with('.'))
}

/// Whether a link joins a known call service.
#[must_use]
pub fn is_call(link: &str) -> bool {
    host_of(link).is_some_and(|h| HOSTS.iter().any(|known| is_host(&h, known)))
}

/// The link when it is one to keep as an event's meeting link: one https
/// link, no spaces or control characters. Any https host is allowed, as
/// people paste links of services not listed in [`HOSTS`].
#[must_use]
pub fn checked(link: &str) -> Option<String> {
    let l = link.trim();
    (l.len() <= MAX_LINK && host_of(l).is_some() && !l.chars().any(|c| c.is_whitespace() || c.is_control() || c == '"'))
        .then(|| l.to_owned())
}

/// The first call link in a text, such as an event's place or notes. A link
/// wrapped by Outlook's Safe Links or Google's redirect is unwrapped, and a
/// call link written without `https://` (`meet.google.com/abc-defg-hij`)
/// gets it.
#[must_use]
pub fn find(text: &str) -> Option<String> {
    text.split(|c: char| c.is_whitespace() || "<>\"'()[]".contains(c))
        .map(|w| w.trim_end_matches(['.', ',', ';', ':', '!', '?']))
        .filter(|w| w.len() <= MAX_LINK)
        .find_map(|w| {
            let link = unwrapped(w).unwrap_or_else(|| {
                if w.starts_with("https://") || !HOSTS.iter().any(|h| w.starts_with(&format!("{h}/"))) {
                    w.to_owned()
                } else {
                    format!("https://{w}")
                }
            });
            is_call(&link).then_some(link)
        })
}

/// The link inside a redirect that mail services put around links: Outlook's
/// Safe Links (`…safelinks.protection.outlook.com/?url=…`) and Google's
/// (`www.google.com/url?q=…`).
fn unwrapped(link: &str) -> Option<String> {
    let host = host_of(link)?;
    let query = link.split_once('?')?.1.split('#').next()?;
    let name = if is_host(&host, "safelinks.protection.outlook.com") {
        "url"
    } else if host == "www.google.com" && link.get(8 + host.len()..)?.starts_with("/url?") {
        "q"
    } else {
        return None;
    };
    let value = query.split('&').find_map(|p| p.strip_prefix(name)?.strip_prefix('='))?;
    let inner = percent_decoded(value)?;
    (inner.starts_with("https://") && inner.len() <= MAX_LINK).then_some(inner)
}

/// `%XX` decoding; `None` when the result is not UTF-8.
fn percent_decoded(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && let Some(v) = s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(v);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// The name of the service a link joins, for the Join button: "Zoom",
/// "Teams", "Google Meet"…; "the meeting" for any other.
#[must_use]
pub fn service(link: &str) -> &'static str {
    let h = host_of(link).unwrap_or_default();
    let is = |known: &str| is_host(&h, known);
    if is("teams.microsoft.com") || is("teams.cloud.microsoft") || is("teams.microsoft.us") || is("teams.live.com") {
        "Teams"
    } else if is("zoom.us") || is("zoomgov.com") {
        "Zoom"
    } else if is("meet.google.com") {
        "Google Meet"
    } else if is("webex.com") {
        "Webex"
    } else if is("meet.jit.si") {
        "Jitsi Meet"
    } else if is("whereby.com") {
        "Whereby"
    } else {
        "the meeting"
    }
}

/// The line that carries a meeting link in an event's notes at Google and
/// Microsoft, where TimeStack cannot set the link itself.
const JOIN: &str = "Join: ";

/// Notes as written to a calendar server: the item's notes, and a last line
/// `Join: <link>` when it has a meeting link not already in them.
#[must_use]
pub fn notes_with_link(notes: &str, link: &str) -> String {
    match checked(link) {
        Some(l) if !notes.contains(&l) => {
            if notes.trim().is_empty() {
                format!("{JOIN}{l}")
            } else {
                format!("{}\n\n{JOIN}{l}", notes.trim_end())
            }
        }
        _ => notes.to_owned(),
    }
}

/// Notes read back from a calendar server: the item's own notes, and the
/// link of a last `Join: <link>` line written by [`notes_with_link`].
#[must_use]
pub fn split_notes(notes: &str) -> (String, Option<String>) {
    let trimmed = notes.trim_end();
    let (before, last) = trimmed.rsplit_once('\n').unwrap_or(("", trimmed));
    match last.trim().strip_prefix(JOIN).and_then(checked) {
        Some(link) => (before.trim_end().to_owned(), Some(link)),
        None => (notes.to_owned(), None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn call_links_are_found_by_host() {
        assert_eq!(
            find("Room 4 (https://us02web.zoom.us/j/123?pwd=abc).").as_deref(),
            Some("https://us02web.zoom.us/j/123?pwd=abc"),
            "subdomain, brackets and dot trimmed"
        );
        assert_eq!(
            find("Join: https://meet.google.com/abc-defg-hij").as_deref(),
            Some("https://meet.google.com/abc-defg-hij"),
            "Meet"
        );
        assert!(find("https://evil.example/zoom.us/j/1").is_none(), "host in the path is not a call host");
        assert!(find("https://zoom.us@evil.example/j/1").is_none(), "user info is refused");
        assert!(find("https://notzoom.us/j/1").is_none(), "only the host or its subdomains");
        assert!(find("http://zoom.us/j/1").is_none(), "https only");
        assert_eq!(service("https://teams.microsoft.com/l/meetup-join/x"), "Teams", "Teams");
        assert_eq!(service("https://meet.jit.si/TimeStack-abc"), "Jitsi Meet", "Jitsi");
        assert_eq!(service("https://example.com/call"), "the meeting", "other");
    }

    #[test]
    fn invitations_as_services_write_them() {
        // Teams, from an Outlook invitation turned to text.
        let teams = "Microsoft Teams meeting\nJoin on your computer, mobile app or room device\nClick here to join the meeting<https://teams.microsoft.com/l/meetup-join/19%3ameeting_NjY0ZTk%40thread.v2/0?context=%7b%22Tid%22%3a%2272f9%22%7d>\nMeeting ID: 245 123 456 789";
        assert_eq!(
            find(teams).as_deref(),
            Some(
                "https://teams.microsoft.com/l/meetup-join/19%3ameeting_NjY0ZTk%40thread.v2/0?context=%7b%22Tid%22%3a%2272f9%22%7d"
            ),
            "Teams in angle brackets",
        );
        assert!(find("Join: https://teams.microsoft.com/meet/2345678901234?p=abcdEFGH").is_some(), "new Teams link");
        assert_eq!(service("https://teams.cloud.microsoft/meet/1?p=x"), "Teams", "Teams on cloud.microsoft");
        assert_eq!(service("https://gov.teams.microsoft.us/l/meetup-join/x"), "Teams", "Teams for government");
        // Outlook's Safe Links around a Teams link.
        let safe = "Join <https://nam12.safelinks.protection.outlook.com/?url=https%3A%2F%2Fteams.microsoft.com%2Fl%2Fmeetup-join%2F19%253ameeting_abc%2540thread.v2%2F0&data=05%7C02&sdata=xyz&reserved=0>";
        assert_eq!(
            find(safe).as_deref(),
            Some("https://teams.microsoft.com/l/meetup-join/19%3ameeting_abc%40thread.v2/0"),
            "Safe Links unwrapped",
        );
        // Google Calendar's description, with Google's redirect, and Meet without https://.
        assert_eq!(
            find("Join with Google Meet: https://www.google.com/url?q=https://meet.google.com/abc-defg-hij&sa=D&source=calendar")
                .as_deref(),
            Some("https://meet.google.com/abc-defg-hij"),
            "Google redirect unwrapped",
        );
        assert_eq!(
            find("Meet: meet.google.com/abc-defg-hij.").as_deref(),
            Some("https://meet.google.com/abc-defg-hij"),
            "no scheme"
        );
        assert!(find("https://www.google.com/url?q=https://evil.example/zoom.us&sa=D").is_none(), "a redirect to another host");
        assert!(find("https://www.google.com/search?q=https://meet.google.com/x").is_none(), "only /url redirects");
        assert!(find("evil.example/meet.google.com/x").is_none(), "a host in the path");
        // Zoom with its password and a personal link name.
        assert_eq!(
            find("Join Zoom Meeting\nhttps://us06web.zoom.us/j/81234567890?pwd=AbC1dEf2.1\n\nMeeting ID: 812 3456 7890")
                .as_deref(),
            Some("https://us06web.zoom.us/j/81234567890?pwd=AbC1dEf2.1"),
            "Zoom password kept",
        );
        assert_eq!(service("https://company.webex.com/company/j.php?MTID=m1234"), "Webex", "Webex");
    }

    #[test]
    fn links_travel_in_notes() {
        let n = notes_with_link("Agenda", "https://example.com/call");
        assert_eq!(n, "Agenda\n\nJoin: https://example.com/call", "added last");
        assert_eq!(split_notes(&n), ("Agenda".to_owned(), Some("https://example.com/call".to_owned())), "read back");
        assert_eq!(
            notes_with_link("See https://example.com/call", "https://example.com/call"),
            "See https://example.com/call",
            "once"
        );
        assert_eq!(split_notes("Join: https://x.example/y").1.as_deref(), Some("https://x.example/y"), "only the line");
        assert_eq!(split_notes("Join: javascript:x").1, None, "not a link");
    }

    #[test]
    fn meeting_links_are_checked() {
        assert_eq!(checked(" https://example.com/call/1 ").as_deref(), Some("https://example.com/call/1"), "trimmed");
        assert!(checked("javascript:alert(1)").is_none(), "not a web link");
        assert!(checked("https://a.example/x y").is_none(), "spaces");
        assert!(checked("https://").is_none(), "no host");
        assert_eq!(host_of("https://Meet.Google.com:443/x").as_deref(), Some("meet.google.com"), "port dropped");
    }
}
