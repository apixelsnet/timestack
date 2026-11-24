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
