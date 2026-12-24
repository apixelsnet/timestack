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
Code: `unsubscribe` in `crates/timestack/src/mail/actions.rs`.
- The unsubscribe address comes from the sender: one with control characters is refused, and a `mailto:` must be a single address (no commas, semicolons, spaces or angle brackets).
- One-click unsubscribe posts only to a server on the internet: an address of this PC or a private network (10.x, 172.16–31.x, 192.168.x, link-local, IPv6 unique-local) opens in the browser instead.

Verified: the remote build; e2e on the sample (Unsubscribe archives the newsletter).
Not verified: a real newsletter with a private-network unsubscribe address.

## Result (2026-11-27) — selecting emails, Mark all as read
Code: `picked`, `pick`, `bulk`, `readAll` and the `.bulk` bar in `ui/src/views/Mail.svelte`; `mail_read_all` in `crates/timestack/src/commands/mailbox.rs`; "Selecting emails" in `ui/src/styles/app.css`.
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

## Result (2026-11-30) — Mark all as read: only the list, in the background
Code: `crates/timestack/src/mark.rs`; `mail_read_all` and `mail_mark` in `commands.rs`; `action`, `change_here`, `select_known`, `sync_gmail`, `sync_graph` in `crates/timestack/src/mail/actions.rs`, `crates/timestack/src/mail/mod.rs`, `crates/timestack/src/mail/web.rs`; `COPIES`, `message_ids`, `change_messages`, `write_change` in `crates/timestack-store/src/mail.rs`; `set_flags`, `batch_modify`, `patch_batch` in `crates/timestack-mail`; `listFilter`, `markAllRead` in `ui/src/lib/mail-state.svelte.ts`; `needsOn`, `counted` in `ui/src/views/Mail.svelte`.
- Reported: unread went from 200+ to 0, and marking was slow. Newsletters alone always marked only newsletters (tested on the sample and the real query). Why that count went to 0 is not known.
- Cause of marking too much: Mark all as read made a query of its own, without the Starred, Attachments and Has a date chips or the "need you" filter. Reproduced on the sample: 1 email listed with Starred, 8 marked. The list and Mark all as read now use one filter (`listFilter`; `Store::list`). The button waits until the list on screen is the one asked for, and an empty account list marks nothing.
- Causes of the wait: (1) each email took its own requests (two for IMAP). (2) The search for copies did not use `messages_by_mid`, so each email read its mailbox, all in one hold of the database. (3) Read and starred are also in `data`: "true" to "false" made the row one byte longer, and SQLite wrote the whole row again, attachments included. Read and starred now come only from their columns, and a change of only those writes only those.
- Marking runs in a task of its own. Requests take 200 emails (IMAP), 1000 (Gmail) or 20 (Outlook, which sends again only what the server was too busy for). Database work is off the window's and the network's threads, 100 emails per lookup and 10 per write, with a 5 ms pause between. Accounts go at the same time. Only emails not yet marked are changed, each kept here once its server took it. `mail-marking` events show the progress; one Mark all as read runs at a time.
- The result says what changed and what failed. Undo marks unread again exactly what changed, without copies.
- Found on the way: async-imap's `uid_store` leaves out a refusal, so it looked like a change; actions wrote back the record read before the request, undoing what changed meanwhile (now `change_messages`); Gmail and Outlook syncs did not check for changes made here meanwhile (Outlook reads the same changes again next time); changes did not check UIDVALIDITY, so after a rebuild the UIDs could name other emails; Has a date narrowed only the pages loaded; "need you" stayed on in other lists; pin, mute and snooze did nothing on imported email; opening an email waited for its server.

Measured on the build server (release build, encrypted databases of made-up email). Lookup of 100 emails among 8,000: 945 ms → 2.0 ms. Marking 4,000 emails, one in twenty with 1 MB, 10 at a time: 36.3 s → 4.1 s in all; 95% of the holds under 466 ms → 2.1 ms. A few holds of up to 0.9 s remain; they may be SQLite's checkpoints (not confirmed).

