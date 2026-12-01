//! Release and preview data. Releases keep their data in one folder and
//! pre-releases in another, so a preview build never changes what a
//! release reads. Each folder notes the build that last started on it; a
//! build starts from a copy of the other folder when that one was used more
//! recently by a build no newer than itself and no older than the one that
//! last used its own folder. Updating from a release to a
//! preview, or from a preview to the release after it, so keeps your data,
//! while an older release never opens data a newer preview wrote.
//!
//! Feature doc: docs/features/30-packaging-and-updates.md

use crate::update::Version;

/// Which data folder a build uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Channel {
    /// Releases (`0.3.0`).
    Stable,
    /// Pre-releases (`0.3.0-beta.1`).
    Preview,
}

impl Channel {
    /// The channel of a version.
    #[must_use]
    pub fn of(version: Version) -> Self {
        if version.is_pre() { Self::Preview } else { Self::Stable }
    }

    /// This build's channel.
    #[must_use]
    pub fn current() -> Self {
        Self::of(Version::current())
    }

    /// The other channel.
    #[must_use]
    pub fn other(self) -> Self {
        match self {
            Self::Stable => Self::Preview,
            Self::Preview => Self::Stable,
        }
    }

    /// The data folder's name: `TimeStack` or `TimeStack Preview`
    /// (`timestack`, `timestack-preview` on Linux).
    #[must_use]
    pub fn folder_name(self, lowercase: bool) -> &'static str {
        match (self, lowercase) {
            (Self::Stable, false) => "TimeStack",
            (Self::Preview, false) => "TimeStack Preview",
            (Self::Stable, true) => "timestack",
            (Self::Preview, true) => "timestack-preview",
        }
    }

    /// The start of the names of the Microsoft Store copy's backups. A
    /// release from GitHub on the same PC has the same folder and password:
    /// neither may remove the other's.
    pub const STORE_BACKUP_PREFIX: &'static str = "TimeStack Store backup ";

    /// The start of a backup file's name, so each channel lists and removes
    /// only its own backups in a shared folder.
    #[must_use]
    pub fn backup_prefix(self) -> &'static str {
        match self {
            Self::Stable => "TimeStack backup ",
            Self::Preview => "TimeStack Preview backup ",
        }
    }
}

/// The note a data folder keeps of the build that last started on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DataMark {
    /// That build's version.
    pub version: Version,
    /// When it started (Unix ms).
    pub at_ms: i64,
}

impl DataMark {
    /// The note's file name in the data folder.
    pub const FILE: &'static str = "last-start.txt";

    /// The file that notes the newest build that ever started on a folder's
    /// data. Builds from before it rewrite [`Self::FILE`] even when they cannot
    /// open the data, but never this one, and it is copied with the data.
    pub const NEWEST: &'static str = "newest-build.txt";

    /// Reads a note: the version on the first line, the time on the second.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        let version = lines.next()?.parse().ok()?;
        let at_ms = lines.next()?.trim().parse().ok()?;
        Some(Self { version, at_ms })
    }

    /// The note as written.
    #[must_use]
    pub fn to_text(&self) -> String {
        format!("{}\n{}\n", self.version, self.at_ms)
    }
}

/// What a data folder holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Folder {
    /// No database.
    Empty,
    /// A database, but no note: last used by a build from before notes.
    Unmarked,
    /// A database and the note of the build that last started on it.
    Marked(DataMark),
}

