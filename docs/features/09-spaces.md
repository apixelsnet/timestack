# 09 — Spaces

Phase 1.

## Scope
- Spaces are profiles: a name, a color (palette or any custom color), calendars and mailboxes, active hours per day, notification hold.
- Auto-switch by schedule; the tray shows the active space.
- Add, rename, reorder, delete; Settings › Spaces.

## Notes
- Presets: Any time; Weekdays, 9 to 6; Evenings and weekends (Mon–Fri 18:00–24:00 plus Sat and Sun all day); Weekends only; Never, I switch by hand.

## Done when
Spaces persist, auto-switch picks the space whose hours contain now, and every view filters by the active space.

## Result (2026-11-25) — first build
Code: `crates/timestack-core/src/space.rs`, Settings › Spaces in `ui/src/views/Settings.svelte`, `applyLook` in `ui/src/lib/look.ts`, `activeSpaceNow` and `autoSwitch` in `state.svelte.ts`.
- Rename, color (12 colors or any custom color), active hours per day with presets and "Use Monday's hours on every ticked day", hold notifications, weekly goal, reorder, add, delete. Order is priority for auto-switch.
- Space colors become CSS classes (`.sp-<id>`), lightened in dark mode; text color on a space color is chosen by contrast.
- Keys 0 to 9 switch space (0 is All).

Verified: core tests (auto-switch order, presets, IDs from names); in Chromium the schedule panel, presets and per-day selects.
Not verified: holding notifications (needs 26).

## Result (2026-11-25) — shared editor, ready names
Code: `ui/src/components/SpaceEditor.svelte` (moved out of `ui/src/views/Settings.svelte`), used by Settings › Spaces and the first-start setup (35).
- Under Add a space, **Or add** offers Health, Family, School, Side project, Finances and Volunteering with one click; names already in use are left out.
- In a narrow container (the setup dialog, a small window) each space takes two lines: name and buttons, then active hours and goal.
- Buttons and fields name their space for screen readers: Name of Work, Active hours for Work, Delete Work.

Verified: e2e on the sample (Settings › Spaces as before; in the setup: rename, delete, Or add, Add space, color, active hours preset, weekly goal, the last space cannot be deleted); the layout in Chromium at 1280 px.
