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
- Backups: settings, spaces, TimeStack's own calendar, events and tasks (repeating ones as the series), habits and countdowns, as JSON sealed with XChaCha20-Poly1305 under a key from the password through Argon2id (header authenticated). Files are `TimeStack backup <date> <time>.tsbackup` in Documents\TimeStack Backups or a chosen folder; a shared folder reaches a home server. Every day or week (Back up automatically), the oldest removed past Keep. The password is kept in Credential Manager (`TimeStack/backup-password`) so automatic backups run; restoring needs it typed.
- Restore: on a new PC, set the folder, pick a backup and type its password. Records go back over the ones with the same IDs; accounts are added again for their calendars and mail.
- Storage: Mail on this PC shows how many emails and how many bytes; mail older than the offline period loses its body and raw form after each sync (Free up space does it now). Its line stays in the list.
- Import: .ics files (into a space); .eml and .mbox files into the Archive of a chosen mailbox, on this PC only (read, star and folder changes stay local); Thunderbird: IMAP accounts from `prefs.js` open Add a mailbox filled in (the password is not read), and Local Folders mailboxes import into the Archive. Importing again skips emails already there (by Message-ID).
- Decided: "the home server" is a shared folder; Outlook .pst files are not read (no open reader), so Outlook data comes from the account itself, or as .ics and .eml files; Thunderbird calendars come as an .ics export.
Verified: Rust tests (seal and open, wrong password, changed file, not a backup, restore into an empty store with the series repeating; mbox splitting with >From; Thunderbird TLS, STARTTLS and Local Folders accounts); e2e (password rules, backup, wrong and right password on restore, mail storage, .eml import twice, Thunderbird account and folder, prefilled mailbox); the release exe: an encrypted backup with nothing readable inside, restored onto a second, empty install (both own events back), a Thunderbird profile's account found and its mbox and an .eml imported into the Archive.
Not verified: a backup on a network share; a large mbox.
