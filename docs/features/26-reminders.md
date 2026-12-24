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

## Result (2026-12-01) — fewer notifications of new email, and sounds
Code: `crates/timestack-core/src/mailnotify.rs` (when, and in what words) and `sounds.rs` (choices, the check of a file); `crates/timestack/src/notices.rs` (every notification); `notify_new` and `keep` in `crates/timestack/src/mail/mod.rs`, `crates/timestack/src/mail/sync.rs`; `crates/timestack-win/src/toast.rs`; `NoticeSounds`, `SoundDialog` and `MailNotices` in `ui/src/views/settings/`, `ui/src/lib/notify.ts`; settings `mailEvery`, `mailNotify`, `sounds`, `soundNames`.
- New email brought up to three notifications for each account and sync. Email of all accounts that arrives within 4 seconds is now one: the sender and subject of one email, or "5 new emails" and who they are from. The next comes at least 5 minutes after the last (**New email**: as it arrives, or 5, 15, 30 or 60 minutes) and covers what came in meanwhile. Email read, moved or deleted by then is left out, and nothing is shown for it alone. What waits when the Do not disturb hours start is not announced.
- The three were taken before **People only** was applied, so three newsletters hid an email from a person. Email that a rule archives, deletes or marks as read was announced. Both are fixed.
- **Email by space** (All email, People only, Off) is now in Settings. The app has read `mailNotify` since its first version, and doc 14 and the settings search named it, but there was nothing to set it with.
- A click on the notification of one email opens it, and of several the inbox. It opened Today, as `timestack://mail/<id>` was not handled. Both show All spaces, without a search or filters.
- **No reply yet** waits until the Do not disturb hours end, and so does the daily check for an update, unless updates install on their own. Update notifications follow **Notification sounds**. A control character in a subject no longer makes Windows refuse the notification.
- **Sounds**: event reminders, new email, No reply yet, the morning digest and updates each have one: the Windows default (at first), another sound of Windows, none, or a .wav file. Windows plays its own.
- Decided: Windows does not play a file by its path for a notification. So the notification is silent and TimeStack plays the file as a system sound, but only when Windows says that notifications are on for TimeStack, Do Not Disturb is off, and nothing is full screen. Otherwise, the Windows default is asked for, and Windows decides. Only Windows 11, version 24H2 or later, tells apps about Do Not Disturb; on others a file cannot be chosen. The switch for the sound of TimeStack in Windows Settings cannot be read, so it does not apply to a file, and the window says so.
- A file is at most 4 MB and 10 seconds, 8-bit or 16-bit PCM, mono or stereo. Every size in it is checked against the others and the file before it is written to `sounds\<kind>.wav` in the data folder, and it is removed when another sound is chosen. It is not in backups or settings files. Without it, the Windows default plays, and Settings says so.
- The log has the number of emails in each notification, no senders or subjects.

Verified: Rust tests (gathering, the time between, a clock set back, words, choices; a .wav file cut at each byte and with wrong sizes); Clippy for Windows and Linux; e2e (`ui/e2e/settings-pages.spec.ts`, `mail.spec.ts`). A one-time check, not kept as a test, opened the new pages, the window and the card on Today in light, dark and black, with Segoe UI and Verdana, at 1280 × 800 and 900 × 560: nothing was outside, cut off or scrolled sideways. The exe on Windows 11 (`e2e:app` with GreenMail, 103 pass): five emails sent together waited, with three from before, and came as one notification of eight once **New email** was set to **As it arrives**, none lost; the link of a notification opens its email; a file that is not a .wav file and an unknown name are refused; a silent .wav file is chosen in the window, kept, used for a test notification with no problem in the log, and removed. This version of Windows tells about Do Not Disturb.
Not verified: seeing the notifications; hearing the sounds, or whether the file or the Windows default played in that test (the log does not say); Do Not Disturb, full screen and presentations with a file; Windows 10 and older Windows 11; the Microsoft Store copy.

## Result (2026-12-01) — links of each copy
Code: `crates/timestack-core/src/links.rs`, `show` in `crates/timestack/src/notices.rs`. Notifications of the Microsoft Store copy open `timestack-store:` links, and those of a copy from GitHub `timestack:` links, so each opens in the copy that showed it. See 44-microsoft-store.md, also for what was verified.

## Result (2026-12-04) — a habit's session that ended
Code: `check_ins` in `crates/timestack-core/src/reminders.rs`, `ask_check_in` and `log_habit` in `crates/timestack/src/reminders.rs`.
- After a habit's session ends, a notification asks whether it was done, with **Done** (docs/features/23-habits.md). It follows the **Reminders** switch and Do not disturb hours, and is kept in the day's list of reminders shown (`reminded:<day>`, key `habit:<item>@<day>`), so a restart does not repeat it.

Verified: Rust test `a_session_that_ended_is_asked_about_once`.
Not verified: in the exe on this PC.

## Result (2026-12-08) — in the language of the window
Reminders, check-ins, the digest, update, follow-up and new email notices and the tray menu follow the language the window shows (docs/features/13-accessibility-and-language.md, `crates/timestack/src/lang.rs`). The words of the digest and of grouped email come as data from `timestack-core` (`day_digest`, `Notice::Many { total, from }`); its English wording stays for its tests.

## Result (2026-12-24) — a reminder of its own
Code: `Remind` and `Item::remind` in `crates/timestack-core/src/item.rs`; `due`, `away`, `by_day` in `crates/timestack-core/src/reminders.rs`; `tick` in `crates/timestack/src/reminders.rs`; `remind_series` in the store; `leadText`, `ownRemind` in `ui/src/lib/notify.ts`; the event editor.
- An event or task has **Reminder**: as in Settings, never, at the start, or 5 minutes to 1 week before. It wins over **Event reminders** in Settings, also when that is Never. Do not disturb hours still hold it.
- One without a time can remind at 9:00 on its day, or 1 day, 2 days or 1 week before. It is shown until its day ends.
- The notification says "In 2 hours", "Tomorrow" or "In 3 days" for longer times.
- Reminders look 7 days ahead now, so one for an event just after midnight comes the evening before. What was shown is kept under the day of the event (`reminded:<day>`).
- It is kept on this PC, as travel time is: Google, Outlook and CalDAV do not get it. For all events of a series there, it is set on each time TimeStack has; times that sync later use Settings.
- Seen: saving an event to Google or Outlook dropped its travel time. It stays now.

Verified: Rust test `items_remind_at_their_own_times`; `ui/e2e/series-and-reminders.spec.ts` (the editor and the details).
Not verified: seeing these notifications.
