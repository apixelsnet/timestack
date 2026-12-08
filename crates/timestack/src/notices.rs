//! Every notification TimeStack shows, each with the sound chosen for its
//! kind, and new email gathered into fewer of them
//! (`timestack_core::mailnotify`).
//!
//! Feature doc: docs/features/26-reminders.md

use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

use tauri::{AppHandle, Manager};
use timestack_core::mailnotify::{self, NewMail, Waiting};
use timestack_core::sounds::{self, Event};
use timestack_core::{Id, now_ms};

use crate::app::AppState;
use crate::sync::with_store;

/// A notification.
pub struct Notice<'a> {
    /// Its kind, which has a sound.
    pub event: Event,
    /// Its first line.
    pub title: &'a str,
    /// Its second line.
    pub line: &'a str,
    /// The link opened by clicking it.
    pub open: &'a str,
    /// Its buttons: their labels and links.
    pub actions: &'a [(&'a str, &'a str)],
}

/// Shows a notification.
pub fn show(app: &AppHandle, n: &Notice<'_>) {
    #[cfg(windows)]
    {
        use timestack_core::links;
        use timestack_core::sounds::Sound;
        use timestack_win::toast::{self, Audio};

        let settings = with_store(app, |s| s.settings()).unwrap_or_default();
        let sound = sounds::chosen(&settings, n.event);
        // What it opens, in this copy and not in another one on the PC.
        let store = crate::paths::store();
        let open = links::own(n.open, store);
        let actions: Vec<_> = n.actions.iter().map(|&(label, link)| (label, links::own(link, store))).collect();
        let actions: Vec<toast::Action<'_>> = actions.iter().map(|(label, link)| (*label, link.as_ref())).collect();
        let xml = |audio| toast::xml(n.title, n.line, &open, &actions, audio);
        // Without its file, the sound of Windows plays.
        let own = (sound == Sound::Own).then(|| own_file(app, n.event)).filter(|f| f.is_file());
        let normal = xml(match sound {
            Sound::Silent => Audio::Silent,
            Sound::Windows(name) => Audio::Windows(name),
            Sound::Default | Sound::Own => Audio::Default,
        });
        let silent = xml(Audio::Silent);
        let _ = app.run_on_main_thread(move || {
            let shown = match &own {
                Some(file) => toast::show_with_file(&normal, &silent, file),
                None => toast::show(&normal),
            };
            if let Err(e) = shown {
                tracing::warn!("notification: {e}");
            }
        });
    }
    #[cfg(not(windows))]
    {
        // The link, the buttons and the sound are only for Windows.
        let _ = (n.event, n.open, n.actions);
        let (title, line) = (n.title.to_owned(), n.line.to_owned());
        let _ = app.run_on_main_thread(move || {
            #[cfg(target_os = "linux")]
            let shown = timestack_linux::notify(&title, &line);
            #[cfg(target_os = "macos")]
            let shown = timestack_mac::notify(&title, &line);
            #[cfg(not(any(target_os = "linux", target_os = "macos")))]
            let shown: Result<(), String> = Err(format!("{title}: {line}"));
            if let Err(e) = shown {
                tracing::warn!("notification: {e}");
            }
        });
    }
}

/// Whether it is between the Do not disturb hours now.
pub fn quiet(app: &AppHandle) -> bool {
    let s = app.state::<AppState>().agent_settings();
    let now = jiff::ZonedDateTime::now();
    let minute = u16::try_from(i32::from(now.hour()) * 60 + i32::from(now.minute())).unwrap_or(0);
    s.quiet && timestack_core::reminders::in_quiet(minute, s.quiet_from, s.quiet_to)
}

// ------------------------------------------------------------ sounds

/// Where the person's own sound for a kind of notification is kept.
fn own_file(app: &AppHandle, event: Event) -> PathBuf {
    app.state::<AppState>().data_dir.join("sounds").join(format!("{}.wav", event.name()))
}

/// What Settings › Notifications needs to know about sounds.
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnSounds {
    /// Whether sound files can be chosen: Windows has to tell when Do Not
    /// Disturb is on, which versions before Windows 11 24H2 do not.
    can: bool,
    /// The kinds of notification that have a file.
    kept: Vec<&'static str>,
}

/// Reads [`OwnSounds`].
pub fn own_sounds(app: &AppHandle) -> OwnSounds {
    #[cfg(windows)]
    let can = timestack_win::toast::tells_do_not_disturb();
    #[cfg(not(windows))]
    let can = false;
    OwnSounds { can, kept: Event::ALL.into_iter().filter(|e| own_file(app, *e).is_file()).map(Event::name).collect() }
}

