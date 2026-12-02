//! TimeStack's own links, such as `timestack://today`: what notifications
//! open. The Microsoft Store copy and a copy from GitHub on the same PC each
//! have their own scheme. With one for both, Windows would open a link in
//! only one of them, whichever showed the notification, and installing the
//! Store copy would take the links of the other.
//!
//! Feature docs: docs/features/26-reminders.md, 44-microsoft-store.md

use std::borrow::Cow;

/// The scheme of a copy from GitHub.
pub const SCHEME: &str = "timestack";
/// The scheme of the Microsoft Store copy, as its package manifest declares
/// it (`build/msix/AppxManifest.xml`).
pub const STORE_SCHEME: &str = "timestack-store";

/// `link` with the scheme of this copy. Other links, such as that of an
/// online meeting, stay as they are.
#[must_use]
pub fn own(link: &str, store: bool) -> Cow<'_, str> {
    match link.strip_prefix(SCHEME) {
        Some(rest) if store && rest.starts_with(':') => Cow::Owned(format!("{STORE_SCHEME}{rest}")),
        _ => Cow::Borrowed(link),
    }
}

/// What a link of either copy opens, without its scheme: `today` for
/// `timestack://today/`. The jump list has the same links in both.
#[must_use]
pub fn target(uri: &str) -> &str {
    let rest = [STORE_SCHEME, SCHEME].iter().find_map(|s| uri.strip_prefix(s)?.strip_prefix(':')).unwrap_or(uri);
    rest.trim_start_matches('/').trim_end_matches('/')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_copy_has_its_own_links() {
        for link in ["timestack://today", "timestack:new-event", "timestack://mail/01ABC"] {
            assert_eq!(own(link, false), link, "a copy from GitHub");
        }
        assert_eq!(own("timestack://mail/01ABC", true), "timestack-store://mail/01ABC");
        assert_eq!(own("timestack:new-event", true), "timestack-store:new-event");
        for link in ["https://meet.example/timestack:1", "timestack-store://today", "timestackx://today", ""] {
            assert_eq!(own(link, true), link, "not a link of a copy from GitHub");
        }
    }

    #[test]
    fn links_of_both_copies_open_the_same() {
        for (uri, to) in [
            ("timestack://today", "today"),
            ("timestack://today/", "today"),
            ("timestack:new-event", "new-event"),
            ("timestack://snooze/item:2026-12-01", "snooze/item:2026-12-01"),
            ("timestack://open/", "open"),
            ("inbox", "inbox"),
        ] {
            assert_eq!(target(uri), to, "{uri}");
            assert_eq!(target(&own(uri, true)), to, "{uri} of the Store copy");
        }
    }

    #[test]
    fn the_package_declares_the_scheme_of_the_store_copy_only() {
        let manifest = include_str!("../../../build/msix/AppxManifest.xml");
        assert!(manifest.contains(&format!("<uap3:Protocol Name=\"{STORE_SCHEME}\"")), "its own scheme");
        assert!(!manifest.contains(&format!("Protocol Name=\"{SCHEME}\"")), "not that of a copy from GitHub");
    }
}
