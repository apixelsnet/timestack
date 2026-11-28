# 29 — Storage, backup and import

Phase 4.

## Scope
- Offline mail limits and cache; encrypted backups to a folder or the home server; import from Thunderbird, Outlook and files.

## Notes
- Backups hold settings and TimeStack's own items; calendars and mail come back from their accounts.

## Done when
A backup restores onto a fresh install.

## Result (2026-11-25)
Code: `crates/timestack-store/src/backup.rs` (what a backup holds, seal and open, restore), `crates/timestack/src/backup.rs` (folder, password, automatic backups, keep), `crates/timestack-mail/src/import.rs` (mbox, Thunderbird `prefs.js`), `import_raw`, `thunderbird`, `free_space` in `crates/timestack/src/mail.rs`; Settings › Storage, Backup and Import (`ui/src/views/Settings.svelte`).
- Backups: settings, spaces, TimeStack's own calendar, events and tasks (repeating ones as the series), habits and countdowns, as JSON sealed with XChaCha20-Poly1305 under a key from the password through Argon2id (header authenticated). Files are `TimeStack backup <date> <time>.tsbackup` (`TimeStack Preview backup …` from a pre-release, which lists and removes only its own) in Documents\TimeStack Backups or a chosen folder; a shared folder reaches a home server. Every day or week (Back up automatically), the oldest removed past Keep. The password is kept in Credential Manager (`TimeStack/backup-password`) so automatic backups run; restoring needs it typed.
- Restore: on a new PC, set the folder, pick a backup and type its password. Records go back over the ones with the same IDs; accounts are added again for their calendars and mail.
- Storage: Mail on this PC shows how many emails and how many bytes; mail older than the offline period loses its body and raw form after each sync (Free up space does it now). Its line stays in the list.
- Import: .ics files (into a space); .eml and .mbox files into the Archive of a chosen mailbox, on this PC only (read, star and folder changes stay local); Thunderbird: IMAP accounts from `prefs.js` open Add a mailbox filled in (the password is not read), and Local Folders mailboxes import into the Archive. Importing again skips emails already there (by Message-ID).
- Decided: "the home server" is a shared folder; Outlook .pst files are not read (no open reader), so Outlook data comes from the account itself, or as .ics and .eml files; Thunderbird calendars come as an .ics export.
Verified: Rust tests (seal and open, wrong password, changed file, not a backup, restore into an empty store with the series repeating; mbox splitting with >From; Thunderbird TLS, STARTTLS and Local Folders accounts); e2e (password rules, backup, wrong and right password on restore, mail storage, .eml import twice, Thunderbird account and folder, prefilled mailbox); the release exe: an encrypted backup with nothing readable inside, restored onto a second, empty install (both own events back), a Thunderbird profile's account found and its mbox and an .eml imported into the Archive.
Not verified: a backup on a network share; a large mbox.

## Result (2026-11-25) — the database is encrypted
Code: `vendor/libsqlite3-sys` (a trimmed copy of libsqlite3-sys 0.40.0 that builds SQLite3 Multiple Ciphers 2.7.1 with SQLite 3.54.1; `[patch.crates-io]` in `Cargo.toml`), `build/fetch-sqlite3mc.sh` (pinned, SHA-256 checked; in the build image, the macOS workflow and the Flatpak), `crates/timestack-store/src/crypt.rs` (key, file state, `encrypt_file`), `Store::open_encrypted`, `crates/timestack/src/db.rs` (key in the credential store as `TimeStack/database-key`; opening and converting).
- Every page of `timestack.db` (and its WAL) is encrypted with ChaCha20-Poly1305 under a random 256-bit key; only that cipher is compiled in. Temporary tables and sorts stay in memory; deleted content is overwritten. Search (FTS5) works as before.
- A new database is created encrypted. An older, unencrypted one is converted on the tray app's first start: an encrypted copy is written with `VACUUM INTO`, opened with the key and checked, and only then put in place; on any error the old file stays and TimeStack tries again next start.
- When the credential store cannot be used, the database stays unencrypted rather than locking you out. An encrypted database is never opened without its key; the message says to move PCs with a backup or a settings file.
- A portable copy stays unencrypted: its data folder is carried to other PCs, and the key would stay behind. Settings › Privacy and security says so.
- Backups are unchanged (their own password); restoring onto a new PC needs no database key.

