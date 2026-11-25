# 26 — Reminders

Phase 4.

## Scope
- Toasts with Join and Snooze, morning digest, wake catch-up, tray agenda; quiet hours; per-space hold.

## Done when
A reminder fires on time, again after sleep, and not during quiet hours.

## Result (2026-11-25) — reminders, digest, tray agenda
Code: `crates/timestack-core/src/reminders.rs` (what is due, quiet hours across midnight, call links, the digest, words), `crates/timestack/src/reminders.rs` (20-second loop, snooze, tray agenda), `crates/timestack-win/src/toast.rs` and `registry.rs` (WinRT toasts, app ID and `timestack:` link registration), `handle_uri` in `app.rs`; settings `remind`, `lead`, `digest`, `digestAt`, `quiet`, `quietFrom`, `quietTo`, `sound` read by `AgentSettings`.
- A notification `lead` minutes before each timed event, focus block or timed task of today: title, "In 10 minutes · 14:00–15:00 · place", Join (Teams, Zoom, Meet, Webex link found in the place or notes) and Snooze 10 minutes. Clicking it opens the event.
- Times missed while the PC slept or TimeStack was closed are shown for 10 minutes after ("Started 4 minutes ago"). Reminded times are kept for the day in the database (`meta reminded:<date>`), so a restart does not repeat them.
- Quiet hours hold everything except a call that is starting. A space with "Hold notifications outside these hours" holds its reminders until its hours start.
- Morning digest at the chosen time: "Today: 4 events, 2 tasks" and the first event.
- Unpackaged notifications: at every start TimeStack registers its app ID (`HKCU\Software\Classes\AppUserModelId\net.apixels.timestack`, with the icon written to the data folder) and the `timestack:` link scheme (`HKCU\Software\Classes\timestack`, running `timestack.exe --uri "%1"`); buttons open `timestack://snooze/<key>` and `timestack://open/<id>`, which the running app receives through the single-instance handoff.
- The tray menu starts with the next three items of the day; the tray tooltip shows the next one. Settings › Notifications › Send a test reminder.

Verified: core tests (due window, catch-up, already reminded, held; quiet hours across midnight; call links; digest). e2e: test reminder button. The release exe on this PC (`npm run e2e:app`): the app ID and link keys written (and removed by the test afterwards), a quick-added event 2 minutes out was reminded within 40 seconds (recorded in the database), `timestack.exe --uri timestack://today` reached the running app.
Not verified: seeing the toast and pressing its buttons (needs a person); wake from sleep; the digest at its time.
