//! Updates, as in Huedra: a release is `release.toml` (version, file, size,
//! SHA-256 of the program) signed with minisign, release notes signed the
//! same way, and the program, all at one address (on GitHub, the fixed
//! `update-channel` release). Nothing in a manifest is read before its
//! signature matches the key built into the program; the program must match
//! the signed size and digest; only newer versions are offered.
//!
//! Feature doc: docs/features/30-packaging-and-updates.md

use std::cmp::Ordering;
use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// The update key built into this program (`TIMESTACK_UPDATE_KEY`): the
/// base64 line of a minisign public key.
pub const PUBLIC_KEY: Option<&str> = option_env!("TIMESTACK_UPDATE_KEY");
/// The release address built into this program (`TIMESTACK_UPDATE_URL`),
/// ending in `/`.
pub const RELEASE_URL: Option<&str> = option_env!("TIMESTACK_UPDATE_URL");
/// The manifest's file name.
pub const MANIFEST_NAME: &str = "release.toml";
/// The manifest signature's file name.
pub const SIGNATURE_NAME: &str = "release.toml.minisig";
/// The release notes' file name.
pub const NOTES_NAME: &str = "release-notes.md";
/// The release notes signature's file name.
pub const NOTES_SIGNATURE_NAME: &str = "release-notes.md.minisig";
/// The largest manifest read.
pub const MAX_MANIFEST_BYTES: usize = 4 * 1024;
/// The largest signature read.
pub const MAX_SIGNATURE_BYTES: usize = 2 * 1024;
/// The largest release notes read.
pub const MAX_NOTES_BYTES: usize = 16 * 1024;
/// The largest program accepted.
pub const MAX_PROGRAM_BYTES: u64 = 64 * 1024 * 1024;
/// Time between automatic checks (Unix ms).
pub const CHECK_EVERY_MS: i64 = 24 * 60 * 60 * 1000;

/// Why an update was refused.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum UpdateError {
    /// The signature does not match the built-in key.
    #[error("the release is not signed with TimeStack's key ({0})")]
    Signature(String),
    /// The signed text is not a valid manifest or notes.
    #[error("the release description cannot be read: {0}")]
    Manifest(String),
    /// A version is not three numbers.
    #[error("`{0}` is not a version")]
    BadVersion(String),
    /// The program's size differs from the signed one.
    #[error("the downloaded program is {found} bytes, not the signed {expected}")]
    Size {
        /// Signed size.
        expected: u64,
        /// Size found.
        found: u64,
    },
    /// The program's SHA-256 differs from the signed one.
    #[error("the downloaded program does not match its signed SHA-256 digest")]
    Digest,
    /// The release address is not usable.
    #[error("the release address is not valid: {0}")]
    Url(String),
}

/// Whether this build can update (a key and an address were built in).
#[must_use]
pub fn is_available() -> bool {
    PUBLIC_KEY.is_some_and(|k| !k.trim().is_empty()) && RELEASE_URL.is_some_and(|u| ReleaseUrl::parse(u).is_ok())
}

/// A pre-release stage, in Semantic Versioning order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Stage {
    /// `alpha`.
    Alpha,
    /// `beta`.
    Beta,
    /// `rc`, a release candidate.
    Rc,
}

impl Stage {
    fn name(self) -> &'static str {
        match self {
            Self::Alpha => "alpha",
            Self::Beta => "beta",
            Self::Rc => "rc",
        }
    }
}

/// A version under Semantic Versioning: three numbers, and for a pre-release
/// a stage and its number (`0.2.0-beta.1`). A pre-release comes before its
/// release: `0.2.0-alpha.2` < `0.2.0-beta.1` < `0.2.0-rc.1` < `0.2.0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Version {
    core: [u32; 3],
    pre: Option<(Stage, u32)>,
}

impl Version {
    /// This build's version.
    #[must_use]
    pub fn current() -> Self {
        env!("CARGO_PKG_VERSION").parse().unwrap_or(Self { core: [0, 0, 0], pre: None })
    }

