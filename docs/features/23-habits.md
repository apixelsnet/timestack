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
