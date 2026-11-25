//! Where a password, token or private link may be sent. Every server address
//! that carries a credential goes through these checks before TimeStack
//! connects: encrypted connections, except to this PC (or, for the
//! end-to-end tests only, the local network); and no user name or password
//! written into the address, where it would end up in the database and logs.
//!
//! Feature doc: docs/features/14-mail-accounts-and-reading.md

use std::net::{IpAddr, Ipv6Addr};

/// Set to `1` only by the end-to-end tests, whose mail server has no TLS and
/// runs on another machine of the local network.
pub const TEST_PLAIN_LAN: &str = "TIMESTACK_TEST_PLAIN_LAN";

fn ip(host: &str) -> Option<IpAddr> {
    host.trim_start_matches('[').trim_end_matches(']').parse().ok()
}

fn unique_local(a: &Ipv6Addr) -> bool {
    a.segments()[0] & 0xfe00 == 0xfc00
}

fn link_local(a: &Ipv6Addr) -> bool {
    a.segments()[0] & 0xffc0 == 0xfe80
}

/// Whether `host` is this PC: `localhost` or a loopback address.
#[must_use]
pub fn is_loopback(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost") || ip(host).is_some_and(|a| a.is_loopback())
}

/// Whether `host` is this PC or a private-network address (10.x, 172.16–31.x,
/// 192.168.x, link-local, IPv6 unique-local), written as an address. Host
/// names other than `localhost` never count: a name can point anywhere.
#[must_use]
pub fn is_private(host: &str) -> bool {
    is_loopback(host)
        || match ip(host) {
            Some(IpAddr::V4(a)) => a.is_private() || a.is_link_local(),
            Some(IpAddr::V6(a)) => unique_local(&a) || link_local(&a),
            None => false,
        }
}

/// Whether an unencrypted mail connection (`imap+plain`, `smtp+plain`) may
/// sign in to `host`: this PC always (a local bridge such as DavMail or
/// Proton Mail Bridge), the local network only when `lan_tests` is on.
#[must_use]
pub fn plain_mail_allowed(host: &str, lan_tests: bool) -> bool {
    is_loopback(host) || (lan_tests && is_private(host))
}

/// Whether the end-to-end tests' switch for a plain mail server on the local
/// network is set.
#[must_use]
pub fn lan_tests() -> bool {
    std::env::var_os(TEST_PLAIN_LAN).is_some_and(|v| v == "1")
}

/// Whether a host part is only a host: no `user:password@`, path, query,
/// spaces or control characters.
#[must_use]
pub fn is_bare_host(host: &str) -> bool {
    !host.is_empty() && !host.chars().any(|c| c.is_whitespace() || c.is_control() || "@/\\?#".contains(c))
}

/// Whether `host` is `base` or another server of the same provider: a
/// sibling under the parent domain of `base` when `base` has at least three
/// labels (iCloud answers from `p42-caldav.icloud.com` for
/// `caldav.icloud.com`). Addresses and short names match only themselves.
#[must_use]
pub fn same_provider(base: &str, host: &str) -> bool {
    let (base, host) = (base.to_ascii_lowercase(), host.to_ascii_lowercase());
    if base == host {
        return true;
    }
    if ip(&base).is_some() || ip(&host).is_some() {
        return false;
    }
    let labels: Vec<&str> = base.split('.').collect();
    if labels.len() < 3 || labels.iter().any(|l| l.is_empty()) {
        return false;
    }
    let parent = labels[1..].join(".");
    host.ends_with(&format!(".{parent}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loopback_and_private() {
        assert!(is_loopback("127.0.0.1") && is_loopback("localhost") && is_loopback("[::1]"), "this PC");
        assert!(!is_loopback("10.0.0.5") && !is_loopback("example.com"), "not this PC");
        for h in ["10.0.0.5", "172.20.1.1", "192.168.0.2", "169.254.3.4", "fd00::1", "fe80::1", "127.0.0.1"] {
            assert!(is_private(h), "{h} is private");
        }
        for h in ["203.0.113.5", "172.32.0.1", "imap.example.com", "homeserver", "2001:db8::1"] {
            assert!(!is_private(h), "{h} is not private");
        }
    }

    #[test]
    fn plain_mail_only_here_or_in_tests() {
        assert!(plain_mail_allowed("127.0.0.1", false), "a local bridge");
        assert!(!plain_mail_allowed("192.168.0.2", false), "the network needs the test switch");
        assert!(plain_mail_allowed("192.168.0.2", true), "the test switch");
        assert!(!plain_mail_allowed("imap.example.com", true), "never a remote server");
    }

    #[test]
    fn bare_hosts() {
        assert!(is_bare_host("imap.example.com") && is_bare_host("127.0.0.1"), "plain hosts");
        for h in ["", "user:pw@imap.example.com", "a b", "host/path", "host?x", "h\\x"] {
            assert!(!is_bare_host(h), "{h:?} refused");
        }
    }

    #[test]
    fn providers() {
        assert!(same_provider("caldav.icloud.com", "p42-caldav.icloud.com"), "iCloud partitions");
        assert!(same_provider("dav.example.com", "DAV.example.com"), "same host");
        assert!(!same_provider("caldav.icloud.com", "icloud.com.evil.example"), "lookalike");
        assert!(!same_provider("example.com", "other.com"), "two labels match only themselves");
        assert!(!same_provider("example.com", "a.example.com"), "no parent for two labels");
        assert!(!same_provider("10.0.0.2", "10.0.0.3"), "addresses match only themselves");
    }
}
