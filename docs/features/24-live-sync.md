# 24 — Live sync

Phase 3.

## Scope
- "TimeStack · Space" calendars kept in Google, Microsoft and iCloud so phones see them within seconds.

## Done when
An event added in TimeStack shows on a phone within a minute.

## Result (2026-11-25)
Code: `crates/timestack-core/src/mirror.rs` (plan, fingerprint, copy), `crates/timestack/src/mirror.rs` (writers for Google, Microsoft, CalDAV; `run` after every sync), `create_calendar` in `crates/timestack-calendar/src/google.rs` and `graph.rs`; Settings › Accounts › Copies in other calendars (`ui/src/views/Settings.svelte`); commands `mirror_calendar`, `mirror_now`.
- Live sync copies a space's own (TimeStack) events from a week ago to 90 days ahead into a calendar at Google, Microsoft or a CalDAV account: a new "TimeStack · Space" calendar (Google, Microsoft) or one of the account's calendars. Each occurrence of a repeating event is its own copy.
- After every sync TimeStack compares each event with what it wrote (`mirror:<id>` in meta) and creates, changes or deletes only the differences. The copy calendar is not read back into TimeStack, so nothing shows twice.
- Decided: copies go one way (TimeStack to the provider); changes made to a copy on the phone are overwritten at the next change of the event. Two-way editing stays with the provider accounts themselves.
Verified: Rust test (plan: new, changed, gone); e2e (start, list, keep after reload, stop); the release exe against the mock Google server: the calendar is made and the Life event is posted to it.
Not verified: a real phone showing the copy.

## Result (2026-12-01) — the new design, also for busy holds
Code: `ui/src/views/settings/CalendarCopies.svelte` and `CopyDialog.svelte`.
- **New copy** opens a window: **Event details** (live sync) or **Busy times only** (busy holds), the space and the calendar. When a copy cannot be made, the window says why. **Stop copying** is in **⋯**. What is copied, and how, did not change.

Verified: e2e (`ui/e2e/copies.spec.ts`: both kinds, stop, kept after a reload).
Verified in the release exe: `e2e:app` (94 pass, none failed; on this PC, the backup, app lock and AI key checks are skipped) makes both kinds of copy through the window, with mock servers.
Not verified: real accounts.
