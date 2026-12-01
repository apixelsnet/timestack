# 35 — First-start setup

Phase 4 (added before the first release).

## Scope
- A setup that opens on the first start of a new install: spaces, calendars and mail, reminders and startup, backups, and a few tips.
- A path for someone who already uses TimeStack on another PC: import a settings file, or restore a backup; then sign in to accounts again.
- Skip at any time; run it again from Settings.

## Done when
A fresh install opens on the setup, what is chosen there is saved, and it does not open again on that PC.

## Result (2026-11-25)
Code: `ui/src/components/Welcome.svelte`, `welcomed` in `ui/src/lib/types.ts` (a device-only setting in `crates/timestack-core/src/settings_file.rs`), `ui/src/lib/presets.ts` (active-hours presets shared with Settings › Spaces), Settings › General › Setup › Run setup again; `reloadData` in `ui/src/lib/state.svelte.ts` now also reloads spaces, habits, countdowns and settings, after any settings write has finished.
- Steps: Welcome (Set up TimeStack, I already use TimeStack, Skip setup) › Your spaces (the full Settings › Spaces editor: add, ready names, rename, color, active hours per day, hold notifications, weekly goal, order, delete, Switch spaces on a schedule, Show other spaces as busy) › Calendars and mail (the usual Add account dialog for each kind, with a Connected list) › Reminders and startup (Start with Windows, When Windows starts, Event reminders, Morning digest, Do not disturb hours) › Keep your things safe (backup folder and password, a first backup) › You are ready (shortcuts and the tray). Step 1 of 4 to 4 of 4 is shown with a progress bar.
- I already use TimeStack: Import your settings (a file from Export settings; then on to Calendars and mail, since accounts are signed in to again on each PC) or Restore a backup (opens Settings › Backup and restore).
- Keyboard shortcuts wait until the setup is closed. The last space cannot be deleted. A backup password needs at least 8 characters.
- Decided: the setup is shown once per PC (a settings file does not carry `welcomed`), and resetting settings does not show it again. The sample shows it only with `?welcome` in the address.
- Found and fixed with it: after a restore, the window showed new spaces, habits, countdowns and settings only after a restart (`reloadData` read accounts and calendars only).
Verified: e2e on the sample (the whole setup: rename a space, drop one, active hours, a calendar link, Start with Windows off, reminder time, a refused short password and a backup, then the title bar and settings; at least one space; I already use TimeStack › Import your settings, then on to accounts; I already use TimeStack › Restore a backup; shortcuts wait; Run setup again and Skip setup); the release exe end to end (a fresh install opens on the setup and saves `welcomed`, Start with Windows off and a renamed space; the second fresh install goes I already use TimeStack › Restore a backup, then restores).

## Result (2026-11-25) — spaces step uses the full editor
Code: `ui/src/components/SpaceEditor.svelte`, shared with Settings › Spaces; `ui/src/components/Welcome.svelte` no longer keeps its own drafts. Changes save at once, as in Settings, so Back and Skip setup keep them. The dialog is 760 px wide.
Verified: e2e on the sample (rename Work, delete Studio, + Health, add Reading with a color, Life on Evenings and weekends, a 10-hour goal for Job, then the title bar and Settings › Spaces; the last space cannot be deleted). The release exe end to end is updated to rename Studio and add Health in the setup.

## Result (2026-11-25) — simpler spaces step
The spaces step text no longer mentions a weekly goal or active hours and says a space is dragged by its handle to change the order. The editor changes are in `docs/features/09-spaces.md`.
Verified: e2e on the sample (rename Work, delete Studio, + Health, add Reading with a color, drag Reading to the top, then the title bar and Settings › Spaces show Reading first).

## Result (2026-11-25) — reminders step
Event reminders and Morning digest are one dropdown each (Never, Off), as in Settings › Notifications; see `docs/features/26-reminders.md`.

## Result (2026-11-25) — Back in Add account
Code: `ui/src/components/Dialogs.svelte`. A choice in Calendars and mail opens Add account straight on its form, and that form has no Back (it used to lead to a second copy of the list behind it); Cancel returns to the setup. Back now goes to the screen you came from inside the dialog, and shows only when there is one.
Verified: e2e on the sample (iCloud, Fastmail or another CalDAV server from the setup: no Back, Cancel returns to Calendars and mail; Settings › Accounts › Add account still goes back to its list).

## Result (2026-12-01) — the new design
The spaces step uses the new list (doc 09), with **New space** as a standard button, as **Next** is the primary one. The backup step has its labels above its fields, and its password is typed twice (doc 29).

Verified: e2e (`ui/e2e/welcome.spec.ts`).
