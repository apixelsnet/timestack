//! The updater: checks the release address (or a folder, for tests) once a
//! day, offers or installs a newer signed release, and swaps the program by
//! rename: `timestack.new.exe` is checked (signed size and SHA-256, then its
//! own `--version`), the running program becomes `timestack.previous.exe`,
//! and the new one takes its name. The next start deletes the previous one.
//! Settings, mail and calendars (the data folder) are never touched.
//!
//! Feature doc: docs/features/30-packaging-and-updates.md

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use timestack_core::update::{
    self, MANIFEST_NAME, MAX_MANIFEST_BYTES, MAX_NOTES_BYTES, MAX_SIGNATURE_BYTES, NOTES_NAME, NOTES_SIGNATURE_NAME, NoteLine,
    Release, ReleaseNotes, ReleaseUrl, SIGNATURE_NAME, Version,
};
use timestack_store::Store;

/// Where release files come from.
enum Source {
    Url(ReleaseUrl),
    Folder(PathBuf),
}

/// A newer release on offer.
#[derive(Clone, Debug, Serialize)]
pub struct Offer {
    /// Its version.
    pub version: String,
    /// What's new: up to six changes with their headings.
    pub notes: Vec<NoteLine>,
    /// Changes not shown.
    pub more: usize,
    /// The full changelog on the project page, when known.
    pub changelog: Option<String>,
}

/// What Settings › About shows.
#[derive(Clone, Debug, Serialize)]
pub struct Status {
    /// Whether this build can update.
    pub available: bool,
    /// This version.
    pub current: String,
    /// A newer release found by the last check.
    pub offer: Option<Offer>,
    /// The last check (Unix ms).
    pub checked: Option<i64>,
}

fn key() -> Result<&'static str, String> {
    update::PUBLIC_KEY
        .filter(|k| !k.trim().is_empty())
        .ok_or_else(|| "Updates are not set up in this build of TimeStack.".to_owned())
}

fn source(from: Option<&Path>) -> Result<Source, String> {
    match from {
        Some(f) => Ok(Source::Folder(f.to_owned())),
        None => update::RELEASE_URL
            .ok_or_else(|| "Updates are not set up in this build of TimeStack.".to_owned())
            .and_then(|u| ReleaseUrl::parse(u).map_err(|e| e.to_string()))
            .map(Source::Url),
    }
}

async fn fetch(src: &Source, name: &str, max: u64) -> Result<Vec<u8>, String> {
    let data = match src {
        Source::Folder(dir) => std::fs::read(dir.join(name)).map_err(|e| format!("{name}: {e}"))?,
        Source::Url(url) => {
            let http = reqwest::Client::builder().timeout(Duration::from_secs(120)).build().map_err(|e| e.to_string())?;
            let mut resp = http
                .get(url.file(name))
                .header(reqwest::header::USER_AGENT, concat!("TimeStack/", env!("CARGO_PKG_VERSION")))
                .send()
                .await
                .map_err(|e| format!("The release address cannot be reached: {e}"))?;
            if !resp.status().is_success() {
                return Err(format!("The release address answered {} for {name}.", resp.status().as_u16()));
            }
            // Stopped at the limit while reading, not after: a release
            // address that sends more cannot fill the memory.
            if resp.content_length().is_some_and(|n| n > max) {
                return Err(format!("{name} is too large."));
            }
            let mut data = Vec::new();
            while let Some(chunk) = resp.chunk().await.map_err(|e| e.to_string())? {
                if u64::try_from(data.len().saturating_add(chunk.len())).unwrap_or(u64::MAX) > max {
                    return Err(format!("{name} is too large."));
                }
                data.extend_from_slice(&chunk);
            }
            data
        }
    };
    if u64::try_from(data.len()).unwrap_or(u64::MAX) > max {
        return Err(format!("{name} is too large."));
    }
    Ok(data)
}

async fn release(src: &Source) -> Result<Release, String> {
    let manifest = fetch(src, MANIFEST_NAME, MAX_MANIFEST_BYTES as u64).await?;
    let sig = fetch(src, SIGNATURE_NAME, MAX_SIGNATURE_BYTES as u64).await?;
    Release::verify(&manifest, &String::from_utf8_lossy(&sig), key()?).map_err(|e| e.to_string())
}