    /// Whether this is a pre-release (alpha, beta or release candidate).
    #[must_use]
    pub fn is_pre(&self) -> bool {
        self.pre.is_some()
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        self.core.cmp(&other.core).then_with(|| match (self.pre, other.pre) {
            (None, None) => Ordering::Equal,
            (None, Some(_)) => Ordering::Greater,
            (Some(_), None) => Ordering::Less,
            (Some(a), Some(b)) => a.cmp(&b),
        })
    }
}

fn number(piece: &str) -> Option<u32> {
    let ok = !piece.is_empty() && piece.bytes().all(|b| b.is_ascii_digit()) && (piece == "0" || !piece.starts_with('0'));
    if ok { piece.parse().ok() } else { None }
}

impl FromStr for Version {
    type Err = UpdateError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let bad = || UpdateError::BadVersion(text.to_owned());
        let text = text.trim();
        let (core_text, pre_text) = match text.split_once('-') {
            Some((c, p)) => (c, Some(p)),
            None => (text, None),
        };
        let mut core = [0_u32; 3];
        let mut split = core_text.split('.');
        for part in &mut core {
            *part = split.next().and_then(number).ok_or_else(bad)?;
        }
        if split.next().is_some() {
            return Err(bad());
        }
        let pre = match pre_text {
            None => None,
            Some(p) => {
                let (stage, n) = p.split_once('.').ok_or_else(bad)?;
                let stage = match stage {
                    "alpha" => Stage::Alpha,
                    "beta" => Stage::Beta,
                    "rc" => Stage::Rc,
                    _ => return Err(bad()),
                };
                let n = number(n).filter(|n| *n > 0).ok_or_else(bad)?;
                Some((stage, n))
            }
        };
        Ok(Self { core, pre })
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [a, b, c] = self.core;
        write!(f, "{a}.{b}.{c}")?;
        if let Some((stage, n)) = self.pre {
            write!(f, "-{}.{n}", stage.name())?;
        }
        Ok(())
    }
}

impl Serialize for Version {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Version {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        text.parse().map_err(serde::de::Error::custom)
    }
}

/// The release address: `https://…/`, where the release files are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseUrl(String);

impl ReleaseUrl {
    /// Checks an address: HTTPS (or `http://127.0.0.1` for tests), ending in `/`.
    ///
    /// # Errors
    /// [`UpdateError::Url`] otherwise.
    pub fn parse(url: &str) -> Result<Self, UpdateError> {
        let url = url.trim();
        let ok = (url.starts_with("https://") || url.starts_with("http://127.0.0.1"))
            && url.ends_with('/')
            && !url.contains(char::is_whitespace);
        if ok { Ok(Self(url.to_owned())) } else { Err(UpdateError::Url(url.to_owned())) }
    }

    /// The address of one release file.
    #[must_use]
    pub fn file(&self, name: &str) -> String {
        format!("{}{name}", self.0)
    }

    /// The project page on GitHub, for an address under `/releases/download/`.
    #[must_use]
    pub fn project_page(&self) -> Option<String> {
        self.0.find("/releases/download/").map(|i| self.0[..i].to_owned())
    }
}

/// The SHA-256 digest of some bytes.
#[must_use]
pub fn sha256(data: &[u8]) -> [u8; 32] {
    Sha256::digest(data).into()
}

fn check_signature(data: &[u8], signature: &str, public_key: &str) -> Result<(), UpdateError> {
    let key = minisign_verify::PublicKey::from_base64(public_key.trim()).map_err(|e| UpdateError::Signature(e.to_string()))?;
    let sig = minisign_verify::Signature::decode(signature).map_err(|e| UpdateError::Signature(e.to_string()))?;
    key.verify(data, &sig, false).map_err(|e| UpdateError::Signature(e.to_string()))
}

/// A release, as its signed manifest describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    /// Its version.
    pub version: Version,
    /// The program's file name at the release address.
    pub file: String,
    /// The program's size.
    pub size: u64,
    sha256: [u8; 32],
}

