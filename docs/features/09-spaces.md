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

## Result (2026-11-25) — drag to reorder, no weekly goal
Code: `ui/src/components/SpaceEditor.svelte`, the `grip` icon in `ui/src/lib/icons.ts`, `.spacerow` in `ui/src/styles/app.css`.
- Each space is one row: drag handle, color, name, Delete (trash icon). The Up and Down buttons are gone.
- Reorder by dragging the handle: the row lifts (accent border, shadow) and follows the pointer, the others slide aside to show where it lands, Escape cancels, and the list scrolls when the pointer nears the edge of a scrolling dialog. With the keyboard, the Up and Down arrow keys on a focused handle move the space and keep focus on it. Screen readers hear "Reorder Work", how to use it, and "Work moved to position 2 of 3."
- Delete works at once and its toast offers Undo, as for events and mail; Undo puts the space back in its place.
- The weekly goal is no longer set or shown anywhere. `goal_hours` stays in the data and in settings files, unused, so older files still import.
Verified: e2e on the sample (keyboard reorder keeps focus; Delete, Undo, Delete; in the setup, dragging Reading above Life with the mouse); in Chromium at 1100 and 560 px, the lifted row and sliding rows, and the live announcement.
Not verified: dragging in the exe (WebView2) with a mouse and with touch.

## Result (2026-11-25) — no active hours
A space is a name and a color that filters calendars and mail; you pick it. Active hours were hard to follow and little used, so they are gone for now.
Code: `ui/src/components/SpaceEditor.svelte` (no hours button or panel, no "Right now" line, no Switch spaces on a schedule), `ui/src/lib/state.svelte.ts` (`activeSpaceNow` and `autoSwitch` removed), `ui/src/lib/presets.ts` removed, `autoSwitch` no longer a setting; `crates/timestack/src/reminders.rs` no longer holds a space's reminders outside its hours.
- `schedule` and `hold` stay in each space's data and in settings files, unused, so older data still loads; new spaces get an empty schedule. `Preset` and `active_space_at` stay in `timestack-core` with their tests.
- Order is now only the order of the space buttons in the title bar.
Verified: e2e on the sample (no Active hours buttons, no Switch spaces on a schedule, Show other spaces as busy still there; the setup without hours; the command palette finds "space colors"); `build/ci.sh` for the agent change.
Not verified: in the exe, that a Work reminder outside 9 to 6 now arrives on time.

## Result (2026-11-27) — mail in a space with no mailbox
An empty account list means every account to the store (`MailQuery.accounts`, `mail_counts`), so a space whose mailboxes all belong to other spaces showed all mail.
Code: `loadMail` in `ui/src/lib/mail-state.svelte.ts` clears the list, counts, outbox and AI suggestions when `spaceMailIds()` is empty instead of asking the backend; `readAll` in `ui/src/views/Mail.svelte` does nothing then; the list says "No mailbox belongs to Studio."
Verified: in Chromium on the sample, Studio (no mailbox) shows no email and no Mail badge, Life shows only its mailbox's 5, All shows 8; `npm run check`.
Not verified: in the exe with the reported Life and Project accounts.

## Result (2026-11-27) — no active hours in the text
Code: the Spaces intro in `ui/src/views/Settings.svelte` now reads "Switch space at the top of the window, or with the keys 1 to 9 (0 shows all)." instead of describing active hours; `docs/SETUP.md` describes the current editor (color, drag handle, Delete with Undo); comments in `crates/timestack-core/src/space.rs` and `ui/src/styles/app.css`.
Verified: `npm run check`; the e2e test "spaces have no active hours to set".

## Result (2026-12-01) — the new design
Code: `ui/src/components/SpaceEditor.svelte`, `ui/src/views/settings/SpaceDialog.svelte`.
- **New space** and **Edit** (in **⋯**) open a window with the name, the suggested names and the color. A name that is taken is refused there. The order changes by dragging, with the arrow keys, or with **Move up** and **Move down**. **Delete** still has Undo. The first-start setup uses the same list.

Verified: e2e (`ui/e2e/settings.spec.ts`, `welcome.spec.ts`).
Verified in the release exe: `e2e:app` (94 pass, none failed; on this PC, the backup, app lock and AI key checks are skipped) edits and adds a space in the first-start setup.
