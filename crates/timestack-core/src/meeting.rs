//! Online meeting links: which links join a call, and finding one in an
//! event's place or notes.
//!
//! Feature doc: docs/features/41-meeting-links-and-travel.md

/// Hosts of call services whose links are offered as Join. A link counts
/// when its host is one of these or ends with `.` and one of these.
pub const HOSTS: [&str; 12] = [
    "teams.microsoft.com",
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

/// The first call link in a text, such as an event's place or notes.
#[must_use]
pub fn find(text: &str) -> Option<String> {
    text.split(|c: char| c.is_whitespace() || "<>\"'()[]".contains(c))
        .map(|w| w.trim_end_matches(['.', ',', ';', ':', '!', '?']))
        .find(|w| w.len() <= MAX_LINK && is_call(w))
        .map(str::to_owned)
}

/// The name of the service a link joins, for the Join button: "Zoom",
/// "Teams", "Google Meet"…; "the meeting" for any other.
#[must_use]
pub fn service(link: &str) -> &'static str {
    let h = host_of(link).unwrap_or_default();
    let is = |known: &str| is_host(&h, known);
    if is("teams.microsoft.com") || is("teams.live.com") {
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
