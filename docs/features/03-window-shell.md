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
