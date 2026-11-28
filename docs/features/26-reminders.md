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

## Result (2026-11-25) — one dropdown each
Code: `ui/src/lib/notify.ts`, used by Settings › Notifications (`ui/src/views/Settings.svelte`) and the setup's Reminders and startup step (`ui/src/components/Welcome.svelte`).
- Event reminders is one dropdown: Never, At the start, 5, 10, 15 or 30 minutes before. The switch and the separate Remind me row are gone.
- Morning digest is one dropdown: Off, 06:30, 07:00, 07:30, 08:00 or 08:30. On by default at 07:30, as before.
- The stored settings are unchanged (`remind` and `lead`, `digest` and `digestAt`), so the agent and settings files read them as before; Never and Off only set `remind` or `digest` to false and keep the last time.
Verified: e2e on the sample (defaults 10 minutes before and 07:30; Never and Off kept after a reload; picking a time turns reminders back on; the setup's reminder time shows in Settings).
Not verified: in the exe, that the agent stops reminding after Never (it reads the same `remind` flag as the old switch).

## Result (2026-11-25) — no holding by active hours
Code: `crates/timestack/src/reminders.rs`. Spaces no longer have active hours, so reminders are no longer held for a space outside its hours (the `hold` flag on old spaces is ignored). Quiet hours still hold everything except a call that is starting.
Verified: `build/ci.sh` (clippy, tests). Not verified: a reminder in the exe for a space that had Hold on.

## Result (2026-11-28) — Do not disturb hours
Code: `ui/src/views/Settings.svelte`, `ui/src/components/Welcome.svelte`, `ui/src/lib/settings-index.ts`.
- Quiet hours are labeled **Do not disturb hours** under **Do not disturb** in Settings › Notifications and in the first-start setup ("Do not disturb from", "Do not disturb until"). The settings keep their names (`quiet`, `quietFrom`, `quietTo`); nothing else changed.

Verified: e2e suite on the sample; a screenshot of Settings › Notifications.
