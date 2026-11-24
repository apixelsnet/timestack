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