/// Whether a build of version `me` starts from a copy of the other
/// channel's folder: its own folder has no database or is older, and the
/// other was not last used by a newer build. Data a newer build wrote is
/// never replaced by data an older build used last, however recently: a
/// release started after a preview leaves the preview's data alone.
#[must_use]
pub fn take_other(own: Folder, other: Folder, me: Version) -> bool {
    let other_mark = match other {
        Folder::Empty => return false,
        Folder::Unmarked => None,
        Folder::Marked(m) if m.version > me => return false,
        Folder::Marked(m) => Some(m),
    };
    match (own, other_mark) {
        (Folder::Empty, _) | (Folder::Unmarked, Some(_)) => true,
        (Folder::Unmarked, None) | (Folder::Marked(_), None) => false,
        (Folder::Marked(o), Some(m)) => m.version >= o.version && m.at_ms > o.at_ms,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> Version {
        s.parse().unwrap()
    }

    fn mark(s: &str, at_ms: i64) -> Folder {
        Folder::Marked(DataMark { version: v(s), at_ms })
    }

    #[test]
    fn channels_and_names() {
        assert_eq!(Channel::of(v("0.3.0")), Channel::Stable);
        assert_eq!(Channel::of(v("0.3.0-beta.1")), Channel::Preview);
        assert_eq!(Channel::Stable.other(), Channel::Preview);
        assert_eq!(Channel::Preview.folder_name(false), "TimeStack Preview");
        assert_eq!(Channel::Preview.folder_name(true), "timestack-preview");
        assert!(!Channel::Preview.backup_prefix().starts_with(Channel::Stable.backup_prefix()), "prefixes never overlap");
        assert!(!Channel::Stable.backup_prefix().starts_with(Channel::Preview.backup_prefix()), "prefixes never overlap");
        for other in [Channel::Stable, Channel::Preview].map(Channel::backup_prefix) {
            assert!(!other.starts_with(Channel::STORE_BACKUP_PREFIX), "prefixes never overlap");
            assert!(!Channel::STORE_BACKUP_PREFIX.starts_with(other), "prefixes never overlap");
        }
    }

    #[test]
    fn notes_read_back() {
        let m = DataMark { version: v("0.3.0-rc.2"), at_ms: 1_795_000_000_000 };
        assert_eq!(DataMark::parse(&m.to_text()), Some(m));
        assert_eq!(DataMark::parse("0.3.0"), None, "no time");
        assert_eq!(DataMark::parse("soon\n1"), None, "no version");
    }

    #[test]
    fn a_first_preview_starts_from_the_release_data() {
        assert!(take_other(Folder::Empty, Folder::Unmarked, v("0.3.0-beta.1")), "data from before notes");
        assert!(take_other(Folder::Empty, mark("0.2.1", 10), v("0.3.0-beta.1")));
        assert!(!take_other(Folder::Empty, Folder::Empty, v("0.3.0-beta.1")), "nothing to take");
    }

    #[test]
    fn the_next_release_continues_from_the_preview() {
        assert!(take_other(mark("0.2.1", 10), mark("0.3.0-beta.2", 20), v("0.3.0")));
        assert!(take_other(Folder::Unmarked, mark("0.3.0-beta.2", 20), v("0.3.0")), "release data from before notes");
    }

    #[test]
    fn an_older_release_never_opens_newer_preview_data() {
        assert!(!take_other(mark("0.2.1", 10), mark("0.3.0-beta.2", 20), v("0.2.1")));
        assert!(!take_other(Folder::Empty, mark("0.3.0-beta.2", 20), v("0.2.1")));
    }

    #[test]
    fn the_more_recently_used_folder_wins() {
        assert!(!take_other(mark("0.3.0", 30), mark("0.3.0-beta.2", 20), v("0.3.1")), "own is newer");
        assert!(take_other(mark("0.3.0-beta.2", 20), mark("0.3.0", 30), v("0.4.0-beta.1")), "back to preview later");
        assert!(!take_other(mark("0.3.0", 30), Folder::Unmarked, v("0.3.1")), "the other is from before notes");
        assert!(!take_other(Folder::Unmarked, Folder::Unmarked, v("0.3.1")));
    }

    #[test]
    fn an_older_release_used_later_never_replaces_preview_data() {
        // 0.3.0-beta.10 ran, then a 0.2.1 build ran on the release folder,
        // then 0.3.0-beta.11 started: the preview keeps its own data.
        assert!(!take_other(mark("0.3.0-beta.10", 20), mark("0.2.1", 30), v("0.3.0-beta.11")));
        // A preview used later than the release it came before still wins.
        assert!(take_other(mark("0.2.1", 10), mark("0.3.0-beta.10", 20), v("0.3.0")));
    }
}
