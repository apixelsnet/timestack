//! Where TimeStack keeps its files. Releases and pre-releases have their
//! own data folders (`TimeStack`, `TimeStack Preview`); on start, a build
//! takes over the other folder's data when that is the newer copy
//! (`timestack_core::channel`).
//!
//! Taking over never loses data. The copy is made beside the folder first
//! (`TimeStack.incoming`) and swapped in only when complete; the folder it
//! replaces is kept as `TimeStack.previous` (the last three: `.previous`,
//! `.previous-2`, `.previous-3`). Nothing is taken while the other
//! channel's TimeStack is running, since its data may be half written: a
//! running TimeStack holds `TimeStack.lock` beside its folder, and on
//! Windows a database another program has open is also seen as in use.
//!
//! A folder counts as used by the newest build that ever started on its
//! data (`newest-build.txt`), not only the last one (`last-start.txt`):
//! builds from before that note rewrite `last-start.txt` even when they
//! cannot open the data, and must not make it look older than it is.
//!
//! Feature doc: docs/features/01-foundation.md, docs/features/30-packaging-and-updates.md

use std::fs::File;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use timestack_core::channel::{self, Channel, DataMark, Folder};
use timestack_core::update::Version;

/// How many replaced copies of a data folder are kept beside it.
const KEEP: usize = 3;

/// The scratch folder of a test run (`TIMESTACK_DATA_DIR`). Such a run also
/// has secrets of its own, and keeps its backups and what it saves for the
/// person in this folder.
pub fn scratch_dir() -> Option<PathBuf> {
    std::env::var_os("TIMESTACK_DATA_DIR").map(PathBuf::from)
}

/// Where files saved for the person go: Downloads, or the temporary folder
/// without one. A test run saves them in its scratch folder, as a file with
/// the same name may be there.
pub fn downloads() -> PathBuf {
    if let Some(dir) = scratch_dir() {
        return dir;
    }
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(|h| PathBuf::from(h).join("Downloads"))
        .filter(|d| d.is_dir())
        .unwrap_or_else(std::env::temp_dir)
}

/// The data folder: `%LOCALAPPDATA%\TimeStack` (`TimeStack Preview` for a
/// pre-release); a `data` folder beside the program for a portable copy; the
/// package's own folder for the Microsoft Store copy ([`store_dir`]); or
/// `TIMESTACK_DATA_DIR` when set (for tests on a scratch folder). Created
/// when missing.
pub fn data_dir() -> Result<PathBuf> {
    let dir = if let Some(dir) = scratch_dir() {
        dir
    } else if let Some(dir) = store_dir()? {
        dir
    } else if let Some(dir) = portable_dir() {
        dir
    } else {
        system_dir(Channel::current())?
    };
    std::fs::create_dir_all(&dir).with_context(|| format!("cannot create {}", dir.display()))?;
    Ok(dir)
}

/// The Microsoft Store copy's data folder,
/// `%LOCALAPPDATA%\Packages\<package family>\LocalState`: the package's
/// own, kept apart from a copy from GitHub on the same PC, kept across Store
/// updates and removed with the app. `None` when not packaged.
fn store_dir() -> Result<Option<PathBuf>> {
    let Some(family) = timestack_win::package_family() else { return Ok(None) };
    let base = std::env::var_os("LOCALAPPDATA").context("LOCALAPPDATA is not set")?;
    Ok(Some(PathBuf::from(base).join("Packages").join(family).join("LocalState")))
}

/// Whether this is the Microsoft Store copy: it runs from its MSIX package,
/// and the Store installs its updates.
pub fn store() -> bool {
    timestack_win::packaged()
}

/// The program other programs start to reach TimeStack (the jump list): the
/// exe itself, or for the Microsoft Store copy its `timestack` alias, which
/// starts it inside its package.
#[cfg(windows)]
pub fn launcher() -> Option<PathBuf> {
    if store() {
        let base = std::env::var_os("LOCALAPPDATA")?;
        return Some(PathBuf::from(base).join("Microsoft").join("WindowsApps").join("timestack.exe"));
    }
    std::env::current_exe().ok()
}