/// Keeps a copy of a sound file for a kind of notification, so it plays also
/// when the file it came from is gone; without `data`, removes the copy.
///
/// # Errors
/// When the file is not a short, plain .wav file, or cannot be written.
pub fn keep_own(app: &AppHandle, event: Event, data: Option<&[u8]>) -> Result<(), String> {
    let path = own_file(app, event);
    let failed = |e: std::io::Error| format!("The sound could not be saved: {e}");
    let Some(data) = data else {
        return match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(failed(e)),
            _ => Ok(()),
        };
    };
    sounds::check_wav(data).map_err(|e| e.to_string())?;
    // Written beside it first, so a failed save leaves the sound there was.
    let new = path.with_extension("new");
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(failed)?;
    }
    std::fs::write(&new, data).and_then(|()| std::fs::rename(&new, &path)).map_err(failed)
}

/// Shows a notification of a kind, to hear its sound.
pub fn test(app: &AppHandle, event: Event) {
    let title = match event {
        Event::Reminder => "Event reminder",
        Event::Mail => "New email",
        Event::FollowUp => "No reply yet",
        Event::Digest => "Morning digest",
        Event::Update => "TimeStack update",
    };
    show(app, &Notice { event, title, line: "This is a test.", open: "timestack://today", actions: &[] });
}

// ------------------------------------------------------------ new email

static WAITING: Mutex<Waiting> = Mutex::new(Waiting::new());
/// Wakes the loop when email was added.
static ADDED: LazyLock<tokio::sync::Notify> = LazyLock::new(tokio::sync::Notify::new);

/// Announces new email, soon or with what comes after it.
pub fn new_mail(mail: Vec<NewMail>) {
    if mail.is_empty() {
        return;
    }
    if let Ok(mut w) = WAITING.lock() {
        w.add(mail, now_ms());
    }
    ADDED.notify_one();
}

/// Starts the loop that announces new email. It sleeps while nothing waits.
pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            let every = mailnotify::every_ms(&with_store(&app, |s| s.settings()).unwrap_or_default());
            let due = WAITING.lock().ok().and_then(|w| w.due_in(now_ms(), every));
            match due {
                None => ADDED.notified().await,
                Some(0) => announce(&app),
                // Not all at once: the setting can change, and the PC can sleep.
                Some(ms) => tokio::time::sleep(Duration::from_millis(u64::try_from(ms).unwrap_or(0).min(20_000))).await,
            }
        }
    });
}

/// Whether an email is still unread in the inbox: it can have been read, moved
/// or deleted meanwhile, here, by a rule or on another device.
fn still_new(app: &AppHandle, id: &Id) -> bool {
    with_store(app, |s| s.message(id)).map_or(true, |m| m.is_some_and(|m| m.unread && !m.muted && m.folder == "inbox"))
}

fn announce(app: &AppHandle) {
    let mail = WAITING.lock().map(|mut w| w.take()).unwrap_or_default();
    // Do not disturb can have started while it waited.
    if quiet(app) {
        return;
    }
    let mail: Vec<NewMail> = mail.into_iter().filter(|m| still_new(app, &m.id)).collect();
    let count = mail.len();
    let Some(notice) = mailnotify::notice(mail) else { return };
    let (title, line, open) = match &notice {
        mailnotify::Notice::One(m) => {
            let subject = if m.subject.trim().is_empty() { crate::lang::t("(No subject)") } else { m.subject.clone() };
            (m.from.clone(), subject, format!("timestack://mail/{}", m.id))
        }
        mailnotify::Notice::Many { total, from, .. } => (many_title(*total), from_line(from), "timestack://inbox".to_owned()),
    };
    show(app, &Notice { event: Event::Mail, title: &title, line: &line, open: &open, actions: &[] });
    tracing::info!(count, "new email announced");
    if let Ok(mut w) = WAITING.lock() {
        w.shown(now_ms());
    }
}

/// "5 new emails", "999+ new emails", in the language shown.
fn many_title(total: usize) -> String {
    let count = if total > mailnotify::MOST { format!("{}+", mailnotify::MOST) } else { total.to_string() };
    let n = i64::try_from(total).unwrap_or(i64::MAX);
    crate::lang::tn(n, "{count} new email", "{count} new emails", &[("count", &count)])
}

/// "From Sam Lee, Kim Park and 2 others", in the language shown.
fn from_line(names: &[String]) -> String {
    use crate::lang;
    match names {
        [a] => lang::tv("From {a}", &[("a", a)]),
        [a, b] => lang::tv("From {a} and {b}", &[("a", a), ("b", b)]),
        [a, b, c] => lang::tv("From {a}, {b} and {c}", &[("a", a), ("b", b), ("c", c)]),
        [a, b, rest @ ..] => lang::tn(
            i64::try_from(rest.len()).unwrap_or(i64::MAX),
            "From {a}, {b} and {n} other",
            "From {a}, {b} and {n} others",
            &[("a", a), ("b", b)],
        ),
        [] => String::new(),
    }
}
