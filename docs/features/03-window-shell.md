# 03 — Window shell

Phase 1.

## Scope
- Tauri 2 window drawn by WebView2; Svelte 5 front end embedded in the exe.
- Title bar: navigation (Today, Calendar, Mail, Settings), space switcher, command palette button, focus pill.
- Themes: System, Light, Dark; accent from Windows or a space color; Comfortable and Compact density.
- Settings screen with grouped pages and "Find a setting".
- "Keep window ready": closing hides the window instead of ending it, for instant reopening.

## Notes
- The front end talks to Rust only through typed commands in `crates/timestack-window/src/commands.rs`; `ui/src/lib/backend/` has the Tauri backend and the sample backend used by `npm run dev` and tests.
- Draws from the local database before any network call.

## Done when
The window opens in under 500 ms cold and every page renders from the database.

## Result (2026-11-25) — first build
Code: `crates/timestack/src/commands.rs` (22 commands), `tauri.conf.json`, `capabilities/default.json`, `ui/` (Svelte 5, Vite 8, TypeScript 6): `src/App.svelte`, `src/lib/state.svelte.ts`, `src/lib/backend/{index,tauri,sample}.ts`, `src/views/*.svelte`, `src/components/*.svelte`.
- Native Windows title bar (snap layouts kept); the app bar below it carries the space switcher, the command palette button and the focus pill. Rail: Today, Calendar, Mail, Add, Settings.
- The window is created hidden and shown by the page's `ready` command after the first paint (3 s fallback), so there is no white flash.
- Settings are one JSON object in `meta`; Rust reads `autostart`, `startMode`, `onClose`, `keepReady`, `evLen` (`AgentSettings`). Saves are debounced 250 ms.
- Settings pages: General, Appearance, Accessibility, Language and time, Keyboard, Notifications, Spaces, Accounts, Calendar, Mail, AI, Storage, Backup and restore, Import, About, with "Find a setting". Pages for features not built yet say so and keep their choices.
- `npm run dev` serves the window in a browser with the sample backend (made-up spaces, events, tasks, habits, countdowns in localStorage).

Verified: `npm run check` (0 errors, 0 warnings) and build; in Chromium at 1440 x 900 with sample data: Today, Calendar, Settings › Spaces, quick add, command palette, event editor, dark theme. In the release exe on this PC: the window opened on Today in Windows' dark theme from the real database.
Not verified: cold open time (target 500 ms); Keep the window ready; When you close the window: Quit.

## Result (2026-11-29) — commands off the window's thread
Code: `off_ui`, `with_state`, `on_ui` in `crates/timestack/src/commands.rs`.
- Tauri runs a command without `async` on the window's thread, and the window stops drawing until it returns. Every command that works on the database, on mail, contacts, keys or backups now runs on a thread of its own, so a slow query or a large email no longer freezes the window. Opening a file or showing it in its folder still runs on the window's thread (`on_ui`). Commands that call the shell, the jump list or the global shortcut (`ready`, `open_link`, `open_url`, `open_data_folder`, `test_reminder`, `save_settings`, `reset_settings`, `export_settings`, `import_settings`) stay as they were.

Verified: the real exe on a large mailbox (see docs/features/16, 2026-11-29): Windows reports the window responding through every mail call; `e2e:app` on the release exe (54 pass, among them the .ics and settings exports shown in their folder and the AI summary of an email); the remote build (clippy on Linux and Windows).
Not verified: a panic in a command still ends the program (release builds stop on a panic), as before.

## Result (2026-11-29) — opening the data in the background
Code: `crates/timestack/src/startup.rs`; `open_data`, `start_services`, `guarded` and the close handling in `crates/timestack/src/app.rs`; `db::open_watched`; `Store::open_watched`, `Upgrade` and `copy_mail` in `crates/timestack-store`; `dataReady` and the `.prep` screen in `ui/src/App.svelte`.
- The database used to open, and its schema be brought up to date, before the tray icon or the window existed: on the first start after the mail table's rebuild (docs/features/16) a large mailbox showed nothing for minutes, and opening TimeStack again started a second copy that found the database busy. Now the tray icon is made first, the window opens at once when a person started TimeStack, and the data opens on a thread of its own (`open-data`).
- The rebuild copies the emails 100 at a time and reports after each batch. The window shows **Getting your mail ready** with a progress bar and "N of M emails", then "Building the indexes for lists and search" while the new table's indexes are made, then **Freeing disk space** during the compaction (both with an indeterminate bar); the tray icon's tooltip says the same with a percentage. Every command but `startup_status` and `ready` is refused with "TimeStack is still opening your data." until the data is ready; then the page goes on as before (lock screen or Today). Syncs, reminders, mail, updates, the shortcut, the jump list and notifications start only then.
- A failure to open (data from a newer version, no key on this PC) shows the same message as before, and TimeStack ends.
- Closing the window while the data is still opening just closes it; TimeStack stays in the tray.
- Off the window's thread now as well: saving and resetting settings, exporting and importing the settings file (the shortcut and start with Windows are still set on it), Lock now, and closing the window (it hides at once; Quit, Keep window ready or ending the web view follow once the settings are read).

Verified: e2e on the sample (`ui/e2e/startup.spec.ts`: the progress, the compaction, then the app; a start with nothing to upgrade opens straight away); Rust tests `the_mail_table_rebuild_copies_in_batches_and_reports_its_progress`, `the_status_reads_as_the_page_expects`.