impl Release {
    /// Checks the manifest's signature, then reads it.
    ///
    /// # Errors
    /// [`UpdateError::Signature`] when the signature does not match the
    /// key; [`UpdateError::Manifest`] when the signed text is not valid.
    pub fn verify(manifest: &[u8], signature: &str, public_key: &str) -> Result<Self, UpdateError> {
        if manifest.len() > MAX_MANIFEST_BYTES || signature.len() > MAX_SIGNATURE_BYTES {
            return Err(UpdateError::Manifest("the files are too large".to_owned()));
        }
        check_signature(manifest, signature, public_key)?;
        let text = std::str::from_utf8(manifest).map_err(|e| UpdateError::Manifest(e.to_string()))?;
        let (mut version, mut file, mut size, mut digest) = (None, None, None, None);
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
            let (k, v) = line.split_once('=').ok_or_else(|| UpdateError::Manifest(format!("`{line}` is not a setting")))?;
            let v = v.trim();
            let quoted = || {
                v.strip_prefix('"')
                    .and_then(|x| x.strip_suffix('"'))
                    .map(str::to_owned)
                    .ok_or_else(|| UpdateError::Manifest(format!("`{line}` needs quotes")))
            };
            match k.trim() {
                "version" => version = Some(quoted()?.parse::<Version>()?),
                "file" => file = Some(quoted()?),
                "size" => size = Some(v.parse::<u64>().map_err(|_| UpdateError::Manifest(format!("`{v}` is not a size")))?),
                "sha256" => digest = Some(quoted()?),
                other => return Err(UpdateError::Manifest(format!("unknown field `{other}`"))),
            }
        }
        let missing = |f: &str| UpdateError::Manifest(format!("missing `{f}`"));
        let (version, file, size, digest) = (
            version.ok_or_else(|| missing("version"))?,
            file.ok_or_else(|| missing("file"))?,
            size.ok_or_else(|| missing("size"))?,
            digest.ok_or_else(|| missing("sha256"))?,
        );
        let file_ok = !file.is_empty()
            && file.len() <= 64
            && file.to_ascii_lowercase().ends_with(".exe")
            && !file.starts_with('.')
            && file.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
        if !file_ok {
            return Err(UpdateError::Manifest(format!("`{file}` is not a program name")));
        }
        if size == 0 || size > MAX_PROGRAM_BYTES {
            return Err(UpdateError::Manifest(format!("a size of {size} bytes is not allowed")));
        }
        let sha256 = parse_hex(&digest).ok_or_else(|| UpdateError::Manifest("the SHA-256 value is not valid".to_owned()))?;
        Ok(Self { version, file, size, sha256 })
    }

    /// Checks a downloaded program against the manifest.
    ///
    /// # Errors
    /// [`UpdateError::Size`] or [`UpdateError::Digest`] when it differs.
    pub fn check_program(&self, program: &[u8]) -> Result<(), UpdateError> {
        let found = u64::try_from(program.len()).unwrap_or(u64::MAX);
        if found != self.size {
            return Err(UpdateError::Size { expected: self.size, found });
        }
        if sha256(program) != self.sha256 {
            return Err(UpdateError::Digest);
        }
        Ok(())
    }
}

/// One line of release notes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "text", rename_all = "lowercase")]
pub enum NoteLine {
    /// A group, such as "Added" or "Fixed".
    Heading(String),
    /// One change.
    Item(String),
}

/// A release's changes: `release-notes.md`, whose first line is
/// `# TimeStack <version>`, then the version's section of the changelog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseNotes {
    lines: Vec<NoteLine>,
}

impl ReleaseNotes {
    /// Checks the notes' signature and version; returns their text.
    ///
    /// # Errors
    /// [`UpdateError::Signature`] or [`UpdateError::Manifest`].
    pub fn verify(notes: &[u8], signature: &str, public_key: &str, version: Version) -> Result<String, UpdateError> {
        if notes.len() > MAX_NOTES_BYTES || signature.len() > MAX_SIGNATURE_BYTES {
            return Err(UpdateError::Manifest("the release notes are too large".to_owned()));
        }
        check_signature(notes, signature, public_key)?;
        let text = std::str::from_utf8(notes).map_err(|e| UpdateError::Manifest(e.to_string()))?;
        if Self::parse(text, version).is_none() {
            return Err(UpdateError::Manifest(format!("the release notes are not those of TimeStack {version}")));
        }
        Ok(text.to_owned())
    }

