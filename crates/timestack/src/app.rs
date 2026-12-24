//! The app: tray icon, window, single instance and start with Windows.
//!
//! One process holds the tray and, while it is open, the window. The window's
//! web view is created when it opens and destroyed when it closes, so the
//! tray alone stays small; "Keep window ready" hides it instead.
//!
//! Feature doc: docs/features/02-agent-and-cli.md, docs/features/03-window-shell.md

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Mutex;

use anyhow::Result;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_autostart::ManagerExt;
use timestack_core::settings::{AgentSettings, OnClose, StartMode};
use timestack_store::Store;
use tracing_appender::non_blocking::WorkerGuard;

use crate::{commands, paths, startup};

/// Label of the one window.
pub const MAIN: &str = "main";

/// State shared by the commands.
pub struct AppState {
    /// The database.
    pub store: Mutex<Store>,
    /// The data folder.
    pub data_dir: PathBuf,
    /// Passwords and tokens.
    pub secrets: Box<dyn timestack_os::Secrets>,
    /// Access tokens in memory, by account ID, with when they end (Unix ms).
    pub tokens: Mutex<std::collections::HashMap<String, (String, i64)>>,
    /// The app lock (docs/features/36-app-lock.md).
    pub lock: crate::lock::Lock,
    /// The shared HTTP clients.
    pub http: crate::net::Http,
}

#[cfg(windows)]
fn system_secrets() -> Box<dyn timestack_os::Secrets> {
    Box::new(timestack_win::CredentialManager)
}

#[cfg(target_os = "linux")]
fn system_secrets() -> Box<dyn timestack_os::Secrets> {
    Box::new(timestack_linux::SystemSecrets)
}

#[cfg(target_os = "macos")]
fn system_secrets() -> Box<dyn timestack_os::Secrets> {
    Box::new(timestack_mac::SystemSecrets)
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
fn system_secrets() -> Box<dyn timestack_os::Secrets> {
    Box::new(timestack_os::MemorySecrets::default())
}

/// Where passwords, tokens and keys are kept. A test run on a scratch folder
/// has its own, named after that folder: it never reads, replaces or removes
/// the real ones.
pub(crate) fn secrets() -> Box<dyn timestack_os::Secrets> {
    let system = system_secrets();
    let Some(dir) = crate::paths::scratch_dir() else { return system };
    let hash = <sha2::Sha256 as sha2::Digest>::digest(dir.to_string_lossy().as_bytes());
    let scope = hash.iter().take(8).map(|b| format!("{b:02x}")).collect();
    Box::new(timestack_os::ScopedSecrets::new(system, scope))
}

impl AppState {
    /// The agent settings as saved now.
    pub fn agent_settings(&self) -> AgentSettings {
        self.store.lock().ok().and_then(|s| s.settings().ok()).map(|v| AgentSettings::from_json(&v)).unwrap_or_default()
    }
}

pub fn run(args: &[String]) -> ExitCode {
    let dir = match paths::data_dir() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("timestack: {e:#}");
            return ExitCode::FAILURE;
        }
    };
    // Before the log or the database opens a file in the folder.
    // Held until the program ends: it tells other starts the folder is in use.
    let carried = paths::carry_over(&dir);
    let _log = init_logging(&dir);
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "start");
    let _in_use = match carried {
        Ok(begun) => {
            match &begun.carried {
                paths::Carried::Took(from) => tracing::info!("data taken over from {}", from.display()),
                paths::Carried::OtherRunning => {
                    tracing::info!("the other channel's TimeStack is running; its data is taken over on a later start");
                }
                paths::Carried::Own | paths::Carried::Running => {}
            }
            Some(begun)
        }
        Err(e) => {
            tracing::warn!("data of the other channel not taken over: {e:#}");
            None
        }
    };
    match start(args, dir) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            tracing::error!("{e:#}");
            timestack_win::show_error("TimeStack", &start_failed(&e));
            ExitCode::FAILURE
        }
    }
}

/// What to tell someone when TimeStack cannot start. Data from a newer
/// TimeStack (after going back to an older version) is left as it is.
fn start_failed(e: &anyhow::Error) -> String {
    let too_new = e
        .chain()
        .any(|c| matches!(c.downcast_ref::<timestack_store::StoreError>(), Some(timestack_store::StoreError::TooNew(_))));
    if too_new {
        return "Your data was last used by a newer version of TimeStack, so this version cannot open it. \
                Nothing has been changed. Install the newer version again to go on using it."
            .to_owned();
    }
    format!("TimeStack could not start.\n\n{e:#}")
}

