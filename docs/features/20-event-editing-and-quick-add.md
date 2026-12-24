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

## Result (2026-12-04) — times of Google and Microsoft series
Code: `Scope` and `series_with` in `crates/timestack-core/src/item.rs`; `Remote.series`; `push`, `push_series`, `delete_series`, `graph_body` in `crates/timestack/src/providers.rs`; `push_scoped`, `push_delete_series` in `crates/timestack/src/sync.rs`; `save_item` and `delete_item` (`scope`) in `crates/timestack/src/commands/mod.rs`; `Client::event` in `crates/timestack-calendar/src/google.rs` and `graph.rs`; `ui/src/components/EventEditor.svelte`, the details pane and dragging in `ui/src/views/Calendar.svelte`, `saveItem` and `deleteItem` in `ui/src/lib/state.svelte.ts`.
- Before, a time of an event that repeats at Google or Microsoft could not be changed here ("change it there").
- Such a time has **Edit** and **Delete**. The editor says "This event repeats in <calendar>." and has **Change**: **This event** (the default) or **All events**, in place of **Repeat**. **This event** changes that time alone at the server (Google and Outlook keep it as an exception). **All events** reads the event the times come from, gives it the title, place, notes, call and times of day of the change, moved by the same number of days, and writes it back; how it repeats stays. The account then syncs, which brings the times. **Delete** asks **This time** or **Every time**; every time deletes the series at the server and its times here.
- Dragging such a time moves it alone.
- A time read before this version has no series ID until its calendar is read again (a full read once a day); **All events** says "Sync this calendar first, then try again." meanwhile.
- Outlook gives only the start of an event's notes (`bodyPreview`), so a change sends the notes only when they were changed here. Before, every change to an Outlook event replaced its notes with that start.
- Times of a series on a CalDAV server stay read-only.

Verified: `npm run check`; e2e (`ui/e2e/accounts-repeat.spec.ts`: a time of a sample Google series changed alone, then every time with a new title and time, then deleted every time); Rust tests (`a_change_to_one_time_goes_to_every_time`; the series ID read from Google and Graph).
Not verified: real Google and Microsoft accounts; a series with exceptions changed every time; a time moved to another day with All events at a real server.

## Result (2026-12-07) — quick add examples
Code: `EXAMPLES` in `ui/src/components/Palette.svelte`.
- Under the box, **Examples** lists six phrases with what each makes; choosing one puts it in the box, where the preview shows it, to change before Enter. The one read with AI shows only with AI on.

Verified: `ui/e2e/find-features.spec.ts` (an example put in the box and read as a task).

## Result (2026-12-07) — guests, and new events on Google and Microsoft calendars
Code: `writable`, `pick` and `save` in `ui/src/components/EventEditor.svelte`; `ui/src/components/GuestsField.svelte`.
- **Calendar** in the window of a new event lists every calendar that can be changed, Google and Microsoft ones too, not only On this PC and CalDAV.
- **Guests**, before Notes, for events: see docs/features/45-guests.md. Find a time moves the event to the time picked, keeping its length.

Verified: `ui/e2e/event-guests.spec.ts`.
Not verified: a new event saved to a real Google or Microsoft calendar.

## Result (2026-12-24) — quick add reads repeats and more dates
Code: `crates/timestack-core/src/quickadd.rs`, `ui/src/lib/quick.ts`; the cases both have to pass in `crates/timestack-core/src/quickadd-cases.json`.
- The reader is written twice (the app and `timestack add` in Rust, the sample in TypeScript) and the two differed. Both now read one list of cases in their tests.
- Repeats (`every monday`, `every weekday`, `daily`, `every 2 weeks`), spans (`7-8am`, `from 14:00 to 15:30`), `noon`, `midnight`, `tonight`, `next week`, `in 3 days` and dates in numbers are read without AI. The order of a date such as 3/12 follows **Date format**. The line under the box shows the repeat.
- With AI on, Enter sends the words to AI only when the reader left some that say when or where ("every other Friday at Café Luna").

Verified: `reads_every_case` and `ends_inside_the_day` in Rust; `ui/e2e/quick-words.spec.ts`, `ui/e2e/everyday-fixes.spec.ts`.
Not verified: words in languages other than English, which the reader does not know.

## Result (2026-12-24) — Ctrl+Z
Code: `undoLast`, `saveItem`, `quickAdd`, `toggleDone` in `ui/src/lib/state.svelte.ts`; `itemMenu` in `ui/src/lib/item-menu.ts`.
- **Ctrl+Z** takes back the last change: an item added, changed, moved, ticked or deleted, and email archived, moved or blocked, also after its message is gone. One step, kept until the next change. Repeating items and times of a series are not put back this way.
- A drag, a resize and **Move to tomorrow** have **Undo** in their message.
- The tasks and the day of Today have the right-click menu of the calendar.
- Seen: Enter in the title of an event opened with **Edit** saved it, then pressed **Edit** again as the focus went back to it. An editor opened while the last one was closing kept the last one's event.

Verified: `ui/e2e/everyday-use.spec.ts`.
Not verified: in the exe.

## Result (2026-12-24) — this event, this and later, all events
Code: `split`, `without`, `change_all` in `crates/timestack-core/src/recur.rs`; `change_times`, `delete_times` in `crates/timestack-store/src/lib.rs`; `Scope`; `repeatsHere`, `saveItem`, `deleteItem` in `ui/src/lib/state.svelte.ts`; the editor and the delete dialog; `ui/src/lib/backend/series.ts` (the sample's copy of the rules).
- Seen: a change to one time of an item that repeats in TimeStack changed every time, and a new date for it was dropped. Moving open tasks to tomorrow said so for a repeating task and did nothing.
- The editor asks **This event**, **This and later** or **All events** (Google and Outlook calendars: the first and the last), and **Delete** asks **This time**, **This and later** or **Every time**.
- One time that is changed alone becomes an item of its own, and its day is left out of the item that repeats. **This and later** ends the item the day before and makes a new one from there; days done and days left out go with it, and "10 times" stays 10 in all. From the first time on, it is the item itself.
- **Repeat** can now be changed for this and later, or all.
- A drag, a resize and **Move to tomorrow** are for one time only. They and a change or deletion of one time have Undo; the other two do not.

Verified: Rust tests in `recur.rs` and `times_of_a_repeating_item_change_and_go_in_parts`; `ui/e2e/series-and-reminders.spec.ts`.
Not verified: in the exe.