    /// Reads notes; `None` when they are for another version.
    #[must_use]
    pub fn parse(text: &str, version: Version) -> Option<Self> {
        let mut rows = text.lines().map(str::trim_end).skip_while(|l| l.trim().is_empty());
        if rows.next()?.trim() != format!("# TimeStack {version}") {
            return None;
        }
        let mut lines: Vec<NoteLine> = Vec::new();
        for row in rows {
            let trimmed = row.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some(heading) = trimmed.strip_prefix('#') {
                let heading = plain(heading.trim_start_matches('#'));
                if !heading.is_empty() {
                    lines.push(NoteLine::Heading(heading));
                }
            } else if let Some(item) = trimmed.strip_prefix("- ").or_else(|| trimmed.strip_prefix("* ")) {
                lines.push(NoteLine::Item(plain(item)));
            } else if row.starts_with(' ')
                && let Some(NoteLine::Item(previous)) = lines.last_mut()
            {
                previous.push(' ');
                previous.push_str(&plain(trimmed));
            } else {
                lines.push(NoteLine::Item(plain(trimmed)));
            }
        }
        Some(Self { lines })
    }

    /// The first `max_items` changes with their headings, and how many are left out.
    #[must_use]
    pub fn summary(&self, max_items: usize) -> (Vec<NoteLine>, usize) {
        let mut shown = Vec::new();
        let (mut items, mut left_out) = (0, 0);
        let mut heading: Option<&NoteLine> = None;
        for line in &self.lines {
            match line {
                NoteLine::Heading(_) => heading = Some(line),
                NoteLine::Item(_) if items < max_items => {
                    if let Some(h) = heading.take() {
                        shown.push(h.clone());
                    }
                    shown.push(line.clone());
                    items += 1;
                }
                NoteLine::Item(_) => left_out += 1,
            }
        }
        (shown, left_out)
    }
}

