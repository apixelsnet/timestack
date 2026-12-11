# 29 — Storage, backup and import

Phase 4.

## Scope
- Offline mail limits and cache; encrypted backups to a folder or the home server; import from Thunderbird, Outlook and files.

## Notes
- Backups hold settings and TimeStack's own items; calendars and mail come back from their accounts.

## Done when
A backup restores onto a fresh install.

## Result (2026-11-25)
Code: `crates/timestack-store/src/backup.rs` (what a backup holds, seal and open, restore), `crates/timestack/src/backup.rs` (folder, password, automatic backups, keep), `crates/timestack-mail/src/import.rs` (mbox, Thunderbird `prefs.js`), `import_raw`, `thunderbird`, `free_space` in `crates/timestack/src/mail/import.rs`, `crates/timestack/src/mail/mod.rs`; Settings › Storage, Backup and Import (`ui/src/views/Settings.svelte`).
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
Code: `crates/timestack-core/src/settings_file.rs` (the file, the device-only keys, merging), `crates/timestack/src/settings_io.rs` (writes to Downloads, imports), `export_settings` and `import_settings` in `crates/timestack/src/commands/data.rs`; Settings › Backup and restore › Settings file in `ui/src/views/Settings.svelte`; the setup's Import your settings (35).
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

## Result (2026-11-30) — older email only when asked, after its cost
Code: `crates/timestack/src/older.rs` (costs, start, stop, status, the download); `Period`, `Read::Older`, `keep_older`, `read_up_to`, `uids_not_here` and `newest_only` in `crates/timestack/src/mail/mod.rs`, `crates/timestack/src/mail/sync.rs`; `all` in `missed.rs`; `is_gmail` and `gmail_archived_since` in `crates/timestack-mail/src/imap.rs`; `mail_average` in `crates/timestack-store/src/mail.rs`; the `mail_older_*` commands and the `older-mail` event; `ui/src/components/OlderMail.svelte`, the Storage section of `ui/src/views/Settings.svelte`, `loadOlder` in `state.svelte.ts`.
- Decided by the owner: the person chooses whether to download all email, after a warning of what it costs.
- Choosing a longer Offline mail period opens **Download older email?** and does not set it yet. The dialog counts, on the servers, the emails of the period that are not here, and lists each mailbox with its count and size, with none chosen. For those chosen it shows disk space (the count times the average size of the mailbox's emails here), internet data, the fewest days, the limit, and that searching and syncing can be slower. **Download**, **Change without downloading** or **Cancel**. A shorter period is set at once. **Download older email** opens it for the period that is set.
- IMAP and Gmail syncs, with their one-time check for skipped emails, read at most 90 days (`SYNC_DAYS`), also for a new mailbox. All mail goes back to 1970, not 10 years, and removes no bodies.
- The period agreed to is kept in `meta` (`older:<account>`) until all of it is here. A run takes the shorter of that and the Offline mail period, and looks before each batch whether it was stopped or the period changed. There is no list of emails to keep: what is left is what the server has and this PC does not, so a restart goes on from there. `older-got:<account>` starts it again after a folder was rebuilt on its server; Stop removes both.
- It has its own connection, beside the syncs: 10 emails at a time, newest first in each folder, each written on a thread for database work, with a pause of 5 ms. At most 1 GB a day for each mailbox (`older-day:<account>`; the batch that reaches it is finished). Google allows Workspace accounts 2,500 MB a day over IMAP and can suspend one above that for up to 24 hours (Google Workspace Admin Help, Gmail bandwidth limits).
- A refused batch is asked for one email at a time. An email is given up after 3 tries, and how many were is shown. After 5 batches in a row of which nothing came, or another problem, it waits 5 minutes. The tries are not kept through a restart.
- IMAP: inbox, Sent and Archive, up to the last UID a sync read. When that is 0 (nothing recent), emails that the next sync will read are left out by date. Emails to ask for again (`missed`) are left to the syncs. On Gmail (`X-GM-EXT-1`), the archive leaves out what is in the inbox, Sent or Drafts. Google sign-in: `older_than:2d`, so that new email is still announced, without Spam, Trash and Drafts.
- Rules only sort and mute older email. It is not announced or answered.
- Each sync listed the flags of every email here in a folder, every 2 minutes. Past 2,000 emails it now lists those of the newest 2,000, and all of them once an hour (`imap-flags:`).
- Not for Outlook: the link for its next sync tells only of changes to the email its first sync took in, so older email would never be updated. The dialog says so. Outlook's first sync still reads the whole period.
- Not done: text of emails removed earlier is not downloaded again; it is read when an email is opened.

Verified: Rust tests `a_days_limit_starts_again_the_next_day`, `gmail_is_asked_only_for_settled_email_outside_trash_spam_and_drafts`, `an_email_is_given_up_after_three_tries`, `a_download_runs_once_and_waits_its_time`, `syncs_read_at_most_90_days_and_all_mail_has_no_first_day`, `only_the_newest_emails_of_a_large_folder_are_looked_at_each_time`, `older_email_is_never_news`, `gmail_is_known_by_its_extension_and_its_archive_leaves_out_other_folders` and `the_average_size_is_of_emails_kept_whole`; the remote build (194 Rust tests); e2e on the sample (`ui/e2e/mail-older.spec.ts`, 4 tests; the full suite, 145 pass). `e2e:app` on the release exe with GreenMail (94 pass): with a local IMAP server, 29 older emails are counted as Gmail and 30 otherwise; a longer period alone downloads none; Stop, going on, and a refused email that comes when asked for again; a rule that deletes does not, and one that sorts does; folders with only older email; no email twice; a sync keeps them and reads none again. One older email comes from a mock Gmail server, and Outlook is not offered. A one-time run of the same exe with 3,005 older emails: closed by force after at least 600, it went on after the restart by itself and asked only for the 2,399 that were left. Meanwhile a list and the counts took at most 17 ms together; after it, two syncs took 45 and 34 ms.
Not verified: real accounts; real Gmail's All Mail search and download limits; the daily limit, giving up after 3 tries, the stop after 5 batches, a rebuilt folder and a changed period during a download in the running app; gigabytes of email, more than 3,005 older emails, or emails of a usual size (those in the tests are small); how close the size estimate is; the hourly look at older flags in the running app; a full disk; that no notification is shown.

## Result (2026-11-30) — the progress of older email, where it can be found
Code: `olderNow`, `showOlder` and `loadOlder` in `ui/src/lib/mail-state.svelte.ts`; the title bar in `ui/src/App.svelte`; the Storage section of `ui/src/views/Settings.svelte`; `ui/src/components/OlderMail.svelte`.
- The owner started a download in 1.1.0-beta.10 and could not find its progress, which was only a row of text in Settings › Storage. No test of the real app had looked at it in the window.
- While a download has not ended, the title bar says how far it is on every page: "Downloading email 34%" (of all that are downloading), or that it counts, starts, waits after a problem, or goes on tomorrow. It opens Settings › Storage, where the row now has a progress bar. The message at the start has **Show progress**, and one says when a download ends. "Mail on this PC" is counted again when a download starts or ends.
- The percentage is of this run. After a restart, it starts again with what is left.
- Restoring a backup is on a page of its own (doc 03), with a search.

Seen on the owner's PC, in 1.1.0-beta.10: the owner saw 7 unread for the last 90 days both in Gmail and in TimeStack (IMAP), and that the cost was shown. After the download started, that inbox had 1,206 unread, which its stacks add up to, and the Mail button showed 999+. The database had grown from 438 MB to 811 MB when last looked at, and was still growing. The log had no problem with the download.
Verified: e2e on the sample (`settings-pages.spec.ts`: the title bar on Today, Calendar and Mail, the progress bar, Stop, and the message at the start). `e2e:app` on the release exe (98 pass), with a local IMAP server: the title bar shows the download, opens the progress bar in Settings › Storage (of all 29 emails), and no longer shows it after Stop.
Not verified: the message at the end; the title bar's other texts; the end of the owner's download, and its size and time against the estimate.

## Result (2026-12-01) — the password and folder of backups in windows
Code: `BackupPasswordDialog` and `BackupFolderDialog` in `ui/src/views/settings/`, `ui/src/components/NewPassword.svelte`.
- **Set password** or **Change password** opens a window where the password is typed twice. The folder shows in full, and **Change** opens a window for its path; left empty, it is the default folder. The page reads the backups again once the new folder is saved, not after a fixed 0.6 s. How backups are made and locked did not change.

Verified: e2e (`ui/e2e/backup.spec.ts`, `status.spec.ts`, `settings-pages.spec.ts`).
Not verified: the exe (the backup steps of `e2e:app` are updated, but are skipped on this PC); a USB drive or shared folder.

## Result (2026-12-01) — restoring in a window, and the setup's password typed twice
Code: `RestoreBackup` and `RestoreDialog` in `ui/src/views/settings/`, `ui/src/components/Welcome.svelte`, Import in `Settings.svelte`.
- **Restore** opens a window that says what is replaced and asks for the password. A wrong one is said there and cleared.
- The first-start setup asks for a new backup password twice too.
- The mailbox for imported email has a row of its own, as Local Folders from Thunderbird use it too.

Verified: e2e (`ui/e2e/backup.spec.ts`, `welcome.spec.ts`).
Not verified: the exe (its backup steps are skipped on this PC).

## Result (2026-12-01) — the email of removed accounts in Storage
Code: Storage in `ui/src/views/Settings.svelte`. It shows how many emails of a removed account are left to delete. **Email of removed accounts** is there only when earlier versions left some, and **Delete email** asks first. See 14-mail-accounts-and-reading.md, also for what stays. **Mail on this PC** is counted again when a deletion ends. **Database** keeps its size.

Verified: e2e (`ui/e2e/removed-mail.spec.ts`). The exe on this PC, with email left by 1.1.0-beta.14: the row, the question, **Deleting…**, and no row when it was done (14-mail-accounts-and-reading.md).
Not verified: email of several removed accounts at once, in the exe.

## Result (2026-12-01) — backups of the Store copy, of a new copy, and of test runs
Code: `own_prefix`, `listed_prefixes`, `files`, `is_blank` and `run_if_due` in `crates/timestack/src/backup.rs`; `STORE_BACKUP_PREFIX` in `crates/timestack-core/src/channel.rs`; `Backup::is_blank` in `crates/timestack-store/src/backup.rs`; `ScopedSecrets` in `crates/timestack-os/src/lib.rs`; `secrets` in `crates/timestack/src/app.rs`; `scratch_dir` and `downloads` in `crates/timestack/src/paths.rs`; `ui/e2e-app/run.mjs`.
- Found while the Microsoft Store copy was prepared: `e2e:app` made backups in the real folder. A scratch folder (`TIMESTACK_DATA_DIR`) only had a database key of its own. The backup password was the real one, and its backup folder was the one in Documents. A new data folder has no last backup, so it made one 3 seconds after each start, and could have removed real ones from the 31st on. No step of the run looked at that folder.
- The same could happen to people. The Store copy and a release from GitHub on one PC have the same backup password, folder and names. The first backup of the new copy, with nothing in it, would have been the newest one when moving to it, and each copy could have removed the backups of the other.
- The backups of the Store copy now begin with `TimeStack Store backup`. It also lists those of a release from GitHub, for people who switch, by the time in their names. Each copy removes only its own.
- A copy with no account and nothing made by the person (events, tasks, habits, countdowns, focus sessions, contacts) makes no automatic backup. This also helps after a new install, when the password is still there. **Back up now** always makes one.
- On a scratch folder, all secrets have the name of that folder at the end, so no real one is read, replaced or removed, and backups and exports go to that folder. Before, an export could replace one of the same name in Downloads, and the run then removed it. Another `USERPROFILE` for the run was tried instead, but the window does not open with one. `e2e:app` refuses a program without this before it starts it, and fails if the real backups, or what TimeStack saved in the real Downloads, changed. As it no longer depends on what is saved on the PC, it always checks backups and AI.

Verified: Rust tests (secrets apart from the real ones; which backups each copy lists and removes, in order of time; a new copy has nothing to back up, and a contact is enough). On this PC, `ui/e2e-app/run.mjs`: 126 checks, twice, the second time with its last change. They now include a backup that is restored into a new copy, and AI. The app lock is left out, as Windows Hello is not set up here. The real backups, what TimeStack saved in Downloads, the names of saved secrets, the registry entries and the main data files stayed as they were, also when compared from outside the run. It refused 1.1.0-beta.15 and a build from before, and started neither. The Store copy: see 44-microsoft-store.md.
Not verified: a shared backup folder with several PCs; email on real accounts with this version.

## Result (2026-12-04) — older email for Outlook
Code: `Run::outlook`, `outlook_folders`, `graph_client` and `available` in `crates/timestack/src/older.rs`; `graph_since`, `graph_next_key` and the link taken over in `sync_graph` (`crates/timestack/src/mail/web.rs`); `MsMail.received_date_time` in `crates/timestack-mail/src/graph.rs`; `ui/src/components/OlderMail.svelte`.
- Older email can be downloaded for Outlook mailboxes too. Their syncs list a folder through a link that tells only of changes to what its first round took in. So the download lists each folder's whole period afresh (IDs, read and flag, and when each arrived: no text), downloads what is not here, newest first, and once a folder is all here (or what is left was given up), leaves that new link for the folder's next sync (`graphmail-next:<account>:<folder>`). From then on, changes to the older email reach this PC. A sync running meanwhile keeps its own link; the next one takes the new one.
- Outlook syncs now read at most 90 days on their own, as IMAP and Gmail do, when they start a folder without a link (a new mailbox, or a link Outlook no longer knows). Before, they read the whole Offline mail period. Once older email has been downloaded and nothing more is asked for, they read the period asked for (`older-got:`), so it stays updated.
- The same limits as for IMAP and Gmail: inbox, Sent and Archive; 10 at a time; 1 GB a day; 3 tries; the wait after 5 batches of which nothing came; Stop; it goes on after a restart.
- The dialog no longer says "Not available for Outlook yet"; a mailbox without mail is left out of it.

Verified: Rust test (the arrival time read from a delta page); e2e (`ui/e2e/mail-older.spec.ts`: an Outlook mailbox can be counted and chosen).
Not verified: a real Outlook mailbox (the owner's Microsoft account has no mail); the hand-over of the link to the next sync in the running app; a 410 during a download.
