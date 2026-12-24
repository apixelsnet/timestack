//! TimeStack: calendars and mail, sorted into spaces.
//!
//! With no arguments it starts the app: the tray icon, and the window unless
//! Windows started it quietly. `add` and `agenda` work from any terminal.
//!
//! Feature doc: docs/features/02-agent-and-cli.md
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ai;
mod ai_assist;
mod app;
mod backup;
mod cli;
mod commands;
mod contact_sync;
mod db;
mod erase;
mod focus;
mod folders;
mod lang;
mod lock;
mod mail;
mod mark;
mod mcp;
mod mirror;
mod missed;
mod needs;
mod net;
mod notices;
mod older;
mod paths;
mod people;
mod providers;
mod quick;
mod reminders;
mod secure;
mod settings_io;
mod startup;
mod sync;
mod task_sync;
mod update;
mod widget;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("mcp") => mcp::run(),
        Some("add" | "agenda" | "update" | "--version" | "-V" | "help" | "--help" | "-h" | "/?") => cli::run(&args),
        Some("--after-update") => {
            // The program that installed this one is still closing.
            std::thread::sleep(std::time::Duration::from_secs(3));
            app::run(&args[1..])
        }
        _ => app::run(&args),
    }
}
