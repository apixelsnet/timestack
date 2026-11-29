# 16 — Organizing mail

Phase 2.

## Scope
- Archive, delete, move, star, pin, mute, snooze onto the calendar, stacks (People, Plans, Updates, Newsletters, Receipts), rules, unsubscribe, email to task, shortcuts.

## Notes
- Snoozed mail is an item on the calendar at its return time.

## Done when
Every action is undoable and reaches the server.

## Result (2026-11-25) — organizing
Archive, Delete, Spam and back to Inbox (IMAP MOVE, or COPY and expunge), Star and Unread (IMAP flags) go to the server; Pin, Mute and Snooze are TimeStack's own and survive syncs. Snooze (later today, tomorrow morning, this weekend, next week) hides the email and puts a 15-minute "Email: <subject>" task on the calendar at its return time. Stacks: People, Plans, Updates, Newsletters, Receipts. Email to task makes "Reply: <subject>" for today. Keys in Mail: E archive, # delete, S star, U unread, R reply, A reply all, F forward, H snooze, J and K next and previous, C new mail. Undo on archive, delete, star, pin and mute.
Verified: e2e (archive and Undo, star, pin, mute, snooze onto the calendar, email to task, keys); the release exe set a star on the test server.

## Result (2026-11-25) — rules and unsubscribe
- Rules (Settings › Mail › Rules, kept in settings `mailRules`): when the sender or the subject contains words, archive, mark read, star, mute, delete, or put the email in a stack. They run on new inbox mail (not screened mail), in `crates/timestack-mail/src/rules.rs`.
- Unsubscribe (in the reader's bar when the email has List-Unsubscribe): a web address gets the one-click POST (RFC 8058), and when that fails the sender's page opens in the browser; a mailto address gets an email; the email is then archived.
- Gmail and Outlook: archive, delete, spam and back to inbox, star and read go through their APIs.
Verified: Rust test (rules); e2e (adding a rule; unsubscribing archives the email).
Not verified: one-click unsubscribe against a real sender.

## Result (2026-11-25) — known issue
A star (or read mark) set on an IMAP message while a sync is reading that folder can show the old state until the next sync, because the sync writes what it read from the server. The release exe test waits for it to settle (it does within seconds).

## Result (2026-11-27) — unsubscribe addresses checked
Code: `unsubscribe` in `crates/timestack/src/mail.rs`.
- The unsubscribe address comes from the sender: one with control characters is refused, and a `mailto:` must be a single address (no commas, semicolons, spaces or angle brackets).
- One-click unsubscribe posts only to a server on the internet: an address of this PC or a private network (10.x, 172.16–31.x, 192.168.x, link-local, IPv6 unique-local) opens in the browser instead.

Verified: the remote build; e2e on the sample (Unsubscribe archives the newsletter).
Not verified: a real newsletter with a private-network unsubscribe address.

## Result (2026-11-27) — selecting emails, Mark all as read
Code: `picked`, `pick`, `bulk`, `readAll` and the `.bulk` bar in `ui/src/views/Mail.svelte`; `mail_read_all` in `crates/timestack/src/commands.rs`; "Selecting emails" in `ui/src/styles/app.css`.
- Each row of the list has a check box over the sender's picture, shown on hover, on keyboard focus and while any email is picked; Shift-click picks a range. While emails are picked, the chips give way to a bar: N selected, Select all, Mark read, Mark unread, Star, Archive, Delete and Cancel. Esc clears the selection.
- **Mark all as read** at the end of the chips (when the list has unread email) marks every unread email of the list, its filters and search included, beyond the 200 shown, through `mail_read_all`.
- Every action on an email applies to all its copies (see docs/features/14).

Verified: e2e on the sample (`ui/e2e/mail.spec.ts`: Mark all as read empties the unread count; two picked emails marked unread, then archived; Esc clears; one deleted); `npm run check`.
Not verified: Mark all as read on a mailbox with thousands of unread emails.

## Result (2026-11-29) — large mailboxes stay fast
Code: `ONE_COPY` and `thread` in `crates/timestack-store/src/mail.rs`; schema 6 (`MAIL_REBUILD`) and the compaction after it in `crates/timestack-store/src/schema.rs`.
- The copy check (an email listed once per Message-ID) read every email of the folder for each row: in a large mailbox a list or the unread counts took minutes, and the window showed "Not Responding" after a space switch or a chip. It now also requires `d.message_id<>''`, so SQLite uses the partial index `messages_by_mid`.
- Schema 6 rebuilds the mail table with the small columns first and the bodies and raw form last. SQLite reads a row's columns in order, so listing an email read through its attachments to reach `data`. Row IDs stay, so search needs no rebuild. `messages_by_mid` is now `(account, message_id, folder, id)` and `messages_unread` also holds `message_id, id`: the copy check and the counts read only indexes. The file is compacted once after the rebuild.

Measured with Python's SQLite on the same tables (3,000 emails, 15 % with a 2 MB raw form, 1 in 50 a second copy): unread counts 147.6 s → 0.00 s, inbox page 39.1 s → 0.00 s, a sync's remote IDs 0.24 s → 0.01 s; the same rows before and after; rebuild 3.5 s; integrity check ok.
- After the compaction the write-ahead log is cut back to nothing (`wal_checkpoint`): the rebuild and the compaction go through it, and it kept twice the database's size beside it.

Verified: the real exe on this PC, on a portable copy with synthetic mail (2,500 emails in two IMAP mailboxes, one in seven with a 1 MB raw form, 500 MB, made in the 1.0.0 layout). 1.0.0: unread counts 109 s and 145 s, a space's inbox 18 s, Starred 72 s, Archive 53 s, and Windows said the window was not responding during each. This build: every call 3–7 ms with the window responding; first start with the rebuild and compaction 8.8 s; all 2,500 emails the same after it (row ID and every column, the 358 large ones included), integrity check ok, search finds them all, the file the same size and its log 20 KB. Rust tests `the_copy_check_reads_only_indexes`, `large_emails_are_listed_and_kept_whole`, `the_mail_table_rebuild_keeps_every_email_and_its_search`, `the_mail_table_rebuild_leaves_no_large_log_beside_the_file`; the remote build.
Not verified: the rebuild on this PC's own encrypted 185 MB database (it runs at the first start of the release with this change).

## Result (2026-11-29) — tools that write in a person's name
Code: `robot_sender`, `ROBOT`, `TOOLS`, `classify` in `crates/timestack-mail/src/stacks.rs`; `Parsed::auto_submitted` in `crates/timestack-mail/src/parse.rs`.
- Seen on this PC: Jira's weekly update ("<name>, here is your weekly update for 19 Nov", from `jira@<site>.atlassian.net`) had no list headers and no "unsubscribe", so it was sorted as a person, and What needs me asked for a reply. Jira sends every notification from that one address under the acting person's name.
- A sender is a machine when its address has a no-reply or notification word (now also `no_reply`, `do-not-reply`, `automation@`) or its name before `@` is a tool's (`jira`, `confluence`, `bitbucket`, `gitlab`, `asana`, `trello`, `notion`, `figma`, `linear`, `clickup`). A message with `Auto-Submitted` other than `no` (RFC 3834) is a machine's too. Both sort as Updates.
- Mail already sorted keeps its stack in the list; What needs me and reply ideas read the sender again (`automatic` in `crates/timestack/src/ai.rs`), so they count it as automatic at once.

Verified: Rust test `stacks_and_replies` (the digest's sender, `chat-noreply@google.com`, a person named Jira, Auto-Submitted); the remote build; the owner's stored mail read on this PC (every Jira email has the same sender).
Not verified: new mail sorted by the release build on this PC.
