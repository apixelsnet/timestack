# 23 — Habits

Phase 3.

## Scope
- Repeating goals such as "gym 3 times a week" placed into free time, logged in one click, kept as streaks.

## Done when
A habit plans itself into the week and its streak counts.

## Result (2026-11-25) — first build
Code: `Habit` in `crates/timestack-core/src/item.rs` (weekly count, streak, tests), `put_habit` in the store, habit dialog in `ui/src/components/Dialogs.svelte`, Today's habits card, `planHabit` and `nextSlot` in `state.svelte.ts`.
- Times a week (or every day), minutes, space; tick to log today; dots for the week; streaks in weeks (days for daily habits); Plan puts it into the next free slot this week.

Verified: core test for weeks and streaks; in Chromium the card and dialog.

## Result (2026-11-26) — rest days and best streaks
Code: `habitStreak` in `ui/src/lib/progress.ts`, `habitStreaks` in `state.svelte.ts`, Today's habits card. Streaks keep going over rest days (Settings › Progress), and the card shows the best streak once it is longer than the current one. Details in [37-progress.md](37-progress.md).
Verified: e2e unit tests for daily and weekly streaks with and without rest.
