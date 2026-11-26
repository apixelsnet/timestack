# 08 — Calendar views

Phase 1.

## Scope
- Day, week, month, agenda.
- Free time drawn, overlapping meetings as stacks, a load word per day (Light, Busy, Packed), faded past, a second time zone.

## Notes
- Switching view, week or space takes at most 16 ms: indexed queries in Rust, the window only draws.

## Done when
All four views render a busy month of sample data within the time budget.

## Result (2026-11-25) — first build
Code: `ui/src/views/Calendar.svelte`, `ui/src/lib/day.ts` (same rules as `crates/timestack-core/src/day.rs`).
- Day, week, month, agenda (14 days); free time drawn from 8:00 to 21:00 (at least 1 hour, from now on today); overlapping items as a stack card that opens into lanes; load word per day (Free, Light, Busy, Packed); past items faded; now line; second time zone beside the hours.
- Double-click empty time to add an event there; click free time to plan; drag an event to another time or day (15-minute steps).
- Details pane: when, calendar, type, place, notes; Mark done, Edit, Count down, Delete.

Verified in Chromium with sample data: week view with stacks and free time; dragging "Coffee with Ana" one column right and 46 px down moved it to Saturday 16:00.
Not verified: performance targets (16 ms per view switch) on a busy month.

## Result (2026-11-26) — month view reads less
Code: `ensureRange` and `monthGridStart` in `ui/src/lib/state.svelte.ts`.
- Moving in month view reads items again only when the six weeks shown fall outside the days already read; before, every move in month view read them again.

Verified: `npm run check`; e2e on the sample.
Not verified: on the release exe.
