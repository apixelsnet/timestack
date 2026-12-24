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

## Result (2026-11-30) — details on click, and titles nothing covers
Code: `pick`, `box`, `clash`, `freeFor`, `plain` in `ui/src/views/Calendar.svelte`; `.ev.tight`, `.ev.tall`, `.freeblk` and `.todaypage` in `ui/src/styles/app.css`.
- Seen on this PC: clicking an event of a subscribed calendar did nothing. Details opened at the end of a press that could become a drag, and no such press starts on an event that cannot be moved (read-only, or a series kept elsewhere). They now open on the click itself, also by Enter or Space; a press that moved or resized the event does not open them. A stack opens first, then an event in it.
- Seen on this PC: a 15-minute event was drawn 20 px tall, past its end, and the label of the free time after it covered its title. An item is now drawn as at least 30 minutes, lanes go by what is drawn (short meetings back to back sit side by side), and the free time label starts below it and stays under events. Only items that overlap in time become a stack. Clicking free time still plans from its real start.
- Cards under 38 px tall show the title on one line, then the times when both fit. In week view, events on such cards, and events side by side, show no icon, for room. Taller cards wrap the title. Pointing at a card shows its title, times and place.
- Notes written as HTML, as Google Calendar's may be, show as text. They are parsed without running anything and never shown as HTML. Line breaks are kept, and long links wrap.
- Today's column took the Today page's `.today` rules (padding, its own scroll bar): its date sat lower than the others, the header was taller, its events were narrower, and an event dragged out of it was cut off. The page's class is now `todaypage`.

Verified: `npm run check`; e2e on the sample (`ui/e2e/calendar.spec.ts`: details of a read-only event by click and of a series kept elsewhere by Enter, with HTML notes; no card meets another card or a free time label, and no title is cut off, in both densities; today's column the same as the others; these four tests fail on the code before; the full suite, 121 pass); screenshots in the dark theme at 1273 × 859 with events like those seen on this PC, in both densities.
Not verified: on the release exe; screenshots in light and black.

## Result (2026-12-04) — view switch measured
- The work of switching to Calendar is 5.7–5.9 ms (median of 5) in the production build with the sample data; see `docs/features/03-window-shell.md` for how it is measured (`ui/screens/speed.spec.ts`).

Not verified: a busy month of real data.

## Result (2026-12-11) — Print
Code: `printDays` and `printKey` in `ui/src/views/Calendar.svelte`; `daysPage` and `printDoc` in `ui/src/lib/print.ts`.
- **Print** (an icon in the bar, or Ctrl+P) prints the days of the view: the day, the week, every day of the month, or the agenda's 14 days. Each day has its date in full, then its items in order: the time (or All day), the title and the place. Items the space shows as busy print as Busy, with no title or place. A day with nothing says Nothing planned.
- It is the same print as an email's: a page of its own, black on white, then the system's print dialog.

Verified: e2e on the sample (`ui/e2e/print.spec.ts` › Print in the calendar prints the days of the week, and of the month in Month).
Not verified: the print preview of the real app (WebView2), and a printer.

## Result (2026-12-24) — the whole day, and details beside it
Code: `scrollDay`, `reveal` and `stackLines` in `ui/src/views/Calendar.svelte`; `.wk-top`, `.calrow` and `.detail` in `ui/src/styles/app.css`.
- Seen: Day and Week began at 7:00, so an event before that was drawn at the top edge as if it were at 7:00. They have all 24 hours now. They open at 7:00, or at the hour of the first event when that is earlier, or with the time now a third of the way down when it would be out of sight. Another week keeps the hours on screen; **Today** and an item opened from elsewhere scroll to their time.
- The days and their all-day items stay at the top while the hours scroll. More than four all-day items scroll in their own row.
- The details stand beside the days when there is room (1060 px for the week and month, 700 px for the day) and over them when not. They start under the bar, so its buttons are never covered.
- A stack shows whole lines only: its heading and every item, or the items alone, or the first ones and "+2 more".
- A done task is struck through in Month and Agenda too, with a check mark.

Verified: `ui/e2e/everyday-fixes.spec.ts` (an event at 1:30, the hours kept from week to week, the details beside the days, an event at 23:00 opened from the palette, no cut line in a stack) and `ui/e2e/calendar.spec.ts`; screenshots of Week, Month and the details at 1440 px.
Not verified: in the exe, and a screen scaled above 100%.

## Result (2026-12-24) — keys, dragging over time, menus, and one bar for several days
Code: `keys`, `press`, `stretch`, `release`, `liftDown`, `liftMove`, `liftUp`, `emptyMenu`, `dayMenu` in `ui/src/views/Calendar.svelte`; `weekBars` in `ui/src/lib/day.ts`; `ui/src/lib/item-menu.ts`; `ui/src/components/ContextMenu.svelte`; `.landing`, `.mbar`, `.barroom` in `ui/src/styles/app.css`.
- Keys: **D**, **W**, **M**, **A** for the view, **T** for today, **←** and **→** for the day, week or month before and after. Not while typing or with a window open.
- Dragging over empty time makes an event of that length, in steps of 15 minutes; Escape leaves it. Double-click still adds one of the usual length.
- A task or all-day item is dragged from the top onto a time or another day. It gets the length of its estimate, or the usual length of an event. Repeating items and those of several days stay where they are.
- Right-click (or Shift+F10) on an item: **Mark done**, **Open**, **Edit**, **Duplicate**, **Move to today**, **Move to tomorrow**, **Count down**, **Delete**, each where it applies. On an empty time: a new event, task or focus block there. On a day of Month: **Open day** and a new event or task.
- In Month, an event of several days is one bar over its days, cut where the week ends. Month opens at its top, with the week of today in sight; it kept the place Week was scrolled to.

Verified: `ui/e2e/everyday-use.spec.ts`; screenshots at 1440 px in the light theme.
Not verified: in the exe, by touch, and with a screen reader.
