# 42 — World clock and second time zone

## Scope
- Clocks for the places you work with, on Today: the time now, and whether it is already tomorrow or still yesterday there.
- The second time zone beside the hours of the day and week views, from every time zone.

## Done when
A clock added in Settings shows on Today with the time in its zone, and any zone can be the second time zone.

## Result (2026-11-28)
Code: Settings › Calendar › Second time zone and World clock (`ui/src/views/Settings.svelte`, the zones from `Intl.supportedValuesOf('timeZone')`); the World clock card in `ui/src/views/Today.svelte`; setting `clocks` (`{ zone, label }`, at most 12); the second time zone column in `ui/src/views/Calendar.svelte`.
- **World clock** (Settings › Calendar › World clock): pick a zone, give it a name such as Office, Add; Remove takes it away. Today shows a card with each clock's time (12- or 24-hour, as set), its name, and Today, Tomorrow or Yesterday; it updates every 20 seconds. No card without clocks.
- **Second time zone**: Off, or any time zone the system knows, shown as a second time under each hour of the day and week views.
- Times come from the system's time zone data; nothing is fetched.

Verified: browser e2e (`ui/e2e/contacts-tools.spec.ts`): a Tokyo clock added and shown on Today, more than 100 zones offered as the second time zone.
Not verified: the release exe.

## Result (2026-12-01) — the new design
Code: `ui/src/views/settings/WorldClock.svelte` and `ClockDialog.svelte`.
- **Add clock** opens a window with a search of the time zones and an optional name. **⋯** has **Edit** and **Remove**, which has Undo. UTC is offered when the system's list leaves it out. Still at most 12.

Verified: e2e (`ui/e2e/contacts-tools.spec.ts`: search, add, shown on Today).
Not verified: the exe; Edit, Remove with its Undo, and choosing UTC have no test.