Verified: Rust tests (the copies query by `EXPLAIN QUERY PLAN`; less than 200 KB written to mark an email of 4 MB; a late change keeps what changed meanwhile; only newsletters; a refused IMAP change; Gmail and Outlook batches; UIDs of a rebuilt folder; one run at a time); e2e on the sample (`ui/e2e/mail-read-all.spec.ts`, 13 tests, 9 of which fail on the window code before; the full suite, 134 pass); the remote build; `e2e:app` on its exe with GreenMail (76 pass). With a local IMAP server that takes 3 s to mark 45 emails, reading a list and the counts takes 12 ms at most, a second Mark all as read is refused, and there is one request. The emails stay read after a sync, Undo marks the same 45 unread again, and a refusal or a new UIDVALIDITY changes nothing. Gmail and Outlook get their batch requests, checked against mock servers; pin, mute, star and snooze work on imported email.
Not verified: real accounts; a downgrade (an earlier version reads read and starred from `data`, so it can show old marks).

## Result (2026-11-30) — Undo of a move
Code: `move_to`, `run_move`, `copied_to`, `find`, `quoted` and `message_id_query` in `crates/timestack-mail/src/imap.rs`; `move_to` in `graph.rs`; `move_message` in `crates/timestack-store/src/mail.rs`; `Moved`, `move_back`, `move_emails`, `move_imap`, `move_web`, `moved_here` and `Moving` in `crates/timestack/src/mail/actions.rs`, `crates/timestack/src/mail/sync.rs`; `mail_move_back` in `commands.rs`; `mailDo` in `ui/src/lib/mail-state.svelte.ts`; `unsubscribe` in `ui/src/views/Mail.svelte`.
- Cause: an IMAP email gets another UID in another folder, and an Outlook email another ID, but the record kept the old one. IMAP answers OK to moving a UID that is not there, so Undo changed only this PC and the next sync took it back. Outlook refused it, and the window did not show the error. A sync between the move and Undo also replaced the record, so Undo found nothing and said nothing. Undo always used the inbox, whatever folder the email came from. Gmail IDs stay the same.
- A move now returns the new place: COPYUID on IMAP, or, when the server does not say it, a search for the Message-ID in the target folder; the ID in Outlook's answer. `move_message` gives the record that place and the ID a sync would give it, so a sync knows it and it keeps its pin, mute and snooze. When a sync has read it there first, the two become one. While an email is being moved, a sync does not take it for gone (`Moving`). Rules that act on an email after moving it use its new ID.
- Before a server has said a new UID, TimeStack checks that the email is in the folder. After that, a move without COPYUID means it was not there. Both are errors. A record whose folder does not match its place (an earlier move that did not say the new UID) is found by its Message-ID.
- The sender chooses the Message-ID. Only printable ASCII of at most 500 characters, without quotes, backslashes or spaces, goes into the search, so it cannot end the string or add a command. A folder name with a line break is refused.
- `mail_action` returns each moved email, copies included: its old and new ID and the folder it was in. Undo (`mail_move_back`) moves exactly those back, each to its folder, and says when it cannot. An email already in the target folder is not moved. Removing a draft kept on this PC has no Undo, as before, but no longer offers one. Unsubscribe, which archives the email, closes it.
- An email moved out of Archive on IMAP is looked for there again: Gmail's All Mail keeps it.
- Gmail: Archive also removes the Trash and Spam labels, and Spam the Trash label.

Reproduced first, on the build before this change with a local IMAP server: after Archive and what its Undo asked for, there was no error, the email was in the inbox here but still in Archive on the server, and the next sync took it out of the inbox.

