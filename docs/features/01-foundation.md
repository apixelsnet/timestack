# 01 — Foundation

Phase 1.

## Scope
- Cargo workspace with Huedra's lint table and a size-first release profile.
- Crates: core, store, calendar, mail, ai, os, win, window, and the `timestack` exe.
- SQLite store (rusqlite, bundled, FTS5) with numbered migrations.
- Every record has a time-ordered ID, `updated` time, the device that changed it, and a soft delete; every write also adds a change-log row (ready for 32).
- Logging to a rolling file in the data folder.
- Build container on the build server (`build/Dockerfile`, `build/ci.sh`, `build/remote-build.sh`).

## Notes
- Data folder: `%LOCALAPPDATA%\TimeStack` (database `timestack.db`, `logs\`, `last-start.txt`); `%LOCALAPPDATA%\TimeStack Preview` for a pre-release (docs/features/30-packaging-and-updates.md).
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
