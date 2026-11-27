# 07 — Today

Phase 1.

## Scope
- The home screen: progress ring, up next, focus timer card, the day timeline with stacks and free time, tasks, habits, email that needs you, countdowns, week balance, wins.

## Notes
- Wins and streaks; never a guilt counter. Muted email is left out.

## Done when
Today renders from the database alone and updates as items change.

## Result (2026-11-25) — first build
Code: `ui/src/views/Today.svelte`, `ui/src/components/Ring.svelte`, `freeToday` and `planTask` in `ui/src/lib/state.svelte.ts`.
- Hero with the day, items left, free time and all-day items; progress ring (events ended and tasks done of the day's total).
- Up next; focus timer card; Your day: timeline with the now line, free gaps from now (or 8:00) to 22:00 of at least 45 minutes, a "Plan …" button that puts a task with an estimate into the gap, stacks of overlapping items that open and close.
- Countdowns, tasks for today (tick to finish), habits, Email that needs you (empty until mail exists), This week (goals per space, or planned and done so far), wins (tasks done, focus time, focus streak, events behind you).

Verified in Chromium with sample data: every card renders; quick-added items appear; planning a task moves it into the gap. In the exe: Today renders from an empty database.
Not verified: "Email that needs you" with real mail (14).

## Result (2026-11-25) — This week without goals
Code: `ui/src/views/Today.svelte`. This week shows planned and done so far per space only; the Goals view and its rings are gone with the weekly goal (`balTab` is no longer a setting). With nothing planned it says "Nothing planned this week yet."
Verified: e2e on the sample; the card in Chromium.

## Result (2026-11-26) — close the day
Code: `ui/src/views/Today.svelte`. From the time set in Settings › Progress (18:00 at first), a Close the day card leads the page: tasks done, focus time, habits logged and events behind you, Move to tomorrow for open tasks, and Done for today. The ring pulses once when everything is done. Details in [37-progress.md](37-progress.md).
Verified: e2e at 23:30 on the sample.