fn init_logging(dir: &Path) -> Option<WorkerGuard> {
    let appender = tracing_appender::rolling::Builder::new()
        .rotation(tracing_appender::rolling::Rotation::DAILY)
        .filename_prefix("timestack")
        .filename_suffix("log")
        .max_log_files(7)
        .build(dir.join("logs"))
        .ok()?;
    let (writer, guard) = tracing_appender::non_blocking(appender);
    let filter = tracing_subscriber::EnvFilter::try_from_env("TIMESTACK_LOG")
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    tracing_subscriber::fmt().with_writer(writer).with_ansi(false).with_env_filter(filter).try_init().ok()?;
    Some(guard)
}

/// The argument the package's COM server entry starts TimeStack with
/// (`build/msix/AppxManifest.xml`).
const WIDGET_SERVER: &str = "-RegisterProcessAsComServer";

fn start(args: &[String], dir: PathBuf) -> Result<()> {
    let by_windows = args.iter().any(|a| a == "--autostart") || timestack_win::launched_at_startup();
    let start_uri = args.iter().position(|a| a == "--uri").and_then(|i| args.get(i + 1)).cloned();
    // The Widgets board starts the Store copy this way when it is not running:
    // it serves the card from the tray, with no window.
    let tray_only = args.iter().any(|a| a == "--tray" || a == WIDGET_SERVER);
    // Started by a person (not by Windows, the tray switch or a link): the
    // window opens at once and shows how opening the data goes.
    let asked = !tray_only && start_uri.is_none() && !by_windows;
    let begin = Begin { dir, by_windows, asked, tray_only, start_uri };

    #[cfg(windows)]
    if let Err(e) = timestack_win::jumplist::set_app_id() {
        tracing::warn!("app ID: {e}");
    }
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            // This copy serves the card already.
            if argv.iter().any(|a| a == WIDGET_SERVER) {
                return;
            }
            if let Some(uri) = argv.iter().position(|a| a == "--uri").and_then(|i| argv.get(i + 1)) {
                handle_uri(app, uri);
                return;
            }
            let quick = argv.iter().any(|a| a == "--quick-add");
            show_window(app, quick.then_some("quick"));
        }))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                        show_window(app, Some("quick"));
                    }
                })
                .build(),
        )
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec!["--autostart"])))
        .manage(startup::Startup::default())
        .invoke_handler(guarded(tauri::generate_handler![
            startup::startup_status,
            crate::lock::lock_status,
            crate::lock::lock_now,
            crate::lock::unlock,
            crate::lock::lock_verify,
            commands::bootstrap,
            commands::ready,
            commands::language_shown,
            commands::windows_languages,
            commands::windows_accent,
            commands::items_between,
            commands::open_tasks,
            commands::save_item,
            commands::free_busy,
            commands::delete_item,
            commands::search_items,
            commands::parse_quick,
            commands::quick_add,
            commands::new_id,
            commands::save_space,
            commands::delete_space,
            commands::reorder_spaces,
            commands::save_calendar,
            commands::save_settings,
            commands::reset_settings,
            commands::save_habit,
            commands::delete_habit,
            commands::save_focus,
            commands::save_focus_run,
            commands::taskbar_badge,
            commands::done_tasks,
            commands::save_countdown,
            commands::delete_countdown,
            commands::open_link,
            commands::open_data_folder,
            commands::accounts,
            commands::add_caldav,
            commands::add_ics,
            commands::import_ics,
            commands::remove_account,
            commands::mail_removed,
            commands::mail_removed_delete,
            commands::sync_now,
            commands::sync_one,
            commands::set_manual_sync,
            commands::sign_in,
            commands::sign_in_again,
            commands::test_reminder,
            commands::own_sounds,
            commands::keep_own_sound,
            commands::test_sound,
            commands::add_imap,
            commands::set_aliases,
            commands::mail_list,
            commands::mail_folder_counts,
            commands::mail_own_folders,
            commands::mail_unread_count,
            commands::mail_folder_new,
            commands::mail_folder_rename,
            commands::mail_folder_delete,
            commands::mail_needs,
            commands::mail_body,
            commands::mail_action,
            commands::mail_move_back,
            commands::mail_read_all,
            commands::mail_mark,
            commands::mail_send,
            commands::mail_unsend,
            commands::mail_draft_save,
            commands::mail_draft_open,
            commands::mail_draft_delete,
            commands::mail_outbox,
            commands::mail_send_now,
            commands::mail_attachment,
            commands::mail_attachment_preview,
            commands::mail_to_task,
            commands::mail_folders,
            commands::open_url,
            commands::mail_invite,
            commands::mail_unsubscribe,
            commands::mail_auto_reply,
            commands::mirror_calendar,
            commands::mirror_now,
            commands::export_ics,
            commands::import_tasks,
            commands::task_sync_accounts,
            commands::stop_task_sync,
            commands::backup_status,
            commands::backup_now,
            commands::backup_password,
            commands::backup_restore,
            commands::mail_storage,
            commands::mail_free_space,
            commands::mail_older_count,
            commands::mail_older_start,
            commands::mail_older_stop,
            commands::mail_older_status,
            commands::import_mail,
            commands::import_mail_path,
            commands::thunderbird_scan,
            commands::update_status,
            commands::update_check,
            commands::update_install,
            commands::ai_key,
            commands::ai_has_key,
            commands::ai_check,
            commands::ai_preview,
            commands::ai_email,
            commands::ai_plans,
            commands::ai_draft,
            commands::ai_do,
            commands::program_path,
            commands::export_settings,
            commands::import_settings,
            commands::people_list,
            commands::person_save,
            commands::person_delete,
            commands::people_import,
            commands::contact_sync_start,
            commands::contact_sync_stop,
            commands::people_export,
            commands::people_suggest,
            commands::follow_ups,
            commands::follow_up_done,
            commands::pgp_keys,
            commands::pgp_create,
            commands::pgp_import,
            commands::pgp_export,
            commands::pgp_delete,
            commands::pgp_key_info,
            commands::pgp_recipients,
            commands::pgp_autocrypt_key,
        ]))
        .setup(move |app| {
            build_tray(app.handle())?;
            if begin.asked {
                show_window(app.handle(), None);
            }
            let handle = app.handle().clone();
            std::thread::Builder::new().name("open-data".into()).spawn(move || open_data(&handle, begin))?;
            Ok(())
        })
        .build(context())?;

    app.run(|app, event| match event {
        // Closing the last window keeps TimeStack in the tray; Quit passes a code.
        RunEvent::ExitRequested { api, code: None, .. } => api.prevent_exit(),
        RunEvent::Exit => crate::focus::pause(app),
        // While the data is still opening, the window just closes; TimeStack stays in the tray.
        RunEvent::WindowEvent { label, event: WindowEvent::CloseRequested { api, .. }, .. }
            if app.try_state::<AppState>().is_some() =>
        {
            // The window goes away at once; what closing does comes from the settings in the
            // database, which a sync may be using, so they are read off the window's thread.
            api.prevent_close();
            if let Some(w) = app.get_webview_window(&label) {
                let _ = w.hide();
            }
            let app = app.clone();
            std::thread::spawn(move || {
                crate::lock::lock_if_on(&app);
                let s = app.state::<AppState>().agent_settings();
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || {
                    if s.on_close == OnClose::Quit {
                        handle.exit(0);
                    } else if !s.keep_ready
                        && let Some(w) = handle.get_webview_window(&label)
                        && !w.is_visible().unwrap_or(true)
                    {
                        // Not kept ready: the web view ends, so the tray alone stays small.
                        let _ = w.destroy();
                    }
                });
            });
        }
        _ => {}
    });
    Ok(())
}