/// Markdown as plain text: links keep their text; emphasis and code marks go.
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text.trim();
    while let Some(start) = rest.find('[') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find("](").and_then(|mid| after[mid + 2..].find(')').map(|end| (mid, mid + 2 + end))) {
            Some((mid, end)) => {
                out.push_str(&after[..mid]);
                rest = &after[end + 1..];
            }
            None => {
                out.push('[');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out.replace("**", "").replace('`', "").trim().to_owned()
}

fn parse_hex(text: &str) -> Option<[u8; 32]> {
    let text = text.trim();
    if text.len() != 64 || !text.is_ascii() {
        return None;
    }
    let mut out = [0_u8; 32];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(text.get(i * 2..i * 2 + 2)?, 16).ok()?;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/update/");

    fn read(name: &str) -> String {
        std::fs::read_to_string(format!("{DATA}{name}")).unwrap()
    }

    fn key(name: &str) -> String {
        read(name).lines().nth(1).unwrap().to_owned()
    }

    #[test]
    fn signed_manifest_and_program() {
        let (manifest, sig) = (read(MANIFEST_NAME), read(SIGNATURE_NAME));
        let r = Release::verify(manifest.as_bytes(), &sig, &key("test.pub")).unwrap();
        assert_eq!((r.version.to_string(), r.file.as_str(), r.size), ("0.9.0".to_owned(), "timestack.exe", 3), "fields");
        assert!(r.check_program(b"abc").is_ok(), "matching program");
        assert_eq!(r.check_program(b"abd"), Err(UpdateError::Digest), "changed program");
        assert!(matches!(r.check_program(b"abcd"), Err(UpdateError::Size { expected: 3, found: 4 })), "longer program");

        let changed = manifest.replace("0.9.0", "0.9.1");
        assert!(
            matches!(Release::verify(changed.as_bytes(), &sig, &key("test.pub")), Err(UpdateError::Signature(_))),
            "changed manifest"
        );
        assert!(
            matches!(Release::verify(manifest.as_bytes(), &sig, &key("other.pub")), Err(UpdateError::Signature(_))),
            "other key"
        );
        let broken = sig.replacen("RUS2", "RUS3", 1);
        assert!(Release::verify(manifest.as_bytes(), &broken, &key("test.pub")).is_err(), "damaged signature");
        assert!(Release::verify(manifest.as_bytes(), &sig, "RWQ").is_err(), "damaged key");
    }

    #[test]
    fn notes_versions_and_addresses() {
        let v: Version = "0.9.0".parse().unwrap();
        let (notes, sig) = (read(NOTES_NAME), read(NOTES_SIGNATURE_NAME));
        let text = ReleaseNotes::verify(notes.as_bytes(), &sig, &key("test.pub"), v).unwrap();
        assert!(
            ReleaseNotes::verify(notes.as_bytes(), &sig, &key("test.pub"), "0.9.1".parse().unwrap()).is_err(),
            "another version"
        );
        assert!(
            ReleaseNotes::verify(notes.replace("Insights", "Outsights").as_bytes(), &sig, &key("test.pub"), v).is_err(),
            "changed notes"
        );
        let (shown, left) = ReleaseNotes::parse(&text, v).unwrap().summary(2);
        assert_eq!(
            shown,
            [
                NoteLine::Heading("Added".into()),
                NoteLine::Item("Insights for each week.".into()),
                NoteLine::Item("A jump list on the taskbar.".into())
            ],
            "headings kept, marks and links plain"
        );
        assert_eq!(left, 1, "one more");

        assert!("1.2.3".parse::<Version>().unwrap() > "1.2.0".parse().unwrap(), "order");
        assert!("1.10.0".parse::<Version>().unwrap() > "1.9.9".parse().unwrap(), "numbers, not text");
        for bad in ["1.2", "1.2.3.4", "1.x.3", "", "1..3"] {
            assert!(bad.parse::<Version>().is_err(), "{bad}");
        }
        assert!(Version::current().to_string().parse::<Version>().is_ok(), "this build's version reads back");
    }

    #[test]
    fn pre_releases_follow_semantic_versioning() {
        let v = |t: &str| t.parse::<Version>().unwrap();
        let order = [
            "0.1.0",
            "0.2.0-alpha.1",
            "0.2.0-alpha.2",
            "0.2.0-beta.1",
            "0.2.0-beta.10",
            "0.2.0-rc.1",
            "0.2.0",
            "0.2.1",
            "1.0.0-rc.1",
            "1.0.0",
        ];
        for w in order.windows(2) {
            assert!(v(w[0]) < v(w[1]), "{} before {}", w[0], w[1]);
        }
        assert!(v("0.2.0-beta.1").is_pre() && !v("0.2.0").is_pre(), "pre-release or not");
        assert_eq!(v("0.2.0-beta.1").to_string(), "0.2.0-beta.1", "written back");
        for bad in ["0.2.0-beta", "0.2.0-beta.0", "0.2.0-gamma.1", "0.2.0-beta.01", "01.2.0", "0.2.0-", "0.2.0+build"] {
            assert!(bad.parse::<Version>().is_err(), "{bad}");
        }
        let u = ReleaseUrl::parse("https://github.com/apixelsnet/timestack/releases/download/update-channel/").unwrap();
        assert_eq!(u.project_page().as_deref(), Some("https://github.com/apixelsnet/timestack"), "project page");
        assert_eq!(
            u.file("release.toml"),
            "https://github.com/apixelsnet/timestack/releases/download/update-channel/release.toml",
            "file"
        );
        assert!(
            ReleaseUrl::parse("http://example.com/").is_err() && ReleaseUrl::parse("https://x/y").is_err(),
            "HTTPS and a slash"
        );
        assert_eq!(sha256(b"abc")[0], 0xba, "SHA-256");
    }
}