Verified: unit tests (key round trip and Debug hiding it, file URIs, an encrypted file holds no readable titles and searches, a wrong key and no key refused, an unencrypted file converted with its data and search index, no copy left behind, readers do not convert, the tray app does, a portable copy stays readable); the Windows build with clang-cl (`vendor/libsqlite3-sys/sqlite3mc.c`); the release exe end to end (the new database is encrypted; every check now reads through the app).
Not verified: converting a real 0.1.0 database on Windows (the unit test converts one on Linux); a large mailbox's speed.

## Result (2026-11-25) — settings file
Code: `crates/timestack-core/src/settings_file.rs` (the file, the device-only keys, merging), `crates/timestack/src/settings_io.rs` (writes to Downloads, imports), `export_settings` and `import_settings` in `crates/timestack/src/commands.rs`; Settings › Backup and restore › Settings file in `ui/src/views/Settings.svelte`; the setup's Import your settings (35).
- Export settings writes `TimeStack settings <date>.json` to Downloads: `{"timestack": "settings", "version": 1, "exported", "settings", "spaces"}`. No passwords, keys, tokens or accounts.
- Settings that belong to one PC are left out of the file and kept on import: start with Windows, when Windows starts, closing, keep ready, backup folder and schedule, copies in other calendars, updates, preview builds, jump list, MCP, signatures, the first-start setup, the app lock.
- Import settings lays the file's settings over this PC's, adds or updates its spaces, re-registers the quick add shortcut if it changed, and reloads the window. A file of another kind or a newer version is refused.

Verified: core unit tests (round trip without device keys; merging keeps this PC's own; other files and newer versions refused; a file cannot turn off the app lock); e2e on the sample (export downloads the file without device keys; import adds a space and changes the theme; a wrong file is refused; the setup imports a file and goes on to accounts); the release exe end to end (export on one install, import on a fresh one keeps its own settings).

## Result (2026-11-27) — importing settings while a change waits
Code: `importSettings` in `ui/src/components/Welcome.svelte` and `ui/src/views/Settings.svelte`.
- A settings change is saved 250 ms after it is made. Importing a settings file in that time read the file's settings, then the waiting save wrote the old ones over them, and the window kept the old ones too (the theme stayed as it was). Both imports now save any waiting change first.

Verified: `welcome.spec.ts` "imports their settings" fails on main and passes three runs in a row with the change; the full e2e suite.

## Result (2026-11-27) — backup status
Code: `bkTone`, `backupNow` in `ui/src/views/Settings.svelte`, `backupTone` in `ui/src/lib/health.ts`.
- Back up now shows a status mark: **Not set up** (no password) and **No backup yet** in yellow, **Overdue** in yellow when the last backup is older than 2 days (every day), 8 days (every week) or 30 days (automatic backups off), **Backing up…**, **Backed up** in green, and **Failed** in red with the reason until a backup succeeds.

Verified: e2e on the sample (`ui/e2e/status.spec.ts`); `npm run check`.
Not verified: the Windows build; Overdue and Failed only by reading the code.

## Result (2026-11-28) — less said about where secrets are kept
Code: `ui/src/views/Settings.svelte`, `ui/src/components/Dialogs.svelte`, `Welcome.svelte`, `EncryptionKeys.svelte`; the error in `open` in `crates/timestack/src/db.rs`.
- Text in the window no longer names the cipher, Windows Credential Manager or the data folder's path: data "is encrypted. A copy of them cannot be read on another PC."; passwords and keys "are protected by Windows"; sign-in passwords and AI keys are "kept safe on this PC"; About › Your data says "Kept on this PC." (Open folder stays). The error for a database whose key is missing no longer names the credential store. PRIVACY.md and SECURITY.md still describe the design in full, as the source is public.

Verified: e2e on the sample (`ui/e2e/ai.spec.ts`, `mail.spec.ts` with the new wording); the remote build.
