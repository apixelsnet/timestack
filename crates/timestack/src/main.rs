//! TimeStack: calendars and mail, sorted into spaces.
//!
//! With no arguments it starts the app: the tray icon, and the window unless
//! Windows started it quietly. `add` and `agenda` work from any terminal.
//!
//! Feature doc: docs/features/02-agent-and-cli.md
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod backup;
mod cli;
mod commands;
mod mail;
mod mirror;
mod paths;
mod providers;
mod quick;
mod reminders;
mod sync;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("add" | "agenda" | "--version" | "-V" | "help" | "--help" | "-h" | "/?") => cli::run(&args),
        _ => app::run(&args),
    }
}