fn portable_dir() -> Option<PathBuf> {
    std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join("data"))).filter(|d| d.is_dir())
}

/// Whether this is a portable copy: its data folder is beside the program,
/// to be carried to other PCs.
pub fn portable() -> bool {
    scratch_dir().is_none() && !store() && portable_dir().is_some()
}

/// The data folder each system expects for a channel: `%LOCALAPPDATA%\\TimeStack`
/// on Windows, `~/Library/Application Support/TimeStack` on macOS, and
/// `$XDG_DATA_HOME/timestack` (`~/.local/share/timestack`) on Linux; with
/// ` Preview` (`-preview` on Linux) for pre-releases.
fn system_dir(channel: Channel) -> Result<PathBuf> {
    if cfg!(windows) {
        let base = std::env::var_os("LOCALAPPDATA").context("LOCALAPPDATA is not set")?;
        return Ok(PathBuf::from(base).join(channel.folder_name(false)));
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).context("HOME is not set")?;
    if cfg!(target_os = "macos") {
        return Ok(home.join("Library").join("Application Support").join(channel.folder_name(false)));
    }
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(".local").join("share"));
    Ok(data.join(channel.folder_name(true)))
}

/// The database file in the data folder.
pub fn database(dir: &Path) -> PathBuf {
    dir.join("timestack.db")
}

/// What happened to the data folder on start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Carried {
    /// The folder's own data is used.
    Own,
    /// The other channel's data was copied in from this folder.
    Took(PathBuf),
    /// The other channel's data is newer, but its TimeStack is running; it is
    /// taken on a later start.
    OtherRunning,
    /// TimeStack of this channel is already running; nothing was changed.
    Running,
}

/// The start of a run on the system data folder: what happened to the data,
/// and the lock that tells other starts this folder is in use. Keep it until
/// the program ends.
#[derive(Debug)]
pub struct Start {
    /// What happened to the data.
    pub carried: Carried,
    _lock: Option<File>,
}

/// Before the app opens anything in `dir`: takes over the other channel's
/// data when it is the newer copy, then notes this build in `dir`. Only for
/// the system folder (not a portable copy, the Microsoft Store copy, or
/// `TIMESTACK_DATA_DIR`).
///
/// # Errors
/// When the other folder cannot be copied or swapped in; `dir` is then as
/// it was.
pub fn carry_over(dir: &Path) -> Result<Start> {
    if scratch_dir().is_some() || portable() || store() {
        return Ok(Start { carried: Carried::Own, _lock: None });
    }
    let other = system_dir(Channel::current().other())?;
    carry_over_from(dir, &other, Version::current(), jiff::Timestamp::now().as_millisecond())
}

fn folder(dir: &Path) -> Folder {
    if !database(dir).is_file() {
        return Folder::Empty;
    }
    std::fs::read_to_string(dir.join(DataMark::FILE))
        .ok()
        .and_then(|t| DataMark::parse(&t))
        .map_or(Folder::Unmarked, |m| Folder::Marked(DataMark { version: newer(m.version, newest(dir)), at_ms: m.at_ms }))
}

/// The newest build that ever started on the folder's data.
fn newest(dir: &Path) -> Option<Version> {
    std::fs::read_to_string(dir.join(DataMark::NEWEST)).ok().and_then(|t| t.trim().parse().ok())
}

fn newer(a: Version, b: Option<Version>) -> Version {
    match b {
        Some(b) if b > a => b,
        _ => a,
    }
}

/// `dir` with `suffix` added to its name: `TimeStack.lock`.
fn beside(dir: &Path, suffix: &str) -> PathBuf {
    let mut name = dir.file_name().unwrap_or_default().to_os_string();
    name.push(suffix);
    dir.with_file_name(name)
}