Verified: Rust tests `a_move_says_where_the_email_went_or_that_it_was_not_there`, `names_and_message_ids_cannot_add_a_command`, `a_moved_email_keeps_what_was_set_on_it_under_its_new_id`, `an_email_is_being_moved_until_every_move_of_it_ends` and `delta_mime_patch_move_send` (Outlook's new ID); e2e on the sample (`ui/e2e/mail-undo.spec.ts`, 4 tests; the full suite, 138 pass); the remote build; `e2e:app` on its exe with GreenMail (85 pass). With a local IMAP server, Undo of Archive in the window moves the email back on the server, whether or not the server says the new UID, and a sync keeps it. An email keeps its pin and its one record through a move and a sync. Undo of Delete in Archive moves it back to Archive. Undo says when the email is no longer there. With a mock Outlook server, Undo uses the email's new ID. Undo also worked on data made by the build before this change.
Not verified: real accounts; a sync during a move in the running app (its parts have Rust tests); rules that act on an email after moving it; Gmail's All Mail over IMAP; the Gmail label changes; servers without MOVE in the running app (Rust test only).

The owner tried 1.1.0-beta.8 on real accounts and reported that all three checks asked for work: Mark all as read in Newsletters, using the app while it runs, and its Undo. Why unread once went to 0 is still not known.

## Result (2026-11-30) — Undo of Archive on a real mailbox
Verified: in the published 1.1.0-beta.9 (the same SHA-256 as the released file), on the owner's Gmail mailbox over IMAP, one test email was archived from the selection bar, which moves it to All Mail. Undo put it back in the inbox list. It was still there after a Refresh in which the mailbox synced.
Not verified: Undo of Delete or Spam on a real mailbox; Outlook; the email in Gmail's own window.

## Result (2026-12-01) — rules: names, on and off, order and preview
Code: `ui/src/views/settings/MailRules.svelte` and `RuleDialog.svelte`, `ui/src/lib/mailrules.ts`, `MailRule.name` in `ui/src/lib/types.ts`; `Rule::then` in `crates/timestack-mail/src/rules.rs`.
- Settings › Mail › Rules is one list in the order the rules run, in the design language of doc 11. **New rule** and **Edit** open a window: an optional name, sender or subject contains, and one action. A rule without a name shows its condition. The categories now include Plans, which rules already supported.
- The order is changed by dragging or with the arrow keys (up to 8 rules), or with **Move up** and **Move down**. Every matching rule applies; of several categories, the last one does. **Delete** has Undo.
- The window shows how many of the newest 200 inbox emails would match, and up to three of them. It matches as `rules.rs` does. Rules still act only on new email.
- Decided: a rule that is off is kept as `off:<action>`. Versions before this one do nothing for an action they do not know, so a Delete rule that is off does not run after going back to one. They may not show its action correctly. They ignore names.

Verified: Rust test `matching_rules_act` (each action does nothing when off); e2e (`ui/e2e/settings-pages.spec.ts`, `mail.spec.ts`).
Not verified: the exe; real mailboxes; running an older version on these rules (what it does with an unknown action was read in its code).

## Result (2026-12-01) — automatic replies in a window
Code: `ui/src/views/settings/RepliesDialog.svelte`, `ui/src/lib/replies.ts`.
- Settings › Mail has one row for them, with **Edit** and the switch. The window has the first and last day, and the message. It needs a message, and a last day that is not before the first. Gmail and Outlook get one change when it is saved, not one for each field.

Verified: e2e (`ui/e2e/mail.spec.ts`: the dates of a trip, dates in the wrong order, a saved message kept after a reload).
Not verified: the exe; real Gmail and Outlook accounts.

## Result (2026-12-01) — only the emails that show are changed
Code: `needsOn`, `chosen`, `readAll` and `keys` in `ui/src/views/Mail.svelte`; `markAllRead`, `mailShown` and `mailDo` in `ui/src/lib/mail-state.svelte.ts`.
- Seen on this PC: after **What needs me**, **Mark all as read** marked the whole inbox. Reproduced on the sample: AI found 2 emails, and 8 were marked. **What needs me** only added marks to the emails; the list showed only those after a click on the count. It now turns that filter on when it finds any.
- With the filter on, the button says how many it marks, such as **Mark 2 as read**. Its tooltip says which emails it takes.
- The filter stays on when its last email goes, with "Nothing here needs you now." Before, it turned off and the rest of the inbox took its place. Its short list no longer loads the rest of the inbox in the background.
- More than 50 unread emails, or a list with more than one page where their number is not known, are marked only after a question. Cancel has the focus. The list is the one at the time of the click. Undo shows for up to 20 seconds, not 4.5. A message that comes after it still takes its place, and TimeStack keeps no list of what was unread beyond that.
- Selected emails that the filter hides, or that are gone, are not changed.
- J, K and the arrow keys move only through the emails that show. They went through the whole inbox, and opening an email marks it as read. After Archive or Delete, the next email is one that shows; the same key again could change a hidden one.
- With emails selected, E, Delete, #, S and U change those. They changed only the open email.
- Why unread once went from over 200 to 0 (above) is not proven, but this can be the cause.

Verified: e2e (`ui/e2e/mail-read-all.spec.ts`, `mail-counts.spec.ts`, `mail-pages.spec.ts`, `ai-assist.spec.ts`). The steps that were seen, the filter that turned off and the hidden selection were reproduced on the sample before the change. The two tests of the keys failed before it.
Also verified in the published 1.1.0-beta.14 program, with a test mail server and a mock AI model (`ui/e2e-app/run.mjs`): the question with its number, Cancel and Undo after 8 seconds; What needs me, its button and Undo; J; the view that stays on when its last email is archived; and S, U and E with emails selected. Each is checked in the window, the database or on the server. The steps of What needs me, without the question before them, failed in 1.1.0-beta.13: the model found 3 emails, and all 62 were marked as read (its Undo worked there too).
Not verified: real mailboxes; a real AI model.

## Result (2026-12-01) — What needs me and Mark all as read have their own line
Code: `.mlist-act` in `ui/src/styles/app.css` and `ui/src/views/Mail.svelte`. They are under the filters, and the title of the list is no longer cut off (11-design.md).

Verified: e2e (all of Mail's tests; `ui/e2e/removed-mail.spec.ts`). The exe on this PC: the checks of **What needs me** and **Mark all as read** in `ui/e2e-app/run.mjs`, and a screenshot with **Mark all as read** on its own line.
Not verified: both buttons in a screenshot of the exe.

## Result (2026-12-07) — folders of your own, Move to, dragging
Asked by the owner (from the comparison with Bulwark): the folders of each account, as other mail apps show them.
Code: `crates/timestack/src/folders.rs`; `sync_folders`, `sync_gmail`, `sync_graph`, `move_emails`, `move_web` and `action` (`move:<folder>`) in `crates/timestack/src/mail/actions.rs`, `crates/timestack/src/mail/sync.rs`, `crates/timestack/src/mail/web.rs`; `create`, `rename`, `delete`, `decode_name`, `encode_name` in `crates/timestack-mail/src/imap.rs`; `own_labels`, `create_label`, `rename_label`, `delete_label` and `GMessage::folder` in `gmail.rs`; `own_folders`, `create_folder`, `rename_folder`, `delete_folder` in `graph.rs`; `ui/src/components/MailPane.svelte`, `FolderDialog.svelte`, `MoveDialog.svelte`.
- Every account's own folders sync with its standard ones: IMAP folders that are none of Inbox, Sent, Drafts, Archive, Trash and Spam (Gmail's Starred and Important are left out: their emails are read where they are); Gmail labels of your own; Outlook folders at the top and in other folders (in Inbox, say), up to 500 and 8 deep, but not Outbox, Conversation History, Sync Issues, Scheduled, Search Folders or Clutter. Syncs read their last 90 days, as for the other folders. An email in one has `f:<place>` as its folder: the IMAP path, the label ID or the Outlook folder ID. The list is kept in `own-folders:<account>`; there is no change to the schema.
- Gmail: an email out of the inbox with a label of yours is in that label's folder; with two labels, in the first. An email in the inbox stays in the inbox, as in Gmail.
- The folder pane lists them under each account's standard folders, each in the one it is in, with **New folder** at the end; with one mailbox in the space, under the space's lists. Their **⋯** has **Add to Favorites**, **New folder in it**, **Rename** and **Delete**. Their counts are unread and total, as for the others.
- **Move to** (V), in the reading pane and the selection bar: the account's Inbox, Archive, Spam, Trash and own folders, with a search from 9 on; for emails of several mailboxes, the standard folders only. Copies of the email in other mailboxes stay. **Undo** moves them back.
- Dragging emails (or the selected ones) onto a folder of the pane moves them; a folder of one account takes only that account's emails.
- **New folder** and **Rename** make the change on the server (a label for Gmail), then sync the account. A name is up to 200 characters, on one line, without the server's separator. Names other than ASCII are sent in modified UTF-7 on IMAP. On IMAP, a renamed folder's emails are read again under its new name.
- **Delete** asks first and says what the server does: IMAP deletes the folder, the folders in it and their emails; Outlook moves them to Deleted Items; Gmail deletes the labels and keeps the emails, in Archive. Favorites of a deleted folder go.

Verified: `npm run check`; e2e on the sample (`ui/e2e/mail-pane.spec.ts`: folders listed and indented under their mailbox; New folder with a refused name, then made; Move to with V, Undo; Rename keeps the list on it; Delete asks with the IMAP text, then the list goes back to the inbox; dragging to a folder, refused for another mailbox's email); the whole suite (196 pass); Rust tests for the tree of folders, folder names, modified UTF-7 and Gmail's labels; the full remote build.
Not verified: against real IMAP, Gmail and Outlook mailboxes (create, rename, delete, the sync of their folders, moves); how long the first sync of a mailbox with hundreds of folders takes; older email in folders of your own (Download older email reads the standard folders only).

## Result (2026-12-07) — why an email is in its stack
Code: `ui/src/lib/stackwhy.ts`; `toPeople` in `ui/src/views/Mail.svelte`; the `stack:<name>` action in `crates/timestack/src/mail/` (`apply`); `Stack::named` in `crates/timestack-core/src/mail.rs`, now also used by `rules::apply`.
- An inbox email not in People says why above its text, as the classifier in `crates/timestack-mail/src/stacks.rs` decides: "In Updates: sent by an automated sender.", "it reads like a notification", "it comes from a mailing list", "it is an invitation or a booking", "the subject mentions an order, a receipt or a delivery", or "your rule … puts it here." when a rule of yours does (the last that matches, as rules apply).
- **Move to People** moves the email to People here and adds a rule, From contains the address, Stack: People, named "<sender> to People" (or turns the sender's own From rule to People), so the sender's next emails go there too. **Undo** puts the email and the rules back. Rules apply to new email, as before.
Verified: `npm run check`; e2e on the sample (`ui/e2e/find-features.spec.ts`, `ui/e2e/mail-pane.spec.ts`); the whole suite (208 pass); the full remote build.
Not verified: on the real exe (the action is kept in TimeStack, as pin and mute are).

## Result (2026-12-11) — Block sender
Code: `block` in `ui/src/views/Mail.svelte`; `spam` in `ACTIONS` (`ui/src/lib/mailrules.ts`) and in `apply` (`crates/timestack-mail/src/rules.rs`); `keep` counts it as handled (`crates/timestack/src/mail/sync.rs`).
- **Block** in the reader's bar, for email from someone else that is not in Spam: the email, and the email from the same address in the list, move to Spam, as with Spam elsewhere (the server's Junk or Spam folder). A rule named **Block** *sender*, "Sender contains" the address, **Move to Spam**, takes the place of any rule of the person's own for that address and moves their next email there. The message **Blocked** *sender*. **Their email goes to Spam.** has **Undo**, which moves the emails back and restores the rules as they were.
- **Move to Spam** is also an action for any rule. Email it moves brings no notification, as with Archive and Delete. Versions before this one do nothing for such a rule.

Verified: Rust test (a blocked sender's email goes to Spam, address in any case); e2e on the sample (`ui/e2e/mail.spec.ts` › Block sends the sender to Spam with a rule, and Undo takes both back).
Not verified: the real app with a real mailbox; a server with no Spam folder (the move then fails with the usual message, and the rule is not added).

## Result (2026-12-24) — right-click in the list, and ⋯ over an email
Code: `lessUsed`, `moreOf`, `rowMenu` in `ui/src/views/Mail.svelte`.
- Right-click on an email in the list: Reply, Reply all, Forward, Archive, Delete, Move to, Star, Mark read or unread, Pin, Mute, Make a task and Block sender. On one of several picked emails it acts on all of them. A draft has Open and Delete.
- The bar over an email keeps Archive, Delete, Move to, Snooze, Star, Unsubscribe, Reply, Reply all and Forward. **⋯** has the rest: Reply all and Forward again (a narrow bar has no room for them), Mark unread, Pin, Mute, Make a task, Find dates (AI), Print, Add to Contacts and **Block sender** (it was **Block** in the bar).

- Seen: in a window of 760 to 820 px, the smallest there is, choosing an email showed nothing, as only the list fits. The email now takes the place of the list, with a button back to it.

Verified: `ui/e2e/everyday-use.spec.ts`, `ui/e2e/mail.spec.ts`, `ui/e2e/print.spec.ts`, `ui/e2e/ai.spec.ts`.
Not verified: with a real mailbox.
