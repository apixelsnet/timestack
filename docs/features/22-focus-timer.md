# 22 — Focus timer

Phase 3.

## Scope
- Timer on tasks and focus blocks; focus time recorded.

## Done when
A focus session runs, pauses, ends, and its minutes show under wins.

## Result (2026-11-25) — first build
Code: `startFocus`, `endFocus`, `focusMinutesThisWeek`, `focusStreak` in `ui/src/lib/progress-state.svelte.ts`; Today's focus card; the title bar pill.
- 25, 50 or 90 minutes on a task or anything; pause, +5 minutes, stop. Minutes are kept per day in the window's storage and count toward wins.

Not verified: keeping focus minutes in the database.

## Result (2026-11-26) — kept in the database
Code: `FocusSession` (`crates/timestack-core/src/progress.rs`), `put_focus` and `focus_sessions` in the store, `endFocus` in `ui/src/lib/progress-state.svelte.ts`. Each run is a record in the database (and in backups) instead of a day total in the window's storage; earlier day totals move in once. Details in [37-progress.md](37-progress.md).
Verified: store test; e2e (a session kept after a reload, old totals moved once).

## Result (2026-12-24) — the timer runs in the app, not in the window
Code: `FocusRun` in `crates/timestack-core/src/progress.rs`; `crates/timestack/src/focus.rs`; command `save_focus_run`; `startFocus`, `pauseFocus`, `addFocus`, `endFocus` and `focusDone` in `ui/src/lib/progress-state.svelte.ts`.
- Seen: a running timer lived in the window, so closing the window to the tray lost it, and its minutes. The run is kept in the database now, with the time it ends. The tray agent ends it, records it once under the run's own ID, and shows a notification when the window is not in front (not in Do not disturb).
- Opening the window again shows the run where it is. Quitting TimeStack pauses it.
- Starting another run first records the one that was running.

Verified: Rust test of `FocusRun`; `ui/e2e/everyday-fixes.spec.ts` (a reload while running and while paused, one record at the end), `ui/e2e/today.spec.ts`.
Not verified: in the exe, the notification and the pause at quit.