fn offer_of(version: Version, notes: Option<&str>) -> Offer {
    let (shown, more) = notes.and_then(|t| ReleaseNotes::parse(t, version)).map(|n| n.summary(6)).unwrap_or_default();
    let changelog = update::RELEASE_URL
        .and_then(|u| ReleaseUrl::parse(u).ok())
        .and_then(|u| u.project_page())
        .map(|p| format!("{p}/blob/main/CHANGELOG.md"));
    Offer { version: version.to_string(), notes: shown, more, changelog }
}

/// Whether `version` may be offered: newer than this build, and for a
/// pre-release only with Get preview builds on (Settings › About) or when this
/// build is a pre-release itself.
fn wanted(store: &Store, version: Version) -> bool {
    let current = Version::current();
    let previews = store.settings().ok().and_then(|s| s.get("beta").and_then(serde_json::Value::as_bool)).unwrap_or(false);
    version > current && (!version.is_pre() || previews || current.is_pre())
}

/// Checks for a newer release and records the result. `None`: up to date.
pub async fn check(store: &std::sync::Mutex<Store>, from: Option<&Path>) -> Result<Option<Offer>, String> {
    if crate::paths::store() {
        return Err(STORE_UPDATES.to_owned());
    }
    let src = source(from)?;
    let r = release(&src).await?;
    let now = jiff::Timestamp::now().as_millisecond().to_string();
    let put = |k: &str, v: Option<&str>| {
        store.lock().map_err(|_| "The database is not available.".to_owned())?.set_meta(k, v).map_err(|e| e.to_string())
    };
    put("update:checked", Some(&now))?;
    let wanted = wanted(&*store.lock().map_err(|_| "The database is not available.".to_owned())?, r.version);
    if !wanted {
        put("update:version", None)?;
        put("update:notes", None)?;
        return Ok(None);
    }
    let notes = match (
        fetch(&src, NOTES_NAME, MAX_NOTES_BYTES as u64).await,
        fetch(&src, NOTES_SIGNATURE_NAME, MAX_SIGNATURE_BYTES as u64).await,
    ) {
        (Ok(n), Ok(s)) => ReleaseNotes::verify(&n, &String::from_utf8_lossy(&s), key()?, r.version).ok(),
        _ => None,
    };
    put("update:version", Some(&r.version.to_string()))?;
    put("update:notes", notes.as_deref())?;
    Ok(Some(offer_of(r.version, notes.as_deref())))
}

/// What the Microsoft Store copy says when asked to update itself.
const STORE_UPDATES: &str = "The Microsoft Store keeps this copy of TimeStack up to date.";

/// Whether this copy updates itself: it has the update key and address, and
/// is not the Microsoft Store copy, which the Store updates.
fn self_updating() -> bool {
    update::is_available() && !crate::paths::store()
}

/// The recorded state.
pub fn status(store: &Store) -> Status {
    let version =
        store.meta("update:version").ok().flatten().and_then(|v| v.parse::<Version>().ok()).filter(|v| wanted(store, *v));
    let notes = store.meta("update:notes").ok().flatten();
    Status {
        available: self_updating(),
        current: Version::current().to_string(),
        offer: version.map(|v| offer_of(v, notes.as_deref())),
        checked: store.meta("update:checked").ok().flatten().and_then(|v| v.parse().ok()),
    }
}

fn program() -> Result<PathBuf, String> {
    std::env::current_exe().map_err(|e| e.to_string())
}

fn sibling(exe: &Path, name: &str) -> PathBuf {
    exe.with_file_name(name)
}

/// Downloads, checks and puts the newer release in place. Returns its version.
pub async fn install(from: Option<&Path>) -> Result<Version, String> {
    if crate::paths::store() {
        return Err(STORE_UPDATES.to_owned());
    }
    let src = source(from)?;
    let r = release(&src).await?;
    if r.version <= Version::current() {
        return Err(format!("TimeStack {} is up to date.", Version::current()));
    }
    let data = fetch(&src, &r.file, r.size).await?;
    r.check_program(&data).map_err(|e| e.to_string())?;
    let exe = program()?;
    let new = sibling(&exe, "timestack.new.exe");
    let previous = sibling(&exe, "timestack.previous.exe");
    std::fs::write(&new, &data).map_err(|e| {
        format!("The program folder cannot be written ({e}). Replace timestack.exe by hand with the new version.")
    })?;
    let said = std::process::Command::new(&new)
        .arg("--version")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_default();
    if said != format!("TimeStack {}", r.version) {
        let _ = std::fs::remove_file(&new);
        return Err(format!("The new program says “{said}”, not TimeStack {}; nothing was replaced.", r.version));
    }
    let _ = std::fs::remove_file(&previous);
    std::fs::rename(&exe, &previous).map_err(|e| format!("The program cannot be moved aside: {e}"))?;
    if let Err(e) = std::fs::rename(&new, &exe) {
        let _ = std::fs::rename(&previous, &exe);
        return Err(format!("The new program cannot be put in place: {e}"));
    }
    Ok(r.version)
}

