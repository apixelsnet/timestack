# 28 — Taskbar and widgets

Phase 4.

## Scope
- Jump list (New event, New email, Today, Start focus) and a Windows Widgets card.

## Done when
The jump list entries work from the pinned taskbar icon.

## Result (2026-11-25)
Code: `crates/timestack-win/src/jumplist.rs` (`ICustomDestinationList` user tasks, `SetCurrentProcessExplicitAppUserModelID`), `sync_jumplist` and `JUMP_TASKS` in `crates/timestack/src/app.rs`, `runCommand` in `ui/src/lib/state.svelte.ts`, Settings › General › Taskbar and Widgets › Jump list.
- The jump list has New event, New email, Today and Start focus. Each runs `timestack.exe --uri timestack:<task>`; the running TimeStack opens the event editor, a new email, Today, or starts the focus timer. Turning Jump list off clears it. The process takes the app ID `net.apixels.timestack`, the same as notifications, so the taskbar button, jump list and notifications belong together.
- Decided: no Widgets card. Windows Widgets providers need package identity (a signed MSIX), and TimeStack ships as a portable zip, installer and winget package (feature 30). Settings says so; the tray tooltip and menu show what is next instead.
Verified: e2e (each task's command opens the right place); the release exe writes the jump list (its CustomDestinations file holds the tasks; removed after the test), and `timestack.exe --uri timestack:new-event` opens the editor in the running window.
Not verified: clicking the tasks by hand on a pinned taskbar icon.