/// The `n`th last copy of the data folder before it took the other
/// channel's data: `TimeStack.previous`, `TimeStack.previous-2`…
fn previous(dir: &Path, n: usize) -> PathBuf {
    if n <= 1 { beside(dir, ".previous") } else { beside(dir, &format!(".previous-{n}")) }
}

/// Locks the folder for this run. `None` when another run holds it.
fn lock(dir: &Path) -> Result<Option<File>> {
    let path = beside(dir, ".lock");
    let file = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(&path)
        .with_context(|| format!("cannot open {}", path.display()))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(std::fs::TryLockError::Error(e)) => Err(e).with_context(|| format!("cannot lock {}", path.display())),
    }
}

/// Whether another program has `file` open: Windows refuses to open a file
/// for this program alone while it is. Catches builds from before the lock.
#[cfg(windows)]
fn open_elsewhere(file: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    const ERROR_SHARING_VIOLATION: i32 = 32;
    match std::fs::OpenOptions::new().read(true).share_mode(0).open(file) {
        Ok(_) => false,
        Err(e) => e.raw_os_error() == Some(ERROR_SHARING_VIOLATION),
    }
}

#[cfg(not(windows))]
fn open_elsewhere(_file: &Path) -> bool {
    false
}

fn carry_over_from(dir: &Path, other: &Path, me: Version, now_ms: i64) -> Result<Start> {
    let Some(own_lock) = lock(dir)? else {
        return Ok(Start { carried: Carried::Running, _lock: None });
    };
    if open_elsewhere(&database(dir)) {
        return Ok(Start { carried: Carried::Running, _lock: Some(own_lock) });
    }
    let took = channel::take_other(folder(dir), folder(other), me);
    if took {
        // Held while copying, so the other channel does not start on it half way.
        let other_lock = lock(other)?;
        if other_lock.is_none() || open_elsewhere(&database(other)) {
            // No note: the next start compares the folders again.
            return Ok(Start { carried: Carried::OtherRunning, _lock: Some(own_lock) });
        }
        replace(dir, other)?;
        drop(other_lock);
    }
    std::fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    let mark = DataMark { version: me, at_ms: now_ms };
    std::fs::write(dir.join(DataMark::FILE), mark.to_text()).with_context(|| format!("cannot write in {}", dir.display()))?;
    let top = newer(me, newest(dir));
    let note = format!("{top}\n");
    std::fs::write(dir.join(DataMark::NEWEST), note).with_context(|| format!("cannot write in {}", dir.display()))?;
    let carried = if took { Carried::Took(other.to_owned()) } else { Carried::Own };
    Ok(Start { carried, _lock: Some(own_lock) })
}

/// Puts a copy of `from` in place of `dir`, keeping what `dir` held as its
/// last copy. A start that stopped half way (a crash, a power cut) leaves
/// `dir.incoming` or `dir.outgoing` behind: the copy is made again, and the
/// folder moved out is kept like any other.
fn replace(dir: &Path, from: &Path) -> Result<()> {
    let incoming = beside(dir, ".incoming");
    let outgoing = beside(dir, ".outgoing");
    if incoming.exists() {
        std::fs::remove_dir_all(&incoming).with_context(|| format!("cannot remove {}", incoming.display()))?;
    }
    if outgoing.exists() {
        keep_aside(dir, &outgoing)?;
    }
    if let Err(e) = copy_data(from, &incoming) {
        let _ = std::fs::remove_dir_all(&incoming);
        return Err(e.context(format!("cannot copy {}", from.display())));
    }
    if dir.exists() {
        if holds_data(dir) {
            if let Err(e) = std::fs::rename(dir, &outgoing) {
                let _ = std::fs::remove_dir_all(&incoming);
                return Err(anyhow::Error::from(e).context(format!("cannot move {} aside", dir.display())));
            }
            // When this fails the folder stays as `.outgoing` and is kept on the next take.
            let _ = keep_aside(dir, &outgoing);
        } else if let Err(e) = std::fs::remove_dir_all(dir) {
            let _ = std::fs::remove_dir_all(&incoming);
            return Err(anyhow::Error::from(e).context(format!("cannot remove {}", dir.display())));
        }
    }
    std::fs::rename(&incoming, dir).with_context(|| format!("cannot move the copy to {}", dir.display()))
}

