# 05 — Microsoft accounts

Phase 1.

## Scope
- Microsoft identity platform sign-in with PKCE (personal and work accounts).
- Microsoft Graph calendars: delta sync and writes.

## Notes
- Client ID at build time (`TIMESTACK_MS_CLIENT_ID`). Outlook mail arrives in 14.

## Done when
A Microsoft 365 and an Outlook.com account both sync both ways.

## Result (2026-11-25) — Microsoft calendars
Code: `crates/timestack-calendar/src/graph.rs`, `oauth.rs`; `crates/timestack/src/providers.rs` (`sync_microsoft`); UI: Add account › Microsoft 365 or Outlook.com.
- Sign-in: `crates/timestack-calendar/src/oauth.rs` (PKCE S256, loopback redirect on `127.0.0.1:<free port>` with state check and a 5-minute limit, code exchange, refresh) and `crates/timestack/src/providers.rs`. The browser opens the provider's page; the refresh token goes to Windows Credential Manager, access tokens stay in memory and are refreshed a minute before they end. A refresh token the provider withdrew shows "Sign in again" under the account.
- Client IDs are set when TimeStack is built (`TIMESTACK_GOOGLE_CLIENT_ID`, `TIMESTACK_GOOGLE_CLIENT_SECRET`, `TIMESTACK_MS_CLIENT_ID`, passed through by `build/remote-build.sh`); a build without one says so in the Add account dialog. Registering the clients (Google Cloud "Desktop app", Microsoft Entra "Mobile and desktop" with `http://127.0.0.1` redirect) is the owner's step; this build has none.
- `TIMESTACK_MOCK_PROVIDER=http://127.0.0.1:<port>/` points sign-in and both APIs at a test server (only local addresses are accepted).
- New events made in TimeStack are stored under the provider's ID once it answers, so the next sync does not read them twice (the same fix now applies to CalDAV).
- Sync: `/me/calendars`, then `calendarView/delta` per calendar in UTC with 200 events a page; the delta link is kept (`meta`), so later syncs read only changes and removals; an expired link (410) starts again. Series masters are left out (their times come as occurrences); occurrences and exceptions are read-only here.
- Writes: PATCH `/me/events/<id>`, POST to the calendar, DELETE.

Verified: Rust test with a mock Graph (email, calendar color, delta over two pages with a removal, timed and all-day mapping, the next delta link, the write body). The release exe against a mock Microsoft: sign-in (email from Graph `/me` when the ID token has none), sync, event shown.
Not verified: a real Microsoft 365 or Outlook.com account; Outlook mail (14).

## Result (2026-11-25) — empty client IDs
Code: `built_in` in `crates/timestack/src/providers.rs`. A build server passes an unset repository variable as an empty value; an empty client ID now counts as not set, so the dialog says sign-in is not set up instead of opening a sign-in that fails. Setting up the client ID: `docs/MAINTAINER-GUIDE.md`, part 5.
Verified: a Rust test (unset, empty and blank values are not set; a client ID is).

## Result (2026-11-26) — links stay on Graph
Code: `same_origin` in `crates/timestack-calendar/src/lib.rs`, used by `graph::Client::delta` and To Do paging in `tasks.rs`; `own_link` in `crates/timestack-mail/src/graph.rs`.
- `@odata.nextLink` and `@odata.deltaLink` come from the server's answers and the delta link is stored for the next sync. Each is now followed, with the access token, only when its scheme, host and port are the API's own; anything else fails with "the server pointed to another address; nothing was sent there". Before, any address was followed with the token.
- Graph and token answers are read up to 16 MB and 1 MB.

Verified: unit tests (another host, plain http, another port, a stored link elsewhere, not a link; all refused before sending); the remote build.
Not verified: a real Microsoft account with this build.

## Result (2026-12-04) — times of a series, and notes kept
Code: `MsEvent.series_master_id` kept as `Remote.series`, `Client::event`, `graph_body` in `crates/timestack/src/providers.rs`. Occurrences and exceptions can be changed now: alone with a PATCH of their own ID, or every time with a PATCH of the series (read first). Every time is deleted with a DELETE of the series. A change sends the notes only when they were changed here, as Outlook gives only their start. See docs/features/20-event-editing-and-quick-add.md.

Verified: Rust test (the series ID of an occurrence). Not verified: a real Microsoft account.

## Result (2026-12-07) — guests
Code: `MsAttendee`, `is_organizer`, `guests_body`, `schedule` in `crates/timestack-calendar/src/graph.rs`; `push`, `free_busy` in `crates/timestack/src/providers.rs`.
- Events are read with their `attendees` (answers from `status.response`; rooms left out) and, when `isOrganizer` is false, `organizer`. Your own events send `attendees` when their guests were changed here; Outlook emails the invitations, changes and cancellations itself. Free/busy comes from `getSchedule` (`Prefer: outlook.timezone="UTC"`); personal accounts, which Microsoft does not offer it for, show every guest as "Not shared" with a one-line note. See docs/features/45-guests.md.
- Outlook notes are now compared with the event as it was before the change (`push_scoped` takes it), so changed notes are sent; before, the saved item was compared with itself.
- Each Microsoft calendar is read again in full once after this change. The sign-in permission does not change (`Calendars.ReadWrite` covers `getSchedule`).

Verified: `guests_answers_and_free_busy`.
Not verified: real work, school and Outlook.com accounts.

## Result (2026-12-24) — contacts
Code: `crates/timestack-calendar/src/contacts/graph.rs`; `Provider::with_contacts` in `oauth.rs`.
- The Contacts folder of the account, once turned on, with `Contacts.ReadWrite` asked for only then. `contactFolders/<id>/contacts/delta` with IDs that stay (`IdType="ImmutableId"`); each changed person is then read whole. Contacts in other folders are not read. See docs/features/38-contacts.md.

Verified: `outlook_follows_a_folder_and_writes`.
Not verified: real work, school and Outlook.com accounts.
