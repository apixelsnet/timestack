//! `timestack add` and `timestack agenda`.
//!
//! Both open the database directly, so they work whether or not the app is
//! running; SQLite's write-ahead log lets them share it with the app.
//!
//! Feature doc: docs/features/02-agent-and-cli.md

use std::fmt::Write as _;
use std::process::ExitCode;

use anyhow::{Result, anyhow, bail};
use timestack_core::settings::AgentSettings;
use timestack_core::{Id, ItemKind, quickadd};
use timestack_store::Store;

use crate::{paths, quick};

const USAGE: &str = "TimeStack

Usage:
  timestack                      Start TimeStack (tray icon and window)
  timestack add <words>          Add an event, such as: timestack add Lunch with Sam fri 12:30 #life
  timestack agenda [--days N]    Show the next N days (1 to 31, default 1)
  timestack update [--check]     Install a newer release (or only look for one)
  timestack --version            Show the version";

pub fn run(args: &[String]) -> ExitCode {
    let _ = timestack_win::attach_parent_console();
    match run_command(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("timestack: {e:#}");
            ExitCode::FAILURE
        }
    }
}

fn run_command(args: &[String]) -> Result<()> {
    match args.first().map(String::as_str) {
        Some("add") => add(args.get(1..).unwrap_or_default()),
        Some("agenda") => agenda(args.get(1..).unwrap_or_default()),
        Some("update") => crate::update::cli(args.get(1..).unwrap_or_default(), &std::sync::Mutex::new(open()?)),
        Some("--version" | "-V") => out(&format!("TimeStack {}\n", env!("CARGO_PKG_VERSION"))),
        _ => out(&format!("{USAGE}\n")),
    }
}

/// Writes to standard output. A reader that stops early (`| head`,
/// `| grep -q`) closes the pipe; the output then ends quietly instead of
/// failing.
fn out(text: &str) -> Result<()> {
    use std::io::Write;
    let mut stdout = std::io::stdout().lock();
    match stdout.write_all(text.as_bytes()).and_then(|()| stdout.flush()) {
        Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => Err(e.into()),
        _ => Ok(()),
    }
}

fn open() -> Result<Store> {
    let dir = paths::data_dir()?;
    // As the app does: a first command after an update starts from the
    // newer channel's data instead of making an empty database.
    let _ = paths::carry_over(&dir);
    crate::db::open(&paths::database(&dir), crate::app::secrets().as_ref(), false, !paths::portable())
}

fn add(words: &[String]) -> Result<()> {
    let text = words.join(" ");
    if text.trim().is_empty() {
        bail!("say what and when, such as: timestack add Lunch with Sam fri 12:30");
    }
    let mut store = open()?;
    let raw = store.settings()?;
    let shown = raw.get("lang").and_then(serde_json::Value::as_str).unwrap_or("system");
    let shown = crate::lang::resolve(shown, &timestack_win::preferred_languages());
    let q = quickadd::parse(&text, quick::context(&AgentSettings::from_json(&raw), shown));
    let spaces = store.spaces()?;
    let item = quick::item_from(&q, Id::generate()?, &spaces, None);
    let item = store.put_item(&item)?;
    let space = item
        .space
        .as_ref()
        .and_then(|id| spaces.iter().find(|s| &s.id == id))
        .map(|s| format!(" in {}", s.name))
        .unwrap_or_default();
    out(&format!("Added \"{}\": {}{space}.\n", item.title, quick::describe(&item)))
}

fn agenda(args: &[String]) -> Result<()> {
    let days: i64 = match args {
        [] => 1,
        [flag, n] if flag == "--days" => {
            n.parse().ok().filter(|d| (1..=31).contains(d)).ok_or_else(|| anyhow!("--days takes 1 to 31"))?
        }
        _ => bail!("usage: timestack agenda [--days N]"),
    };
    let store = open()?;
    let today = jiff::ZonedDateTime::now().date();
    let last = today.saturating_add(jiff::Span::new().days(days - 1));
    let items = store.items_between(today, last)?;
    let mut text = String::new();
    let mut day = today;
    while day <= last {
        writeln!(text, "{}", day.strftime("%A, %B %-d"))?;
        let on: Vec<_> = items.iter().filter(|i| i.is_on(day)).collect();
        if on.is_empty() {
            text.push_str("  Nothing scheduled.\n");
        }
        for it in on {
            let when = match (it.start, it.end) {
                (Some(s), Some(e)) => format!("{}–{}", quick::hhmm(s), quick::hhmm(e)),
                (Some(s), None) => quick::hhmm(s),
                _ if it.kind == ItemKind::Task => "any time".to_owned(),
                _ => "all day".to_owned(),
            };
            let done = if it.done { " (done)" } else { "" };
            writeln!(text, "  {when:<12} {}{done}", it.title)?;
        }
        day = day.saturating_add(jiff::Span::new().days(1));
    }
    out(&text)
}
