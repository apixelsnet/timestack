# 20 — Event editing and quick add

Phase 3.

## Scope
- Create, edit, drag to move and resize; quick add from any app (Ctrl+Alt+Space); recurrence; conflicts shown.

## Notes
- Quick add understands plain words: "Lunch with Sam fri 12:30 #life 1h".

## Done when
An event made by quick add, moved by dragging and repeated weekly reaches its calendar.

## Result (2026-11-25) — first build
Code: `crates/timestack-core/src/quickadd.rs` (parser and tests), `crates/timestack/src/quick.rs`, `ui/src/lib/quick.ts` (same rules, for the sample backend), `ui/src/components/EventEditor.svelte`.
- Quick add understands weekdays (and "next"), today, tonight, tomorrow, "dec 3" and "3 dec", times (9am, 9:30, 21:15, noon, "at 9"), lengths (1h, 90m, 1h30, "for 45min"), "all day", "task", and #space.
- Editor: title, type, date, all day with a last day, start and end in 15-minute steps, space, icon, estimate for tasks, place, notes; shows overlaps.

Verified: core tests; in Chromium "Coffee with Ana fri 3pm 45m #life" previewed and added on Friday 15:00–15:45 in Life; editor opened from the details pane.
Not verified: quick add from any app.

## Result (2026-11-25) — repeating events
Code: `crates/timestack-core/src/recur.rs` (RRULE: DAILY, WEEKLY, MONTHLY, YEARLY with INTERVAL, COUNT, UNTIL, BYDAY with ordinals, BYMONTHDAY, BYMONTH), `Item.repeat`, `skip`, `series`; store migration 2 (`recurring` column) and expansion in `items_between`; `ui/src/lib/recur.ts` (same rules for the sample backend, the editor's choices and plain words).
- Editor: Repeat (Does not repeat, Every day, Every weekday, Every week on the day, Every 2 weeks, Every month on the date or on the nth weekday, Every year), and a Calendar choice for new events when a CalDAV calendar exists.
- A time of a repeating item opens and edits the whole series; Delete asks "This time" or "Every time".

Verified: core tests (weekly days with COUNT, every other week with UNTIL and a skipped day, second Tuesday, last Friday, every third day, leap-day yearly, written back); store tests (expansion, skip, editing a time edits the series and keeps its days); e2e (a weekly sample event, removing one time; a new weekday event shows four times this week); release exe (a daily event from the editor).

## Result (2026-11-25) — resize by dragging
The bottom 6 px of an event in the day and week views changes its end in 15-minute steps ("“Lunch with Sam” now ends at 14:30"). Verified by e2e.

## Result (2026-11-26) — dragging shows the new time
Code: `dragTimes` and `up` in `ui/src/views/Calendar.svelte`. While an event is moved or its end is dragged, its card shows the times it will get, in 15-minute steps, and glides from slot to slot. On release the card takes its new place at once and is saved after; if saving fails it goes back.
Verified: e2e (move by a day and an hour; drag the bottom edge) on the sample.
Not verified: in the exe on this PC.

## Result (2026-11-27) — a click outside keeps the editor open
Code: the scrim of `ui/src/components/EventEditor.svelte`. A click beside the editor closed it and lost what was typed; now only Cancel, Save and Esc close it.
Verified: `npm run check`; e2e on the sample.
Not verified: in the exe on this PC.

## Result (2026-11-27) — quick add with AI, Show on a repeating event
Code: `aiQuick` in `ui/src/components/Palette.svelte`; `openItem` in `ui/src/lib/state.svelte.ts`.
- With AI features on, quick add sends words its own reader leaves alone to the AI (see `docs/features/31-ai.md`, Result 2026-11-27); the preview line says "AI reads this when you press Enter".
- **Show** in the toast after adding a repeating event opened nothing, as the calendar shows a repeating event by its times, whose IDs differ from the series. `openItem` now opens the first time of the series.

Verified: e2e on the sample (quick add with AI, then Show opens the details with the place and "Every 2 weeks").

## Result (2026-12-01) — the new design
Code: `ui/src/components/EventEditor.svelte`. The labels are above the fields, and the buttons always show. The title and button name what is made (**Create event**, **Create task**, **Create focus time**) or say **Save changes**. Tab stays in the window.

Verified: e2e (`ui/e2e/calendar.spec.ts`, `contacts-tools.spec.ts`); its button at 900 × 560.
