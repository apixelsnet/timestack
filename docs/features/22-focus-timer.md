# 22 — Focus timer

Phase 3.

## Scope
- Timer on tasks and focus blocks; a Windows Focus session while it runs; taskbar progress; focus time recorded.

## Done when
A focus session runs, pauses, ends, and its minutes show under wins.

## Result (2026-11-25) — first build
Code: `startFocus`, `endFocus`, `focusMinutesThisWeek`, `focusStreak` in `ui/src/lib/state.svelte.ts`; Today's focus card; the title bar pill.
- 25, 50 or 90 minutes on a task or anything; pause, +5 minutes, stop. Minutes are kept per day in the window's storage and count toward wins.

Not verified: a Windows Focus session and taskbar progress (not built); keeping focus minutes in the database.