/// How this start was asked for.
struct Begin {
    dir: PathBuf,
    by_windows: bool,
    asked: bool,
    tray_only: bool,
    start_uri: Option<String>,
}

/// Opens the data on its own thread, telling the page and the tray icon how a
/// long upgrade goes, then starts everything that needs it
/// (docs/features/03-window-shell.md).
fn open_data(app: &AppHandle, begin: Begin) {
    let startup = app.state::<startup::Startup>();
    let tip = |s: &startup::Status| {
        if let Some(tray) = app.tray_by_id("main") {
            let _ = tray.set_tooltip(Some(s.tooltip()));
        }
    };
    let secrets = secrets();
    let mut shown = String::new();
    let opened = crate::db::open_watched(&paths::database(&begin.dir), secrets.as_ref(), true, !paths::portable(), &mut |u| {
        let status = startup::Status::from(u);
        let text = status.tooltip();
        if text != shown {
            if shown.is_empty() {
                tracing::info!("upgrading the database");
            }
            tip(&status);
            shown = text;
        }
        startup.set(status);
    });
    let opened = opened.and_then(|store| {
        let raw = store.settings()?;
        let settings = AgentSettings::from_json(&raw);
        let chosen = raw.get("lang").and_then(serde_json::Value::as_str).unwrap_or("system");
        crate::lang::set(crate::lang::resolve(chosen, &timestack_win::preferred_languages()));
        Ok((store, settings, crate::net::Http::new()?))
    });
    tip(&startup::Status::Ready);
    let (store, settings, http) = match opened {
        Ok(o) => o,
        Err(e) => {
            tracing::error!("{e:#}");
            let message = start_failed(&e);
            startup.set(startup::Status::Failed { message: message.clone() });
            timestack_win::show_error("TimeStack", &message);
            app.exit(1);
            return;
        }
    };
    if !shown.is_empty() {
        tracing::info!("database upgraded");
    }
    app.manage(AppState {
        store: Mutex::new(store),
        data_dir: begin.dir,
        secrets,
        tokens: Mutex::new(std::collections::HashMap::new()),
        lock: crate::lock::Lock::new(settings.app_lock),
        http,
    });
    startup.set(startup::Status::Ready);
    let open_window = !begin.asked
        && !begin.tray_only
        && begin.start_uri.is_none()
        && begin.by_windows
        && settings.start_mode == StartMode::Open;
    let handle = app.clone();
    let uri = begin.start_uri;
    if let Err(e) = app.run_on_main_thread(move || start_services(&handle, &settings, uri.as_deref(), open_window)) {
        tracing::error!("cannot start: {e}");
    }
}

