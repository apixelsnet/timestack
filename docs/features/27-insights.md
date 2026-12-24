# 27 — Insights

Phase 4.

## Scope
- Week balance against goals, planned and actual time, focus time, streaks, meeting load, weekly review.

## Done when
The numbers match the items they come from.

## Result (2026-11-25)
Code: `ui/src/lib/insights.ts` (`weekInsights`, pure), `ui/src/views/Insights.svelte`, the Insights section in the rail (`ui/src/App.svelte`).
- One week at a time (Previous week, This week, Next week): Balance (each space's planned and done hours against its goal), Focus (minutes per day from the focus timer, days in a row), Meetings (hours, count, busiest day), Tasks (done, open, overdue with Move to today), Habits (times this week against the target) and a Weekly review in plain sentences.
- Decided: "done" is time in events that have ended; a meeting is a timed event with the meeting icon; busy holds and tasks never count as time; focus comes from the focus timer's log.
Verified: e2e unit test with hand-counted items (planned and done per space, holds ignored, next week ignored, focus total and streak, meetings by day, overdue tasks, habits); e2e on the sample: the Work hours shown equal the sum of the Work events this week read from the app's own items; week navigation; Move to today. The release exe opens Insights.
Not verified: a week with real provider data.

## Result (2026-11-25) — without goals
Code: `ui/src/lib/insights.ts` (no `goal` per space), `ui/src/views/Insights.svelte`. Balance shows planned and done per space, with no goal line; the Weekly review says "Work: 7 h 30 m planned, 6 h done." for each space with planned time. Insights now fills the window width (it shrank to its content before).
Verified: e2e unit test and the sample week; the page in Chromium at 1100 px.

## Result (2026-11-26) — mosaic, records and milestones
Code: `ui/src/views/Insights.svelte`, `ui/src/lib/progress.ts`. Below the weekly review: the Mosaic, Records and Milestones (each can be turned off in Settings › Progress); the focus streak counts rest days. Details in [37-progress.md](37-progress.md).
Verified: e2e on the sample's history; screenshots in light and dark.

## Result (2026-12-24) — weeks the calendar never read
Code: `week` in `ui/src/views/Insights.svelte`; `overdue` in `ui/src/lib/insights.ts`.
- Seen: Insights counted only the items the window had in memory, so an older week showed too little or nothing. It reads the items of the week shown when they are not there, and the page changes when they have come. Overdue tasks are those of any date.

Verified: `ui/e2e/everyday-fixes.spec.ts` (a week in August), `ui/e2e/insights.spec.ts`.
