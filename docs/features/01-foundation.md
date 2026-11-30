# 01 — Foundation

Phase 1.

## Scope
- Cargo workspace with Huedra's lint table and a small, fast release profile (`opt-level = "s"`).
- Crates: core, store, calendar, mail, ai, os, win, window, and the `timestack` exe.
- SQLite store (rusqlite, bundled, FTS5) with numbered migrations.
- Every record has a time-ordered ID, `updated` time, the device that changed it, and a soft delete; every write also adds a change-log row (ready for 32).
- Logging to a rolling file in the data folder.
- Build container on the build server (`build/Dockerfile`, `build/ci.sh`, `build/remote-build.sh`).

## Notes
- Data folder: `%LOCALAPPDATA%\TimeStack` (database `timestack.db`, `logs\`, `last-start.txt`, `newest-build.txt`); `%LOCALAPPDATA%\TimeStack Preview` for a pre-release (docs/features/30-packaging-and-updates.md).
- IDs are 128-bit: 48-bit milliseconds then 80 random bits, written as 26 Crockford base32 characters, so they sort by creation time.
- Device ID: made once on first start, stored in the `meta` table.

## Done when
The release build runs, creates the database, and a second start migrates nothing and reads it back.

## Result (2026-11-25) — first build
Code: `Cargo.toml` (workspace, lint table, size-first release profile), `crates/timestack-core/`, `crates/timestack-store/` (`schema.rs` migration 1, `lib.rs`), `crates/timestack/src/paths.rs`, `build/Dockerfile`, `build/ci.sh`, `build/remote-build.sh`.
- IDs: `timestack_core::Id` (48-bit ms + 80 random bits, Crockford base32). Device ID made on first open and kept in `meta`.
- Tables: `meta`, `records` (spaces, calendars, habits, countdowns as JSON with position), `items` (indexed date columns + JSON), `items_fts` (FTS5 over title, notes, place; kept by triggers), `change_log` (every put and delete, with device and time). Deletes set `deleted`.
- New databases start with Life, Work and Studio and the "On this PC" calendar.
- Data folder `%LOCALAPPDATA%\TimeStack`, or `TIMESTACK_DATA_DIR` for tests. Log: `logs\timestack.<date>.log`, daily, 7 kept.
- Build container reuses Huedra's base layers and adds Node 24 for the front end. Huedra's `+crt-static` flag is not used: tauri-build already links the VC runtime statically, and both together removed the UCRT (link errors `wcslen`, `round`).
- jiff 1.0 names the zoned type `ZonedDateTime`.

Verified: `build/ci.sh` green (fmt; clippy Linux and Windows with `-D warnings`; cargo deny licenses, bans, sources; 17 core and 6 store tests; docs). On this PC with a scratch data folder: `timestack add` created the database (schema 1, seeded spaces), wrote items and change-log rows; reopening migrated nothing.
Not verified: cargo deny advisories (not run yet; needs the advisory database volume).

## Result (2026-11-26) — less work per sync, faster reads
Code: migration 4 in `crates/timestack-store/src/schema.rs`; `init`, `replace_calendar_items` and `items_between` in `crates/timestack-store/src/lib.rs`; `crates/timestack/src/net.rs`; `ensure_calendar` and `sync_account` in `crates/timestack/src/sync.rs`; `access_token` in `crates/timestack/src/providers.rs`; `onAccountsChanged` in `ui/src/lib/backend/` and `ui/src/lib/state.svelte.ts`; `[profile.release]` in `Cargo.toml`.
- Schema 4. The search copy of an item (`items_fts`) is rewritten only when its title, notes or place change (`AFTER UPDATE OF title, notes, location`), no longer on a soft delete or a rewrite that left them the same. New indexes: `items_by_end` (a day range reads the items that end in or after it, not every item since the first; the query writes `+date` so SQLite takes it), `items_by_calendar` (one calendar's items), `messages_list` (folder, pinned, date: a page of mail comes off the index without sorting the folder; replaces `messages_by_folder`), `messages_unread` (partial and covering: unread counts read only unread rows).
- A provider calendar is replaced by writing only new and changed items and marking the missing ones deleted; unchanged rows are left alone. It returns how many changed. A calendar record that a sync leaves the same is not written again, so syncs no longer add change-log rows.
- A sync that changed nothing sends the window `accounts-changed`, which rereads only the accounts (for "Synced … ago"). `data-changed`, which rereads everything, comes with changes, an error that appeared or cleared, or an account's first sync. IMAP counts flag changes and removals as changes.
- SQLite runs with `synchronous=NORMAL` in WAL mode: still consistent after a crash or power loss, with disk syncs at checkpoints rather than on every commit. What can be lost is the last moments of writes before a power loss. Backups checkpoint first, as before.
- HTTP: one client each for the calendar, task and sign-in APIs and calendar links (30 s), mail (60 s) and AI (180 s), kept in `AppState`; idle connections are kept 150 s, past the 2 minutes between syncs. The clients hold no credentials, cookies or default headers; each request carries its own token or key. CalDAV (its redirect rule guards the password), the updater and one-click unsubscribe keep clients of their own. Renewing a Google or Microsoft token now has the 30 s timeout; before it had none, and a token service that never answered held that account's sync until TimeStack restarted.
- Release profile: `opt-level = "s"` instead of `"z"`: optimized for speed where it costs little size; LTO, one codegen unit, `panic = "abort"` and `strip` stay. Measured on the Windows build: `timestack.exe` 8.84 MB with `"z"`, 9.93 MB with `"s"`, 13.13 MB with `3`; the installer 3.29 MB, 3.60 MB, 4.40 MB. `3` was left out for its size.

Verified: store tests (only changed items written and counted; the same list writes nothing; a dropped item comes back when listed again; replacing one calendar leaves the others and local items; search follows soft deletes and renamed titles, FTS integrity check passes; a schema 3 database upgrades and its search follows edits; the four hot queries use their indexes, by `EXPLAIN QUERY PLAN`); the same plans checked by hand on SQLite 3.49 with 3,000 items and 5,000 messages; the remote build (fmt, clippy Linux and Windows, deny, tests, docs, release); e2e on the sample (68 pass); on this PC, a portable copy of the published 0.2.1 made a schema 3 database with two events, and the new exe opened it: schema 4, the new indexes there and `messages_by_folder` gone, the narrowed trigger, both events kept and found by search with a third one added, FTS integrity check passes.
Not verified: timings on a large mailbox or calendar on this PC; a real Google, Microsoft or IMAP account syncing with the new build.

## Result (2026-11-30) — schema 7
Code: `crates/timestack-store/src/schema.rs`; `where_clause` and `mail_size` in `crates/timestack-store/src/mail.rs`.
- Schema 7 adds three indexes and changes no rows: `messages_prune` (removing old bodies, after every round of syncs), `messages_starred` and `messages_files` (the Starred and Files lists). In those two lists the account filter is written `+m.account`: the window always filters by account, and without the `+` SQLite took `messages_by_account` and sorted every email of the accounts instead.
- `mail_size` (Settings › Storage) uses `OCTET_LENGTH`: it no longer reads every body, and counts bytes rather than characters.

Measured as in docs/features/14 (2026-11-30): Starred 28.0 ms → 0.17 ms, Files 25.8 ms → 0.19 ms, removing old bodies with none to remove 10.2 ms → 0.02 ms, Storage size 133.2 ms → 10.0 ms; the inbox list, not changed, 0.17 ms and 0.18 ms.

Verified: Rust tests `pruning_and_the_starred_and_files_lists_use_their_indexes` (by `EXPLAIN QUERY PLAN`, with and without accounts), `places_carry_the_flags_and_sizes_count_bytes`; the upgrade tests from schemas 3 and 5 reach schema 7.
Not verified: the upgrade of the database on this PC.
