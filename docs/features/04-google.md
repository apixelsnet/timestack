# 04 — Google accounts

Phase 1.

## Scope
- Desktop sign-in: browser, loopback redirect, OAuth with PKCE. No server.
- Google Calendar: calendar list, events with sync tokens, writes (create, update, delete, respond).
- Tokens in Windows Credential Manager.

## Notes
- Client ID is set at build time (`TIMESTACK_GOOGLE_CLIENT_ID`); without it the Add account dialog says Google sign-in is not available in this build.
- Every 2 minutes the agent asks what changed (one small request when nothing did).
- Gmail arrives in 14.

## Done when
A Google account adds, its calendars appear in a space, and an edit in either place shows in the other within 2 minutes.

## Result (2026-11-25) — Google Calendar
Code: `crates/timestack-calendar/src/google.rs`, `oauth.rs`, `b64.rs`; `crates/timestack/src/providers.rs` (`sign_in`, `access_token`, `sync_google`, `push`, `push_delete`); store `meta`/`set_meta`, `put_item_quiet`, `delete_item_quiet`; UI: Add account › Google.
- Sign-in: `crates/timestack-calendar/src/oauth.rs` (PKCE S256, loopback redirect on `127.0.0.1:<free port>` with state check and a 5-minute limit, code exchange, refresh) and `crates/timestack/src/providers.rs`. The browser opens the provider's page; the refresh token goes to Windows Credential Manager, access tokens stay in memory and are refreshed a minute before they end. A refresh token the provider withdrew shows "Sign in again" under the account.
- Client IDs are set when TimeStack is built (`TIMESTACK_GOOGLE_CLIENT_ID`, `TIMESTACK_GOOGLE_CLIENT_SECRET`, `TIMESTACK_MS_CLIENT_ID`, passed through by `build/remote-build.sh`); a build without one says so in the Add account dialog. Registering the clients (Google Cloud "Desktop app", Microsoft Entra "Mobile and desktop" with `http://127.0.0.1` redirect) is the owner's step; this build has none.
- `TIMESTACK_MOCK_PROVIDER=http://127.0.0.1:<port>/` points sign-in and both APIs at a test server (only local addresses are accepted).
- New events made in TimeStack are stored under the provider's ID once it answers, so the next sync does not read them twice (the same fix now applies to CalDAV).
- Sync: the calendar list (free/busy-only calendars left out; reader calendars read-only), then events from 91 days back (60 before 2026-12-24) to 400 ahead with repeating events as single times. After the first full read, each sync asks only for events changed since the last one (`updatedMin`, with cancelled ones), so a sync with no changes is one small request per calendar; a full read once a day.
- Writes: PATCH with the event's ETag (a 412 means it changed at Google; the next sync reads it again), POST for new events, DELETE. One time of a repeating event is changed at Google.

Verified: Rust tests (PKCE lengths and the auth link; email from the ID token; the loopback answering a favicon request, returning the code, refusing a wrong state; a mock Google API for the calendar list, events, item mapping of timed, all-day, repeating and cancelled events, a PATCH refused with 412, DELETE, an expired token as 401). e2e with the sample backend. The release exe on this PC (`npm run e2e:app`) against a mock Google: sign-in through the loopback, token exchange, sync, an event shown in the agenda, and an edit sent as a PATCH with the new title.
Not verified: a real Google account (needs a registered client ID); Gmail (14).

## Result (2026-11-25) — empty client IDs
Code: `built_in` in `crates/timestack/src/providers.rs`. A build server passes an unset repository variable as an empty value; an empty client ID now counts as not set, so the dialog says sign-in is not set up instead of opening a sign-in that fails. Setting up the client ID: `docs/MAINTAINER-GUIDE.md`, part 4.
Verified: a Rust test (unset, empty and blank values are not set; a client ID is).

## Result (2026-11-26) — sign-in returns before the first sync
Code: `sign_in` in `crates/timestack/src/commands/accounts.rs`, `InFlight` and `sync_account` in `crates/timestack/src/sync.rs`, `DONE_PAGE`/`FAIL_PAGE` (`page!`) in `crates/timestack-calendar/src/oauth.rs`, the toast in `ui/src/components/Dialogs.svelte`.
- With a real Google account the browser showed "You're signed in" but Add account stayed on "Waiting for the browser…": the command waited for the whole first sync, which reads up to 2000 recent messages one at a time. The command now returns once the account is saved; the first sync runs on its own and `data-changed` refreshes the window when it ends (Settings › Accounts shows "Not synced yet" meanwhile, and a problem under the account).
- `sync_account` skips an account that is already syncing, so the 60-second loop (which finds a never-synced account due) does not read the same mailbox twice.
- The browser page after the redirect uses the window's look: the lock screen's layout, a 56 px accent tile with a check (danger color with an exclamation mark when sign-in did not finish), the 28 px title, Fluent neutrals, light or dark from `prefers-color-scheme`. Any change to it goes in `page!` and this section.

Verified: the remote build (Rust tests: the loopback page is the done page and follows the Windows theme).
Not verified: a real Google sign-in with this build on this PC.

## Result (2026-12-04) — times of a series
Code: `GEvent.recurring_event_id` kept as `Remote.series`, `Client::event`. A time of a repeating event is changed alone with a PATCH of its own ID, or every time with a PATCH of the event it comes from (read first, with its ETag). Every time is deleted with a DELETE of that event. See docs/features/20-event-editing-and-quick-add.md.

Verified: Rust test (the series ID of a time). Not verified: a real Google account.

## Result (2026-12-07) — guests
Code: `GAttendee`, `guests_body`, `send_updates`, `free_busy` in `crates/timestack-calendar/src/google.rs`; `push`, `free_busy` in `crates/timestack/src/providers.rs`.
- Events are read with their `attendees` (answers from `responseStatus`; you, the organizer and rooms left out) and `organizer`. Your own events send `attendees` when their guests were changed here; writes and deletes of events with guests add `sendUpdates=all`, so Google emails the invitations, changes and cancellations. Free/busy comes from `freeBusy`. See docs/features/45-guests.md.
- Each Google calendar is read again in full once after this change, so stored events have their guests.
- The sign-in permission does not change (`auth/calendar` covers `freeBusy`).

Verified: `guests_answers_invitations_and_free_busy`.
Not verified: a real Google account.

## Result (2026-12-24) — contacts
Code: `crates/timestack-calendar/src/contacts/google.rs`; `Provider::with_contacts` in `oauth.rs`.
- Google Contacts through the People API, once turned on for the account, with `auth/contacts` asked for only then. `connections.list` with a sync token (it lasts 7 days, then everyone is read again); changes with `updateContact` and the version just read. See docs/features/38-contacts.md. The API must be enabled in the Google Cloud project (docs/MAINTAINER-GUIDE.md, part 4); until it is, turning contacts on says that they are not available.

Verified: `google_reads_pages_then_changes_and_writes`.
Not verified: a real Google account.
