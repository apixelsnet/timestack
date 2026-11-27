# 06 — CalDAV and .ics

Phase 1.

## Scope
- iCloud, Fastmail, Nextcloud and other CalDAV servers with an app password.
- .ics links (subscribed, read-only, refreshed hourly) and one-off .ics imports.

## Notes
- Duplicates across accounts match by iCalendar UID and show once.

## Done when
An iCloud calendar syncs both ways; an .ics link refreshes; importing a file adds its events once.

## Result (2026-11-25) — CalDAV, calendar links and imports
Code: `crates/timestack-calendar/` (`ics.rs` reader and writer, `map.rs` events to items, `caldav.rs` client, `feed.rs` links, `xml.rs` WebDAV reader), `crates/timestack-os/` (secret store trait), `crates/timestack-win/src/credentials.rs` (Windows Credential Manager), `crates/timestack/src/sync.rs`, account commands in `commands.rs`, `Account` in `timestack-core/src/account.rs`, accounts in `timestack-store`; UI: Settings › Accounts, the Add account dialog (`Dialogs.svelte`).
- Add account: iCloud, Fastmail, Nextcloud or another CalDAV server (user name and app password; finds the principal, the calendar home and its event calendars), a calendar link (.ics or webcal://, read-only), or a calendar file (its events go to On this PC; the same file again changes them instead of adding copies, by UID).
- Sync: CalDAV every 2 minutes, links every hour, and Sync now. Items from 60 days back to 400 days ahead are kept; repeating events become one item per time, changed times replace theirs, removed and cancelled times are left out. Provider items are not written to the change log (the provider is the source). A sync problem shows under the account.
- Changes to a CalDAV event in TimeStack go to the server at once with its ETag (a stale version is refused by the server); new events in a CalDAV calendar are written there; deletes too. Events that repeat on the server are changed there (shown as such).
- Passwords: Windows Credential Manager (`TimeStack/<account id>`), never in the database.
- Time zones: IANA names, common Windows names (Outlook), UTC and floating times; shown in the PC's zone.
- No `quick-xml`: a 150-line reader for WebDAV answers (local names, attributes, entities, CDATA).

Verified: Rust tests (ICS reading of a Google-style file with folding, escapes, zones, alarms, repeats and exceptions; Windows zone names; write and read back; mapping with changed, removed and cancelled times; imports with stable IDs; WebDAV reading; a mock CalDAV server in a thread for discovery, REPORT, PUT with ETags, a refused stale PUT, DELETE and a refused password; webcal links). e2e with the sample backend (CalDAV account with a wrong then right password, link subscription and removal, file import twice). The release exe on this PC with a scratch folder (`npm run e2e:app`, Playwright over WebView2's CDP): subscribed to Google's public US holidays link over the network and showed its days in the month view.
Not verified: a real iCloud, Fastmail or Nextcloud account (needs an app password); pushing an edit to a real server.

## Result (2026-11-25) — the password goes only to the account's server
Code: `caldav::Client::new(base, …)` and `allowed` in `crates/timestack-calendar/src/caldav.rs`, `caldav_client` in `crates/timestack/src/sync.rs`, `feed::normalize`.
- The CalDAV password is sent only over HTTPS (plain HTTP only to this PC), only to the account's host or a sibling under its parent domain (iCloud's `pNN-caldav.icloud.com`), never to an address with `user:password@`; every request and every redirect is checked, and the client refuses HTTP once the account is HTTPS. The password is wiped from memory when the client is dropped.
- Calendar links with a user name or password in them are refused. Errors leave out the link, which is often a secret address.

Verified: unit tests (plain HTTP and credentials in the address refused; a server elsewhere, or a downgrade to HTTP at a sibling, refused before connecting; the local test server cannot send the password elsewhere); the release exe end to end (CalDAV checks unchanged).
Not verified: iCloud with a real account.

## Result (2026-11-26) — a sync writes only what changed
Code: `replace_calendar_items` in `crates/timestack-store/src/lib.rs`; `ensure_calendar`, `sync_account` and `sync_ics` in `crates/timestack/src/sync.rs`.
- Before, every CalDAV sync (every 2 minutes) and every calendar link refresh marked all of a calendar's events deleted and wrote each one back, 60 days back to 400 ahead, rewriting the search copy twice per event and rewriting the calendar record with a change-log row. Now only new, changed and removed events are written, and the window reloads only when something changed (01-foundation.md).
- The calendar link is fetched with the shared HTTP client (30 s timeout, as before).

Verified: store tests (see 01-foundation.md, 2026-11-26); the remote build.
Not verified: an iCloud or Fastmail account syncing with the new build on this PC.

## Result (2026-11-26) — answers read up to a limit
Code: `read_text`, `MAX_CALENDAR_BYTES` in `crates/timestack-calendar/src/lib.rs`; `feed::fetch`, `caldav::Client::dav`.
- A calendar link's address and a CalDAV server are typed by the person, so either can be hostile. Their answers are read up to 32 MB: a declared `Content-Length` over it is refused at once, and an answer without one is cut off while reading. The error says the answer is larger than 32 MB. Text is read as UTF-8, the iCalendar default (before, a `charset` in the header was honored).

Verified: unit tests (within the limit; declared length over it; no length, stopped while reading); the remote build.
Not verified: a real 32 MB calendar.

## Result (2026-11-27) — account status
Code: the Accounts section in `ui/src/views/Settings.svelte`, `accountTone`, `attention` in `ui/src/lib/health.ts`.
- Settings › Accounts starts with a **Status** row: **All connected** (green), **Not synced yet** or **Syncing…** (yellow), **Problem** or **Not working** (red, every account failing), with how many accounts have a problem, and **Sync now**.
- Each account has its own mark (Connected, Syncing…, Not synced yet, Problem). A problem shows the server's reason in red under the account, a red row border, "Last synced" instead of "Synced", and a red mark beside Accounts in Settings and on the rail's Settings button.
- The sample backend fails to sync an account whose address is at `fail.example`, for the tests.

Verified: e2e on the sample (`ui/e2e/status.spec.ts`); `npm run check`.
Not verified: the Windows build with a failing server.