/// Starts what needs the data: syncs, reminders, mail, updates, the shortcut,
/// the jump list and notifications. On the window's thread.
fn start_services(app: &AppHandle, settings: &AgentSettings, start_uri: Option<&str>, open_window: bool) {
    crate::sync::start(app.clone());
    crate::reminders::start(app.clone());
    crate::notices::start(app.clone());
    crate::focus::start(app.clone());
    crate::mail::start(app.clone());
    crate::erase::start(app.clone());
    crate::update::start(app.clone());
    crate::update::remove_previous();
    // A sign-in token that 0.1.0 kept is no longer used; remove it.
    let _ = app.state::<AppState>().secrets.delete("TimeStack/cloud-token");
    register_shortcut(app, &settings.global_key);
    sync_jumplist(settings.jumplist);
    crate::widget::start(app);
    #[cfg(windows)]
    if let Ok(exe) = std::env::current_exe() {
        // Notifications show this icon; it ships inside the exe.
        let icon = app.state::<AppState>().data_dir.join("timestack.png");
        if !icon.exists() {
            let _ = std::fs::write(&icon, include_bytes!("../icons/icon.png"));
        }
        if let Err(e) = timestack_win::toast::register(&exe.display().to_string(), &icon.display().to_string()) {
            tracing::warn!("notifications: {e}");
        }
    }
    if let Some(uri) = start_uri {
        handle_uri(app, uri);
    }
    sync_autostart(app, settings.autostart);
    if open_window {
        show_window(app, None);
    }
}

/// The app's context. The Microsoft Store copy gets its own identifier, so it
/// and a copy from GitHub on the same PC are separate single instances (each
/// hands a second start to its own) with separate window storage.
fn context() -> tauri::Context<tauri::Wry> {
    let mut context = tauri::generate_context!();
    if paths::store() {
        let id = format!("{}.store", context.config().identifier);
        context.config_mut().identifier = id;
    }
    context
}

/// Refuses every command but the lock's own while the app lock is locked
/// (docs/features/36-app-lock.md).
fn guarded(
    inner: impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static,
) -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static {
    move |invoke| {
        let command = invoke.message.command();
        // None while the data is still opening (crate::startup).
        let locked = invoke.message.webview().try_state::<AppState>().map(|s| s.lock.is_locked());
        let Some(locked) = locked else {
            if startup::OPEN.contains(&command) {
                return inner(invoke);
            }
            invoke.resolver.reject("TimeStack is still opening your data.");
            return true;
        };
        if locked && !crate::lock::OPEN.contains(&command) {
            invoke.resolver.reject("TimeStack is locked.");
            return true;
        }
        inner(invoke)
    }
}

/// Turns start with Windows on or off to match the setting: the Run key for a
/// copy from GitHub, the package's startup task for the Microsoft Store copy.
pub fn sync_autostart(app: &AppHandle, on: bool) {
    if paths::store() {
        if timestack_win::startup_task_enabled().unwrap_or(!on) != on
            && let Err(e) = timestack_win::set_startup_task(on)
        {
            tracing::warn!("start with Windows: {e}");
        }
        return;
    }
    let launch = app.autolaunch();
    let now = launch.is_enabled().unwrap_or(false);
    let result = match (on, now) {
        (true, false) => launch.enable(),
        (false, true) => launch.disable(),
        _ => Ok(()),
    };
    if let Err(e) = result {
        tracing::warn!("start with Windows: {e}");
    }
}

