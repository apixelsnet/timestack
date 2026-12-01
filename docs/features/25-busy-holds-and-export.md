# 25 — Busy holds and export

Phase 3.

## Scope
- Busy blocks across spaces; .ics export.

## Done when
A Life event blocks the same time in the Work calendar as "Busy".

## Result (2026-11-25)
Code: same mirror engine as live sync (`kind: "busy"`), `export` in `crates/timestack/src/mirror.rs`, command `export_ics`, Calendar › Share › Export .ics (`ui/src/views/Calendar.svelte`).
- Busy holds put "Busy" (no title, place or notes; the note "Held by TimeStack") at the times of a space's timed events, from every calendar of that space, into a calendar of another account. Holds move and disappear with their events. Holds read back by sync are hidden in TimeStack so they never show twice.
- Export .ics writes the current space's events (or all, in All spaces) from a year ago to two years ahead to `Downloads\TimeStack - <space> - <date>.ics` and shows it in File Explorer.
Verified: Rust test (holds carry no details; a hold is never held again); e2e (busy holds start; export toast); the release exe: a hold posted to the mock Outlook calendar with "Busy" and without the event's title; the .ics file written to Downloads with BEGIN:VCALENDAR (then removed).
Not verified: holds seen by another person's scheduling assistant.

## Result (2026-12-01) — the new design
Busy holds are made in the window of **New copy**, as **Busy times only** (doc 24). What they do did not change.
