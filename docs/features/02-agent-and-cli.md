# 02 — Tray agent and command line

Phase 1.

## Scope
- `timestack.exe` with no arguments starts the agent: a tray icon, no web engine.
- Start with Windows (HKCU Run key); quietly in the tray or with the window.
- Single instance: a second start asks the running agent to open the window.
- `timestack add "Lunch with Sam fri 12:30"` and `timestack agenda [--days N]` from any terminal.

## Notes
- The window is its own process (`timestack.exe window`), so closing it frees WebView2 and the agent stays at its idle budget (at most 20 MB).
- Tray menu: Open TimeStack, Today's agenda (next three items), New event, Quit.

## Done when
The agent idles under 20 MB, the tray opens the window, a second start focuses it, and `add` and `agenda` work while the agent runs and while it does not.

## Result (2026-11-25) — first build
Code: `crates/timestack/src/main.rs`, `app.rs`, `cli.rs`, `quick.rs`, `crates/timestack-win/src/console.rs`.
- One process instead of a separate agent: the tray icon and, while open, the window. The web view is created when the window opens and destroyed when it closes (unless Keep the window ready), so WebView2 runs only while the window is open. Closing the last window keeps the tray (`ExitRequested` without a code is refused).
- Tray menu: Open TimeStack, Today, New event…, Quit TimeStack. Left click opens the window.
- Single instance: `tauri-plugin-single-instance`; a second start shows the window (`--quick-add` opens quick add).
- Start with Windows: `tauri-plugin-autostart` (HKCU Run, argument `--autostart`), kept in step with the setting on start and on every save. Started by Windows, the window opens only when "When Windows starts" is Open the window.
- `timestack add <words>` and `timestack agenda [--days N]` open the database directly and print to the terminal (AttachConsole).

Verified on this PC (scratch data folder): `--version`; `add Lunch with Sam fri 12:30 1h #life` → "Fri, Nov 27, 12:30–13:30 in Life"; `agenda --days 4`; the app started with its window (main process 32 MB working set with the window open); a second start made no second process; with autostart off, no Run value was written. exe 5,420,544 bytes.
Not verified: the tray menu items and left click (need a person at the tray); idle memory with the window closed; start with Windows after a sign-in.

## Result (2026-11-25) — tray agenda and links
The tray menu now starts with the next three items of the day (refreshed every 20 seconds with the reminder check) and the tooltip names the next one. `timestack.exe --uri timestack://…` hands a link to the running app (used by notification buttons). Verified by the real-exe e2e run; the tray menu itself was not seen.

## Result (2026-11-26) — output into a pipe that closes early
Code: `out` in `crates/timestack/src/cli.rs`; the smoke step in `build/ci.sh`. `timestack agenda`, `add`, `--version` and the usage write through one helper; when the reader stops early (`timestack agenda --days 31 | head -n 1`, `| grep -q`), the closed pipe ends the output quietly instead of a "failed printing to stdout" panic. It failed the 0.2.1 release run's Linux smoke test, which piped the agenda into `grep -q`; the step now reads the agenda first, then checks a pipe that closes early.
Verified: the remote build (Linux smoke test with both checks).