/// Starts the updated program and quits this one.
pub fn relaunch(app: &AppHandle) {
    if let Ok(exe) = program() {
        let _ = std::process::Command::new(exe).arg("--after-update").spawn();
    }
    app.exit(0);
}

/// Deletes the program an update left aside, retrying while it is in use.
pub fn remove_previous() {
    let Ok(exe) = program() else { return };
    let previous = sibling(&exe, "timestack.previous.exe");
    if !previous.exists() {
        return;
    }
    std::thread::spawn(move || {
        for _ in 0..60 {
            if std::fs::remove_file(&previous).is_ok() || !previous.exists() {
                return;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    });
}

/// Checks once a day (2 minutes after start at the earliest); with Install
/// automatically, installs when no event is going on; with Ask, tells the
/// window and shows a notification.
pub fn start(app: AppHandle) {
    if !self_updating() {
        return;
    }
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(120)).await;
        loop {
            daily(&app).await;
            tokio::time::sleep(Duration::from_secs(30 * 60)).await;
        }
    });
}

async fn daily(app: &AppHandle) {
    use tauri::Manager;
    let state = app.state::<crate::app::AppState>();
    let mode = crate::sync::with_store(app, |s| s.settings())
        .ok()
        .and_then(|v| v.get("updates").and_then(|u| u.as_str().map(str::to_owned)))
        .unwrap_or_else(|| "ask".to_owned());
    let last: i64 =
        crate::sync::with_store(app, |s| s.meta("update:checked")).ok().flatten().and_then(|v| v.parse().ok()).unwrap_or(0);
    if mode == "off" || jiff::Timestamp::now().as_millisecond() - last < update::CHECK_EVERY_MS {
        return;
    }
    // A check can end in a notification: it waits for the end of the Do not disturb hours.
    if mode != "install" && crate::notices::quiet(app) {
        return;
    }
    match check(&state.store, None).await {
        Ok(Some(offer)) if mode == "install" && !busy(app) => match install(None).await {
            Ok(_) => relaunch(app),
            Err(e) => tracing::warn!("update {}: {e}", offer.version),
        },
        Ok(Some(offer)) => {
            let _ = app.emit("update-available", &offer);
            crate::reminders::notify_update(app, &offer.version);
        }
        Ok(None) => {}
        Err(e) => tracing::warn!("update check: {e}"),
    }
}

/// An event is going on now.
fn busy(app: &AppHandle) -> bool {
    let now = jiff::ZonedDateTime::now();
    let minute = u16::try_from(now.hour() * 60 + now.minute()).unwrap_or(0);
    crate::sync::with_store(app, |s| s.items_between(now.date(), now.date()))
        .unwrap_or_default()
        .iter()
        .any(|it| it.start.zip(it.end).is_some_and(|(a, b)| a <= minute && minute < b))
}

/// `timestack update [--check] [--from <folder>]`.
pub fn cli(args: &[String], store: &std::sync::Mutex<Store>) -> anyhow::Result<()> {
    let from = args.iter().position(|a| a == "--from").and_then(|i| args.get(i + 1)).map(PathBuf::from);
    let only_check = args.iter().any(|a| a == "--check");
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
    rt.block_on(async {
        match check(store, from.as_deref()).await.map_err(anyhow::Error::msg)? {
            None => println!("TimeStack {} is up to date.", Version::current()),
            Some(o) if only_check => println!("TimeStack {} is available.", o.version),
            Some(_) => {
                let v = install(from.as_deref()).await.map_err(anyhow::Error::msg)?;
                println!("Updated to TimeStack {v}. Start TimeStack again to use it.");
            }
        }
        anyhow::Ok(())
    })
}