/// Shows the window, creating it when needed. `command` asks the page to do
/// something once shown, such as `quick` for quick add or `today`.
pub fn show_window(app: &AppHandle, command: Option<&str>) {
    if let Some(w) = app.get_webview_window(MAIN) {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        if let Some(c) = command {
            let _ = app.emit("command", c);
        }
        return;
    }
    let script = format!("window.__TIMESTACK_CMD__ = {};", serde_json::to_string(&command).unwrap_or_else(|_| "null".to_owned()));
    let built = WebviewWindowBuilder::new(app, MAIN, WebviewUrl::App("index.html".into()))
        .title("TimeStack")
        .inner_size(1280.0, 820.0)
        .min_inner_size(760.0, 520.0)
        .visible(false)
        .initialization_script(&script)
        .build();
    match built {
        // The page shows the window once it has drawn (the `ready` command);
        // this is the fallback when it cannot.
        Ok(w) => {
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(3));
                if !w.is_visible().unwrap_or(true) {
                    tracing::warn!("the page did not report ready; showing the window anyway");
                    let _ = w.show();
                }
            });
        }
        Err(e) => tracing::error!("cannot open the window: {e}"),
    }
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    use crate::lang;
    let open = MenuItem::with_id(app, "open", lang::t("Open TimeStack"), true, None::<&str>)?;
    let today = MenuItem::with_id(app, "today", lang::t("Today"), true, None::<&str>)?;
    let new = MenuItem::with_id(app, "new", lang::t("New event…"), true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", lang::t("Quit TimeStack"), true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&open, &today, &new, &sep, &quit])?;
    let mut tray = TrayIconBuilder::with_id("main")
        .tooltip("TimeStack")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show_window(app, None),
            "today" => show_window(app, Some("today")),
            "new" => show_window(app, Some("quick")),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                show_window(tray.app_handle(), None);
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone().to_owned());
    }
    tray.build(app)?;
    Ok(())
}

/// Registers quick add from any app; replaces the shortcut registered before.
pub fn register_shortcut(app: &AppHandle, keys: &str) -> Option<String> {
    use tauri_plugin_global_shortcut::GlobalShortcutExt;
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    if keys.trim().is_empty() {
        return None;
    }
    match gs.register(keys) {
        Ok(()) => None,
        Err(e) => {
            tracing::warn!("shortcut {keys}: {e}");
            Some(format!("{keys} could not be registered; another app may use it."))
        }
    }
}

/// Opens a link of either copy (`timestack_core::links`), from a
/// notification or the jump list: `snooze/<key>`, `open/<item>`, `today`.
pub fn handle_uri(app: &AppHandle, uri: &str) {
    let rest = timestack_core::links::target(uri);
    if let Some(key) = rest.strip_prefix("snooze/") {
        crate::reminders::snooze(key, 10);
    } else if let Some(rest) = rest.strip_prefix("habit/") {
        crate::reminders::log_habit(app, rest);
    } else if let Some(minutes) = rest.strip_prefix("break/") {
        crate::focus::start_break(app, minutes.parse().unwrap_or(5));
    } else if let Some(id) = rest.strip_prefix("open/") {
        let command = format!("open:{id}");
        show_window(app, Some(command.as_str()));
    } else if let Some(id) = rest.strip_prefix("mail/") {
        let command = format!("mail:{id}");
        show_window(app, Some(command.as_str()));
    } else if matches!(rest, "new-event" | "new-mail" | "focus" | "update" | "followups" | "inbox") {
        show_window(app, Some(rest));
    } else {
        show_window(app, Some("today"));
    }
}

/// The jump list's tasks, as `(label, link)`.
#[cfg(windows)]
pub const JUMP_TASKS: [(&str, &str); 4] = [
    ("New event", "timestack:new-event"),
    ("New email", "timestack:new-mail"),
    ("Today", "timestack:today"),
    ("Start focus", "timestack:focus"),
];

/// Puts the tasks on the taskbar icon's jump list, or clears them.
pub fn sync_jumplist(on: bool) {
    #[cfg(windows)]
    if let Some(exe) = paths::launcher() {
        let tasks: Vec<timestack_win::jumplist::Task<'_>> = if on {
            JUMP_TASKS.iter().map(|(title, uri)| timestack_win::jumplist::Task { title, uri }).collect()
        } else {
            Vec::new()
        };
        if let Err(e) = timestack_win::jumplist::set_tasks(&exe.display().to_string(), &tasks) {
            tracing::warn!("jump list: {e}");
        }
    }
    #[cfg(not(windows))]
    let _ = on;
}