/// Whether the folder holds anything but logs and the note.
fn holds_data(dir: &Path) -> bool {
    match std::fs::read_dir(dir) {
        Ok(entries) => {
            entries.filter_map(std::result::Result::ok).any(|e| e.file_name() != "logs" && e.file_name() != DataMark::FILE)
        }
        Err(_) => true,
    }
}

/// Keeps `from` as the folder's last copy, moving older copies down and
/// removing the one beyond [`KEEP`].
fn keep_aside(dir: &Path, from: &Path) -> Result<()> {
    let last = previous(dir, KEEP);
    if last.exists() {
        std::fs::remove_dir_all(&last).with_context(|| format!("cannot remove {}", last.display()))?;
    }
    for n in (1..KEEP).rev() {
        let slot = previous(dir, n);
        if slot.exists() {
            std::fs::rename(&slot, previous(dir, n + 1)).with_context(|| format!("cannot move {}", slot.display()))?;
        }
    }
    std::fs::rename(from, previous(dir, 1)).with_context(|| format!("cannot keep {}", from.display()))
}

/// Copies a data folder, without its logs and its note.
fn copy_data(from: &Path, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        if name == "logs" || name == DataMark::FILE {
            continue;
        }
        copy_tree(&entry.path(), &to.join(name))?;
    }
    Ok(())
}

fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    if from.is_dir() {
        std::fs::create_dir_all(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            copy_tree(&entry.path(), &to.join(entry.file_name()))?;
        }
    } else {
        std::fs::copy(from, to)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeSet, HashMap};

    use super::*;

    fn v(s: &str) -> Version {
        s.parse().unwrap()
    }

    fn scratch() -> (PathBuf, PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!("timestack-paths-{}", timestack_core::Id::generate().unwrap()));
        std::fs::create_dir_all(&root).unwrap();
        (root.join("TimeStack"), root.join("TimeStack Preview"), root)
    }

    fn put(dir: &Path, name: &str, text: &str) {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join(name), text).unwrap();
    }

    fn read(dir: &Path, name: &str) -> String {
        std::fs::read_to_string(dir.join(name)).unwrap_or_default()
    }

    fn start(dir: &Path, other: &Path, me: &str, at: i64) -> Carried {
        carry_over_from(dir, other, v(me), at).unwrap().carried
    }

    #[test]
    fn updates_carry_the_data_from_release_to_preview_to_release() {
        let (stable, preview, root) = scratch();
        put(&stable, "timestack.db", "release data");
        put(&stable.join("logs"), "timestack.log", "release log");
        put(&stable.join("attachments").join("a"), "file.pdf", "attachment");

        // A release starts: its own data, now noted.
        assert_eq!(start(&stable, &preview, "0.2.1", 10), Carried::Own);
        assert!(read(&stable, DataMark::FILE).starts_with("0.2.1"), "noted");

        // Updated to a preview: it starts from a copy, without the logs.
        assert_eq!(start(&preview, &stable, "0.3.0-beta.1", 20), Carried::Took(stable.clone()));
        assert_eq!(read(&preview, "timestack.db"), "release data");
        assert_eq!(read(&preview.join("attachments").join("a"), "file.pdf"), "attachment", "folders are copied");
        assert!(!preview.join("logs").exists(), "logs stay with their folder");
        assert_eq!(read(&stable, "timestack.db"), "release data", "the release's folder is untouched");
        assert!(!previous(&preview, 1).exists(), "an empty folder is not kept");
        put(&preview, "timestack.db", "preview data");

        // The next preview keeps its own; the release after it continues from it.
        assert_eq!(start(&preview, &stable, "0.3.0-beta.2", 30), Carried::Own);
        assert_eq!(start(&stable, &preview, "0.3.0", 40), Carried::Took(preview.clone()));
        assert_eq!(read(&stable, "timestack.db"), "preview data");
        assert_eq!(read(&previous(&stable, 1), "timestack.db"), "release data", "the replaced copy is kept");
        assert!(!beside(&stable, ".incoming").exists() && !beside(&stable, ".outgoing").exists(), "nothing left half way");
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn an_older_release_keeps_its_own_data() {
        let (stable, preview, root) = scratch();
        put(&stable, "timestack.db", "release data");
        start(&stable, &preview, "0.2.1", 10);
        start(&preview, &stable, "0.3.0-beta.1", 20);
        put(&preview, "timestack.db", "preview data");

        assert_eq!(start(&stable, &preview, "0.2.1", 30), Carried::Own, "a newer build wrote the preview's data");
        assert_eq!(read(&stable, "timestack.db"), "release data");
        assert!(!previous(&stable, 1).exists());
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn nothing_to_take_starts_empty() {
        let (stable, preview, root) = scratch();
        assert_eq!(start(&preview, &stable, "0.3.0-beta.1", 1), Carried::Own);
        assert!(!database(&preview).exists());
        assert!(preview.join(DataMark::FILE).is_file());
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn nothing_is_taken_while_the_other_channel_runs() {
        let (stable, preview, root) = scratch();
        put(&stable, "timestack.db", "release data");
        let running = carry_over_from(&stable, &preview, v("0.2.1"), 10).unwrap();
        assert_eq!(running.carried, Carried::Own);

        // The release runs (holds its lock): the preview waits, and notes nothing.
        assert_eq!(start(&preview, &stable, "0.3.0-beta.1", 20), Carried::OtherRunning);
        assert!(!database(&preview).exists());
        assert!(!preview.join(DataMark::FILE).exists(), "no note, so the next start takes it");

        // Once the release has quit, the preview takes its data.
        drop(running);
        assert_eq!(start(&preview, &stable, "0.3.0-beta.1", 30), Carried::Took(stable.clone()));
        assert_eq!(read(&preview, "timestack.db"), "release data");
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn a_second_start_of_the_same_channel_changes_nothing() {
        let (stable, preview, root) = scratch();
        put(&preview, "timestack.db", "preview data");
        start(&preview, &stable, "0.3.0-beta.1", 10);
        let running = carry_over_from(&stable, &preview, v("0.3.0"), 20).unwrap();
        assert_eq!(running.carried, Carried::Took(preview.clone()));
        let note = read(&stable, DataMark::FILE);

        assert_eq!(start(&stable, &preview, "0.3.0", 30), Carried::Running);
        assert_eq!(read(&stable, DataMark::FILE), note, "the running one's note stays");
        drop(running);
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn a_start_cut_short_while_copying_loses_nothing() {
        let (stable, preview, root) = scratch();
        put(&stable, "timestack.db", "release data");
        start(&stable, &preview, "0.2.1", 10);
        start(&preview, &stable, "0.3.0-beta.1", 20);
        put(&preview, "timestack.db", "preview data");

        // A copy stopped half way, then a power cut while the folders were swapped.
        put(&beside(&stable, ".incoming"), "timestack.db", "half a copy");
        std::fs::rename(&stable, beside(&stable, ".outgoing")).unwrap();

        assert_eq!(start(&stable, &preview, "0.3.0", 30), Carried::Took(preview.clone()));
        assert_eq!(read(&stable, "timestack.db"), "preview data");
        assert_eq!(read(&previous(&stable, 1), "timestack.db"), "release data", "the folder moved out is kept");
        assert!(!beside(&stable, ".incoming").exists() && !beside(&stable, ".outgoing").exists());
        std::fs::remove_dir_all(&root).ok();
    }

    #[cfg(unix)]
    #[test]
    fn a_failed_copy_leaves_the_folder_as_it_was() {
        let (stable, preview, root) = scratch();
        put(&stable, "timestack.db", "release data");
        start(&stable, &preview, "0.2.1", 10);
        start(&preview, &stable, "0.3.0-beta.1", 20);
        put(&preview, "timestack.db", "preview data");
        // A file that cannot be read stops the copy.
        std::os::unix::fs::symlink(root.join("gone"), preview.join("broken")).unwrap();

        assert!(carry_over_from(&stable, &preview, v("0.3.0"), 30).is_err(), "the copy fails");
        assert_eq!(read(&stable, "timestack.db"), "release data", "the folder is as it was");
        assert!(read(&stable, DataMark::FILE).starts_with("0.2.1"), "and its note too");
        assert!(!beside(&stable, ".incoming").exists() && !previous(&stable, 1).exists(), "nothing left beside it");
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn the_last_three_replaced_folders_are_kept() {
        let (stable, preview, root) = scratch();
        put(&stable, "timestack.db", "r0");
        start(&stable, &preview, "0.2.1", 1);
        let mut at = 2;
        for n in 1..=4 {
            start(&preview, &stable, &format!("0.{}.0-beta.1", n + 2), at);
            put(&preview, "timestack.db", &format!("p{n}"));
            start(&stable, &preview, &format!("0.{}.0", n + 2), at + 1);
            put(&stable, "timestack.db", &format!("r{n}"));
            at += 2;
        }
        // Release data r0 to r3 was replaced in turn; the last three stay.
        assert_eq!(read(&previous(&stable, 1), "timestack.db"), "r3");
        assert_eq!(read(&previous(&stable, 2), "timestack.db"), "r2");
        assert_eq!(read(&previous(&stable, 3), "timestack.db"), "r1");
        assert!(!previous(&stable, 4).exists());
        std::fs::remove_dir_all(&root).ok();
    }

    /// What a build from before `newest-build.txt` does on start: notes
    /// itself in `last-start.txt` only, even when it then cannot open the data.
    fn old_build_start(dir: &Path, version: &str, at: i64) {
        put(dir, DataMark::FILE, &format!("{version}\n{at}\n"));
    }

    #[test]
    fn an_older_build_that_could_not_open_the_data_does_not_make_it_look_older() {
        let (stable, preview, root) = scratch();
        put(&stable, "timestack.db", "release data");
        start(&stable, &preview, "0.2.1", 10);
        start(&preview, &stable, "0.3.0-beta.12", 20);
        put(&preview, "timestack.db", "preview data");
        assert_eq!(start(&stable, &preview, "0.3.0", 30), Carried::Took(preview.clone()));
        put(&stable, "timestack.db", "preview data, then 0.3.0");
        assert_eq!(read(&stable, DataMark::NEWEST), "0.3.0\n", "noted");

        // 0.2.1 is installed again: it notes itself and cannot open the data.
        // Then 0.3.0-beta.12 is installed and runs on its own older data.
        old_build_start(&stable, "0.2.1", 40);
        old_build_start(&preview, "0.3.0-beta.12", 50);

        // Back on 0.3.0: its own data stays, with what 0.3.0 wrote.
        assert_eq!(start(&stable, &preview, "0.3.0", 60), Carried::Own);
        assert_eq!(read(&stable, "timestack.db"), "preview data, then 0.3.0");
        // And the next preview still continues from the release.
        assert_eq!(start(&preview, &stable, "0.3.1-beta.1", 70), Carried::Took(stable.clone()));
        assert_eq!(read(&preview, "timestack.db"), "preview data, then 0.3.0");
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn data_a_newer_build_used_is_never_taken_by_an_older_one() {
        let (stable, preview, root) = scratch();
        put(&stable, "timestack.db", "0.3.1 data");
        start(&stable, &preview, "0.3.1", 10);
        // Back to 0.3.0 on the same folder (its database opens), then a preview of 0.3.1.
        start(&stable, &preview, "0.3.0", 20);
        assert_eq!(start(&preview, &stable, "0.3.1-beta.1", 30), Carried::Own, "0.3.1 used that data");
        assert!(!database(&preview).exists());
        std::fs::remove_dir_all(&root).ok();
    }

    /// A test database holds the runs that wrote it, one per line, so a
    /// test can tell which copy is where.
    fn history(dir: &Path) -> Vec<String> {
        read(dir, "timestack.db").lines().map(str::to_owned).collect()
    }

    /// Every run whose writes are in some copy on disk.
    fn kept_runs(stable: &Path, preview: &Path) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        for dir in [stable, preview] {
            for d in std::iter::once(dir.to_owned()).chain((1..=KEEP).map(|n| previous(dir, n))) {
                out.extend(history(&d));
            }
        }
        out
    }

    /// Up to six starts, in any order of updates and downgrades between
    /// releases and previews, each writing to the data it opened: no run's
    /// writes are ever lost, a build never takes data any newer build wrote,
    /// and a folder never takes data whose newest writer is older than its
    /// own's.
    #[test]
    fn any_order_of_updates_and_downgrades_keeps_every_write() {
        let versions = ["0.2.1", "0.3.0-beta.1", "0.3.0-beta.12", "0.3.0", "0.3.1-beta.1", "0.3.1", "0.4.0-beta.1"];
        let mut seed: u64 = 0x5eed_7135_7ac4;
        let mut next = move |n: usize| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            usize::try_from(seed >> 33).unwrap() % n
        };
        for round in 0..400 {
            let (stable, preview, root) = scratch();
            put(&stable, "timestack.db", "first install\n");
            let mut written = BTreeSet::from(["first install".to_owned()]);
            let mut writer = HashMap::from([("first install".to_owned(), v("0.2.0"))]);
            let mut trail = Vec::new();
            for step in 0..=next(6) {
                let me = v(versions[next(versions.len())]);
                trail.push(me.to_string());
                let (dir, other) = if Channel::of(me) == Channel::Stable { (&stable, &preview) } else { (&preview, &stable) };
                let (own_before, other_before) = (history(dir), history(other));
                let carried = start(dir, other, &me.to_string(), i64::try_from(step).unwrap() + 1);
                let now = history(dir);
                // The newest build that wrote any of a copy's data.
                let newest_writer = |h: &[String]| h.iter().map(|r| writer[r]).max();
                match &carried {
                    Carried::Took(_) => {
                        assert_eq!(now, other_before, "round {round} {trail:?}: a whole copy");
                        assert!(
                            newest_writer(&other_before) <= Some(me),
                            "round {round} {trail:?}: never data a newer build wrote"
                        );
                        if let (Some(own), Some(theirs)) = (newest_writer(&own_before), newest_writer(&other_before)) {
                            assert!(theirs >= own, "round {round} {trail:?}: never data from older builds over newer");
                        }
                    }
                    Carried::Own => assert_eq!(now, own_before, "round {round} {trail:?}: its own data"),
                    other => panic!("round {round} {trail:?}: {other:?}"),
                }
                // The run writes to the data it opened.
                let run = format!("run {step} by {me}");
                let mut text: String = now.iter().map(|r| format!("{r}\n")).collect();
                text.push_str(&run);
                text.push('\n');
                put(dir, "timestack.db", &text);
                written.insert(run.clone());
                writer.insert(run, me);

                assert_eq!(kept_runs(&stable, &preview), written, "round {round} {trail:?}: every write is in some copy");
            }
            std::fs::remove_dir_all(&root).ok();
        }
    }
}
