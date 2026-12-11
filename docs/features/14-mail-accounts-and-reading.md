# 14 — Mail accounts and reading

Phase 2.

## Scope
- Gmail API, Microsoft Graph mail, IMAP (IDLE) for everything else.
- Folders, labels, conversations; safe HTML (ammonia), remote images off by default; offline store; full-text search.

## Notes
- Bodies are cleaned when they arrive, so opening an email takes at most 50 ms. Lists draw only visible rows.

## Done when
Three account types read, search 100,000 emails in under 50 ms, scroll at 60 fps.

## Result (2026-11-25) — IMAP mail and reading
Code: `crates/timestack-mail/` (`parse.rs` with mail-parser, `clean.rs` with ammonia, `stacks.rs`, `imap.rs` with async-imap and IDLE), `crates/timestack-core/src/mail.rs`, store migration 3 and `crates/timestack-store/src/mail.rs`, `crates/timestack/src/mail/mod.rs` (`sync_imap`, `ensure_watcher`, `notify_new`), mail commands; UI `ui/src/views/Mail.svelte`, mail state in `state.svelte.ts`, Add account › Any other mailbox (IMAP).
- IMAP over TLS (`imaps://`, port 993) or plain (`imap+plain://`, for a server on the network only). Presets: Fastmail, iCloud Mail, Yahoo Mail, another server. Password in Windows Credential Manager.
- Sync of the standard folders (inbox, sent, drafts, archive, trash, spam; found by special-use flags or common names) for the offline period (Settings › Storage › Offline mail, 90 days by default), new UIDs after the last one per folder with UIDVALIDITY checked, flags (read, starred) refreshed and removals noticed. Every 2 minutes, and at once through one IDLE connection per account on the inbox.
- Messages are kept with their raw form, cleaned HTML and text; FTS5 search over subject, people and text. Conversations by References/In-Reply-To; the reader shows earlier messages of the conversation.
- Safe HTML: ammonia removes scripts, forms, frames and handlers, keeps styles; links open in the browser (http, https, mailto only, through `open_url`). The reader is a sandboxed frame without scripts whose own content policy blocks remote images until Show images (Settings › Mail › Block remote images).
- Lists: All inboxes or the space's inboxes, stacks, Attachments, Starred, Snoozed, Drafts, Sent, Archive, Spam, Trash; chips Unread, Starred, Attachments, Has a date; search; unread counts and the badge on Mail. Mark as read when opened, after 3 seconds, or never.
- New-mail notifications per space (Settings › Notifications › email: All email, Important people only, Off), not in quiet hours, not for muted or screened mail.

Verified: Rust tests (parsing people, threads, dates, HTML, attachments and their bytes; cleaning; stacks and needs-a-reply; store lists, stacks, screener, files, search, counts, pins kept over a sync, outbox). e2e with the sample backend (inbox, stacks, reading marks read, thread, search, images, keyboard). the release exe on this PC (`npm run e2e:app` with `TIMESTACK_E2E_MAIL_HOST` pointing at a GreenMail test server on the build server, IMAP and SMTP without TLS, sign-in off): the inbox read after adding the mailbox; a message from a new sender arrived through IDLE.
Not verified: a real provider over TLS (Fastmail, iCloud, Yahoo); 100,000 messages.

## Result (2026-11-25) — Gmail and Outlook mail
Code: `crates/timestack-mail/src/gmail.rs`, `graph.rs`, `b64.rs`; `sync_gmail`, `sync_graph`, `intake`, `web_action` in `crates/timestack/src/mail/sync.rs`, `crates/timestack/src/mail/web.rs`; mail scopes in `crates/timestack-calendar/src/oauth.rs`.
- Signing in to Google or Microsoft now also asks for mail (Gmail: modify, send, basic settings; Microsoft: Mail.ReadWrite, Mail.Send, MailboxSettings.ReadWrite); accounts added before must sign in again for mail.
- Gmail: the offline period's messages the first time (`newer_than:<days>d`), then changes through history IDs (new, removed, relabeled); a history too old starts again. Labels give the folder (Inbox, Sent, Drafts, Archive, Spam, Trash), unread and starred.
- Outlook: each well-known folder (inbox, sentitems, drafts, archive, deleteditems, junkemail) through its own delta link; new messages are read as MIME; an expired link starts again.
- Both go through the same rules and notifications as IMAP mail.
Verified: Rust tests with mock Gmail and Graph servers (profile, list, raw, history, too-old history, modify and send bodies; delta over two pages with a removal, MIME, patch, move, send). The release exe against mock Google and Microsoft servers: Gmail and Outlook messages in the inbox, a star and read sent to Gmail, an archive sent to Outlook.
Not verified: real Gmail and Outlook mailboxes (they need registered client IDs).

## Result (2026-11-25) — where passwords may go; Gmail app password
Code: `crates/timestack-core/src/net.rs` (the rules), `imap::Server::parse` and `smtp::Server::parse` in `crates/timestack-mail`, `password` in `crates/timestack/src/mail/mod.rs` (wiped from memory after use), `crates/timestack-win/src/credentials.rs` (buffers zeroed), the Add a mailbox dialog in `ui/src/components/Dialogs.svelte`.
- Plain `imap+plain://` and `smtp+plain://` are accepted only to this PC (a mail bridge), or on the local network with `TIMESTACK_TEST_PLAIN_LAN=1` (end-to-end tests). Server addresses with `user:password@` are refused, and the error does not repeat them.
- HTTP errors (Gmail, Graph, calendar, AI) leave out the address before they are shown or logged.
- Service **Gmail (app password)** (`imaps://imap.gmail.com:993`, `smtps://smtp.gmail.com:465`), and a hint per service on where its app password is made. When a build has no Google sign-in, the Google choice offers Gmail with an app password and a calendar link; without Microsoft sign-in, the Microsoft choice explains that Outlook mail needs it and offers a calendar link.

Verified: unit tests (loopback, private and public addresses, bare hosts, providers; plain IMAP and SMTP refused to another machine; credentials in the address refused without being repeated); e2e on the sample (the Gmail preset and its hints, the private-link note); the release exe end to end, 43 of 43 (plain IMAP to another server refused before connecting; the LAN test server with the test switch).
Not verified: Gmail with a real app password; iCloud Mail with a real app-specific password.

## Result (2026-11-26) — sign-in name
Code: `login` and `sign_in_name` on `Account` in `crates/timestack-core/src/account.rs`; `NewMailbox` and `add_imap` in `crates/timestack/src/mail/mod.rs` (IMAP, IDLE and SMTP sign in with `sign_in_name`; the address stays the sender); `add_imap` in `crates/timestack/src/commands/mailbox.rs`; Sign-in name in `ui/src/components/Dialogs.svelte`; the account row in `ui/src/views/Settings.svelte`.
- Add a mailbox has **Sign-in name** (placeholder "Same as the email address"). Empty, or the same as the address, means the address. iCloud Mail with an iCloud+ custom domain needs it: iCloud refused `me@own-domain` as the sign-in name ("the mail server did not accept the user name or password"); it signs in with the `@icloud.com` address while mail is sent from the domain address. The iCloud Mail hint says so. Settings › Accounts shows "(signs in as …)".
- Accounts are JSON records, so older ones read an empty `login`; no migration.
- The command returns once the mailbox signs in; the first sync runs on its own (as Google and Microsoft sign-in do), instead of keeping the dialog on "Connecting…" while up to 2000 messages are read.
- The dialog's subtitle for a mailbox now says the password is kept in Windows Credential Manager (it said sign-in opens in the browser).

Verified: core unit test (an older record has no login; the login is used to sign in, the address stays); e2e on the sample (the iCloud hint and subtitle, a mailbox with a sign-in name shows it; all 67 pass); the remote build.
Not verified: iCloud with a real custom domain address from this PC (the owner's account).

## Result (2026-11-26) — other addresses
Code: `aliases`, `addresses`, `sends_from` and `parse_addresses` in `crates/timestack-core/src/account.rs`; `other_addresses`, `set_aliases`, `my_address` and the screener and needs-reply checks in `crates/timestack/src/mail/mod.rs`; `set_aliases` in `crates/timestack/src/commands/mailbox.rs`; Other addresses and the Addresses dialog in `ui/src/components/Dialogs.svelte`; the Addresses button and the count on the account row in `ui/src/views/Settings.svelte`.
- A mailbox added with a password keeps a list of other addresses it sends from (an iCloud+ custom domain: all its addresses arrive in one mailbox, so adding each as a mailbox would read every message several times). They are typed or pasted in bulk, one per line or separated by commas, semicolons or spaces, `<…>` allowed; stored lowercase, each once, without the mailbox's own address. Every entry that is not an address is named and nothing is saved.
- Mail from any of the addresses counts as your own: it is not screened and does not need a reply.
- Settings › Accounts shows "N other addresses" and an Addresses button on each mailbox row.

Verified: core unit tests (bulk reading with every separator, lowercase and once each, bad entries named; an older record has none; sends from any of them); e2e on the sample (added with two, a pasted list of four with a bad entry refused then saved, the own address left out, From offers them, the sent email is from the chosen one; all 68 pass); the remote build.
Not verified: sending from a custom-domain address through iCloud from this PC (the owner's account).

## Result (2026-11-26) — faster lists and counts
Code: migration 4 in `crates/timestack-store/src/schema.rs`; `sync_folder` in `crates/timestack/src/mail/sync.rs`; `crates/timestack/src/net.rs`; `with_http` in `crates/timestack-mail/src/gmail.rs` and `graph.rs`.
- A page of a folder is read from the `messages_list` index (folder, pinned, date) without sorting the whole folder; unread counts read only unread rows (`messages_unread`).
- An IMAP sync counts flags changed and messages removed on the server as changes, so the window refreshes when mail is read or moved on another device even though a sync with no changes no longer reloads it.
- Gmail and Outlook mail use one shared HTTP client (60 s timeout, as before); the token goes on each request.

Verified: query plans in the store tests; the remote build.
Not verified: a real mailbox syncing with the new build on this PC.

## Result (2026-11-27) — refused passwords and clicks outside
Code: `login` in `crates/timestack-mail/src/imap.rs`; the scrim of `ui/src/components/Dialogs.svelte`.
- Any NO answer to LOGIN is a refused user name or password (RFC 3501 6.2.3) and shows `MailError::Auth`'s text. Fastmail's "Incorrect username, password or access token." matched none of the words looked for, so the raw `no response: code: None, info: Some(...)` reached the dialog.
- A click outside Add a mailbox no longer closes it and clears the form; Cancel or Esc does.

Verified: e2e on the sample (a click outside keeps the typed address; Esc closes); the remote build.
Not verified: a refused password against Fastmail with the new build on this PC.

## Result (2026-11-27) — open an earlier email of the thread
Code: `openMail` and `app.mail.open` in `ui/src/lib/mail-state.svelte.ts`, `ui/src/lib/state.svelte.ts`; `sel` in `ui/src/views/Mail.svelte`.
- The earlier emails above the one being read open when clicked even when they are not in the list shown (one in Sent while the inbox is shown): the reader keeps the email from the thread it came from.

Verified: e2e on the sample (`ui/e2e/mail.spec.ts`: the sent email opens from the inbox thread and leads back); the remote build.
Not verified: the release exe on this PC.

## Result (2026-11-27) — conversations on one page
Code: `convo`, `rows`, `toggleCard`, `expandAll` in `ui/src/views/Mail.svelte`; `ui/src/components/MailFrame.svelte` (the sandboxed frame, `quoteAt`, `quoteNodes`); `replyTo(m, mode, body)` in `ui/src/lib/mail-state.svelte.ts`; the Venue for the team offsite thread in `ui/src/lib/backend/sample-mail.ts`.
- The reader shows the whole conversation, oldest first, as Gmail and Outlook do: every email of the thread, whichever folder it is in and whether or not the other addresses are accounts in TimeStack. The email opened is shown in full; the others are rows (sender, or You, the start of the text, the day) that open in place with their text, Reply and Forward, and close again. Clicking one no longer moves to it.
- "N emails in this conversation" with **Expand all** and **Collapse all** sits under the subject. With more than four emails before the open one, the first shows, then "N more emails", then the two before it.
- In every email after the first, the email it quotes is hidden behind **Show quoted text** (and Hide quoted text): Gmail, Apple Mail, Thunderbird, Outlook and Yahoo quotes, TimeStack's own `On … wrote:` quote, and `>` lines in plain-text email. An email that is only a quote is shown whole.
- Frames are as tall as their text (measured at zero height, again when images load); in a conversation the open email's frame starts at 120 px instead of 240 px.
- Reply or Forward from an earlier email quotes that email, not the one open.

Verified: e2e on the sample (`ui/e2e/mail.spec.ts`: an email in Sent opens in place from the inbox; a six-email conversation in Archive shows 2 more emails, folds and shows the quote, expands and collapses all, replies from an earlier email); screenshots in Chromium, light and dark; `npm run check`.
Not verified: Outlook and Yahoo quote folding with real email; the Windows build.

## Result (2026-11-27) — reading views
Code: `view`, `dark`, `ownText`, the `convo-*` and `cv-*` markup in `ui/src/views/Mail.svelte`; `designed` and the `plain` mode of `ui/src/components/MailFrame.svelte`; `mailView` in `ui/src/lib/types.ts`; Reading view in `ui/src/views/Settings.svelte`.
- Settings › Mail › **Reading view**: **Stacked** (the default), **Cards** or **Chat**, for a single email and a conversation alike.
- Stacked: emails on one page divided by lines, Reply, Reply all and Forward on every open email. In the dark theme a simple email is drawn in the window's own colors (text, links, quotes); the sun button shows it on white. The dark theme is followed live, as Windows switches it.
- Cards: each email on a card with its text on white and Reply, Reply all and Forward under it.
- Chat: each email's own words (without the email it quotes) in a bubble, the person's own on the right, with day lines; the bodies of the whole conversation are read as it opens. Open as email shows the whole email.
- An email laid out by its sender (tables, `bgcolor` or its own backgrounds) always shows on white as it was sent, in every view, theme and appearance, with no sun button.
- The blank lines before a quote fold with it. The header of an email you sent shows You with the name and address it went from.
- The sample newsletter is now a designed email, and the browser sample's storage key is `timestack-sample-v3`.

Verified: e2e on the sample (`ui/e2e/mail.spec.ts`: Stacked is the default; Cards with its buttons; Chat with 4 bubbles, 2 on the right, the quote left out, Open as email; Stacked in the dark theme in the window's colors and on white with the sun button; the designed newsletter on white with its own colors and no sun button in the dark theme; every email on white in the light theme); full e2e 95 passed; screenshots in light and dark.
Not verified: the Windows build; real designed email from many senders (the check is a heuristic).

## Result (2026-11-27) — no screener
Code: `intake` in `crates/timestack/src/mail/sync.rs`; `messages` and `mail_counts` in `crates/timestack-store/src/mail.rs`; the folder list in `ui/src/views/Mail.svelte`.
- The screener is gone: the first email from someone new goes straight to the inbox, like any other. Incoming email only goes through rules and automatic replies.
- Removed: the Screener folder, Allow and Block, the `mail_screen` command, Settings › Mail › Screen new senders, and `Message.screened`. The database keeps its `screened` column and `senders` table, now unused (written 0, never read), so email it was holding shows in the inbox and older databases open unchanged.

Verified: e2e on the sample (a new sender's first email is in the inbox; 94 passed); the store test lists every inbox email.
Not verified: the Windows build with a mailbox that had screened email.

## Result (2026-11-27) — copies of one email, emails with no text
Code: schema 5 in `crates/timestack-store/src/schema.rs`; `ONE_COPY`, `with_copies`, `messages`, `thread`, `mail_counts` in `crates/timestack-store/src/mail.rs`; `action` in `crates/timestack/src/mail/actions.rs`; `blank` in `ui/src/views/Mail.svelte`.
- The Message-ID is a column of its own (schema 5, filled from each message's data, indexed by account). A message is listed, put in a conversation and counted only when no copy with the same Message-ID came before it in its mailbox (and folder, for lists and counts), so an email delivered several times shows once. Every action (read, star, archive, delete, snooze and the rest) applies to every copy, so the copies stay alike.
- An email with no words of its own and nothing drawn (no text, images or tables) shows no frame: only its header and attachments. A folded row shows its attachment names when it has no text.

Verified: Rust test `copies_of_one_email_are_listed_once`; e2e on the sample (three copies of a report in Archive show as one email with only its attachment); the remote build.
Not verified: the real copies of a DMARC report on this PC after the upgrade.

## Result (2026-11-28) — Refresh
Code: `checkMail` in `ui/src/views/Mail.svelte` (the `refresh` icon in `ui/src/lib/icons.ts`, `.btn.spin` in `ui/src/styles/app.css`).
- **Refresh** (title "Refresh: check for new mail") next to New mail runs `sync_now` for every account, then reloads accounts and the list; the arrow turns meanwhile (not with Reduce motion). Problems a sync reports show as a notice.

Verified: e2e on the sample (`ui/e2e/mail.spec.ts`). Not verified: with real mailboxes on the Windows build.

## Result (2026-11-29) — the list a page at a time
Code: `MAIL_PAGE`, `loadMail`, `loadMoreMail`, `mailRows` in `ui/src/lib/mail-state.svelte.ts`; `nearEnd` and the `.more` row in `ui/src/views/Mail.svelte`; `mail_list` (`limit`, `PAGE_MAX`) in `crates/timestack/src/commands/mailbox.rs`.
- A list shows 50 emails, and the next 50 load as its end comes within 600 px (or with **Show more** at the end). A sync or an action reloads as many as were scrolled to; another space, folder, chip or search starts again from 50.
- One mail load runs at a time: loads asked for while one runs (a sync, a star, spaces switched quickly) become a single load after it, which reads what the window shows by then.
- **What needs me** and **Ask your mail** read the database, not the list showing: triage takes the newest 30 unread inbox emails and Ask searches all mail. Pages load until every email triage marked is listed (up to 1,000 rows), so "N need you" counts them all.

Verified: e2e on the sample (`ui/e2e/mail-pages.spec.ts`: 50, then 100 on scrolling, 150 with Show more, kept through a star, 50 again after the Starred chip, every email once in the end; What needs me with 60 newer read emails marks and lists two beyond the first page); the full e2e suite (110 pass); the real exe with 2,500 emails (the window lists Mail and switches to the Work space in under 50 ms); `e2e:app` on the release exe (54 pass; the backup and app lock checks skipped on this PC, as before).

## Result (2026-11-29) — images: each email, and senders always
Code: `imagesShown`, `hasRemote`, `quotedBody` in `ui/src/lib/mail-state.svelte.ts`; `blocked`, `trustSender` and the `imgbar` snippet in `ui/src/views/Mail.svelte`; the trusted list in Settings › Mail (`ui/src/views/Settings.svelte`); `imagesFrom` in `ui/src/lib/types.ts`.
- Every email of a conversation whose remote images are blocked shows the bar above its own body (stacked, cards, and chat's Open as email), not only the open one. An email counts as having images when it was marked so on arrival or its body loads something over http(s).
- **Always show from this sender** adds the From address (lowercase) to `imagesFrom` in the settings; images from it show in every email, and a reply's quote keeps them. Settings › Mail lists the senders under Block remote images, each with **Remove**. Not offered on your own emails.

Verified: `npm run check`; e2e on the sample (`ui/e2e/mail.spec.ts`, 23 pass: Always show hides the bar, the reply quote keeps the image, Remove in Settings brings the bar back); the full e2e suite (113 pass); the remote build; `e2e:app` on the release exe (34 pass; the backup and app lock checks skipped on this PC, as before).
Not verified: the Windows build with the LinkedIn conversation that showed the problem.

## Result (2026-11-29) — a stalled IMAP server
Code: `Quiet`, `QUIET`, `STOPPED`, `connect_quiet` in `crates/timestack-mail/src/imap.rs`; `From<async_imap::error::Error>` in `crates/timestack-mail/src/lib.rs`; `is_syncing` and the first-sync `accounts-changed` in `crates/timestack/src/sync.rs`; `AccountView` in `crates/timestack/src/commands/accounts.rs`; `accountTone` in `ui/src/lib/health.ts`; `syncAll`, `busyNames` in `ui/src/views/Settings.svelte`.
- Seen on this PC: one IMAP mailbox stayed "Not synced yet" for an hour with nothing in the log, and **Sync now** answered "Everything is up to date." Only the TCP connect had a time limit; a server that went quiet during TLS, sign-in, a search or a fetch held the sync forever, and every later sync of that account was skipped as "already syncing".
- The IMAP connection now fails a read or write that has waited 2 minutes with nothing sent or taken (the clock starts when a call waits, not between calls). The account then shows "the mail server stopped answering for 2 minutes"; the next sync tries again. IDLE allows its own wait (25 minutes) plus the 2 minutes. Network failures now read as themselves instead of "the mail server said: io: …".
- Once a connection has stalled, every later call on it fails at once (`Conn::stalled`), and `sync_imap` ends the sync with that error. Before, a folder's error was only logged: a stalled inbox ended as a sync without a problem, and each later folder waited its own 2 minutes.
- Accounts carry `syncing` (not stored). A first sync tells the window when it starts, so the account shows **Syncing…**; after **Sync now**, accounts still syncing are named in the notice. `sync_account` frees the account before it tells the window a sync ended, so the reread no longer finds it syncing.

Verified: `npm run check`; Rust test `a_silent_server_fails_the_read`; e2e on the sample (`ui/e2e/status.spec.ts`: Syncing… on the row and in Status, and Sync now names the account; the full suite, 114 pass); `e2e:app` on the release exe with a local IMAP server that signs in and never answers SELECT (Syncing…, "Stalled mail is still syncing.", then Problem with the reason about 2 minutes after SELECT, and no other account left on Syncing…); the remote build.
Not verified: the mailbox that stalled on this PC, with the new build.

## Result (2026-11-30) — a dropped IMAP connection, and fewer reads of mail
Code: `Open`, `with_session!`, `Conn::lost`, `new_mail_query` and `flags_from` in `crates/timestack-mail/src/imap.rs`; `sync_imap`, `sync_folders`, `sync_folder` and `PENDING` in `crates/timestack/src/mail/sync.rs`; `message_places` in `crates/timestack-store/src/mail.rs`; the mail `$effect` in `ui/src/App.svelte`.
- Seen in this PC's log: after a connection dropped, each folder left failed on it at once, and nothing ended the sync or showed on the account. A dropped connection (a network error, a close, or BYE) is now opened again once, and the folder goes on. A second drop, or a server that stops answering, ends the sync and shows on the account. A refused inbox shows too; the other folders are still read.
- Found while testing: async-imap takes a closed connection for the end of an answer. SELECT then succeeds with no UIDVALIDITY, which reads as a rebuilt folder, and TimeStack removes a rebuilt folder's mail from this PC to read it again. After a read error, later answers are empty in the same way. A refused FETCH also reads as an empty list, and the flag check would then remove the folder's mail for good. The end of a connection is now an error, a lost connection takes no more commands, and an empty flag list for a folder that has messages is an error. It is not known whether this happened on this PC.
- A folder's place (`imap:<account>:<path>`) is kept after each batch of 20, not only at the end, so an interrupted first read goes on from there. Until a first read (or the read after a rebuild) ends, `imap-first:<account>:<path>` is set: its mail is not announced, and only mail of the offline period is asked for. Mail read before an error is announced and shown; actions from rules wait for the account's next sync.
- The flag check compares flags from the same query as the places, and reads an email only when its flags differ, instead of reading and parsing every email every 2 minutes.
- The window read mail again whenever anything `loadMail` reads changed: each letter typed in the search (past its 200 ms pause), and each time accounts were read after a sync. Now the `$effect` follows only the space and the mailboxes in it.

Measured on the build server: release build, encrypted database, 8,000 made-up emails in 4 mailboxes (309 MB), median of 9. The store's part of the flag check, all folders: 166.5 ms → 69.8 ms. On the sample, before: 25 backend calls for 5 letters set 40 ms apart, and 5 for new account status; now one load of mail for 5 letters typed, and none for new account status.

Verified: Rust tests `a_dropped_connection_is_lost_and_a_refusal_is_not` (a local server that closes with and without BYE, and refuses a folder and a FETCH; before the fix, SELECT succeeded on the closed connection), `an_unfinished_first_read_goes_on_from_where_it_stopped`, `places_carry_the_flags_and_sizes_count_bytes`; e2e on the sample (`ui/e2e/mail-loads.spec.ts`; its tests for search and account status fail on the code before; the full suite, 121 pass). `e2e:app` on the release exe with GreenMail (65 pass). Its new checks use a local server (`ui/e2e-app/dropping-imap.mjs`): a connection dropped in the first read of 45 emails is opened again, the search goes on from UID 21 and each email is read once; a connection closed instead of answering SELECT shows "the connection to the mail server was lost" and all 45 stay on the PC; the next sync works and reads nothing again.
Not verified: a real account dropping its connection.

## Result (2026-11-30) — emails a server does not send
Code: `run`, `search`, `fetch_all`, `uids_since`, `still_there` and `folders` in `crates/timestack-mail/src/imap.rs`; `MailError::Gone` and `done` in `crates/timestack-mail/src/lib.rs`; `state` in `graph.rs`; `crates/timestack/src/missed.rs`; `Reading`, `Read`, `keep`, `answered`, `sync_folder`, `sync_gmail` and `sync_graph` in `crates/timestack/src/mail/sync.rs`, `crates/timestack/src/mail/web.rs`.
- Cause (IMAP): async-imap's `uid_fetch` and `uid_search` leave out how the server ended the command. A refused batch was an empty one, the next batch moved the folder's saved place past it, and later syncs asked only for what comes after that place. An email sent without its text was passed in the same way. Gmail and Outlook syncs had the same fault: an email whose download failed was left out, then the history ID or delta link was saved. So were failed reads of Gmail labels.
- Every fetch, search and move now goes through `run`, which checks the server's answer. A refused batch is asked for one email at a time (at most 40 for each folder and sync), because one email that cannot be read can fail all 20. For Gmail and for each Outlook folder, 5 failures in a row leave the rest for the next sync. Only a 404 or 410 counts as gone.
- An email that did not come does not stop the sync. It goes into a list in `meta` (`imap-missed:`, `gmail-missed:` and `graphmail-missed:`), saved before the sync's place. It is asked for in the next syncs, then after 5 minutes, doubling up to a day. IMAP first asks which are still there and not marked as deleted. A rebuilt folder empties its list.
- Once for each folder or mailbox (`imap-checked:`, `gmail-checked:`, `graphmail-checked:`), the server's IDs in the offline period are compared with the emails here, to find what earlier versions skipped. The comparison is exact, because freeing space removes bodies and not records. Gmail lists at most 2,000. Outlook uses a separate listing: only the saved delta link tells what was removed. Since 2026-11-30 (doc 29, older email), IMAP and Gmail check at most the last 90 days.
- An email read late is announced and answered automatically only within a day of its date. Rules apply to it. An IMAP email already here at the same place is not read again.
- `LIST` with no folders is an error: it would replace the saved folders with none. Some servers refuse a search or fetch in an empty folder, so there a refusal counts as no emails.

Reproduced first: in a Rust test, a refused `fetch` was an empty success. The build before this change got 24 of 45 emails from a local IMAP server (`ui/e2e-app/folders-imap.mjs`) that refused one email and sent another without its text, and still had 24 after a sync once the server sent everything.

Verified: Rust tests `a_dropped_connection_is_lost_and_a_refusal_is_not` (now also a refused fetch, search and list), `emails_come_with_flags_and_a_partial_refusal_is_an_error`, `missed_emails_are_asked_for_again_until_done`, `waits_grow_to_a_day_and_no_further`, `an_email_read_late_is_news_for_a_day`, `only_an_email_that_is_gone_is_not_asked_for_again` and `delta_mime_patch_move_send` (404); the remote build (184 Rust tests). A one-time script opened the old build's data above in the new build: all 21 skipped emails came, each read once, and the next sync read none. `e2e:app` on the same release exe with GreenMail (85 pass): one refused email and one without its text leave 43 of 45, and the next sync asks for only those two; an email that Gmail and one that Outlook (mock servers) answered with 503 come with the next sync.
Not verified: real accounts; the one-time check for skipped emails on Gmail and Outlook, and on a large mailbox; the limits of 40 and 5 and the longer waits in the running app (the waits have a unit test); failed Gmail label reads.

## Result (2026-11-30) — large unread counts
Code: `tally` and `emails` in `ui/src/lib/mail-state.svelte.ts`; `ui/src/App.svelte`, `ui/src/views/Mail.svelte`, `ui/src/views/Settings.svelte`; tests `ui/e2e/mail-counts.spec.ts`.
- Reproduced first, on the sample: the count was right (1,257), but on the Mail button a count of 4 or 5 digits covered the whole icon.
- The Mail button shows 999+ above 999; its tooltip and its name for screen readers have the exact number. The folder list (inbox, stacks, Drafts) and Settings › Storage show exact numbers with commas.
- `mail_counts` has no limit. It counts the email on this PC, one copy per Message-ID in a mailbox and folder, without muted or snoozed email. A server counts all of its email, so its number is higher when it has unread email older than the offline period.
- Found in the code: for a folder read before, a longer offline period got no older email. IMAP and Gmail now download it when asked (doc 29, older email); Outlook does not yet. A first sync of a mailbox signed in with Google still gets at most its 2,000 newest emails; Download older email gets the others, except those from the last two days.

Verified: Rust test `unread_counts_are_exact_past_a_thousand` (2,350 unread in two mailboxes, one copy left out); e2e on the sample (`mail-counts.spec.ts`: 1,250 more unread emails, the icon stays visible, Mark all as read takes in every one; 900 more show as they are).
A one-time run of the release exe with a local IMAP server: 3,045 unread emails were counted exactly, in 3 to 4 ms, and the window showed 999+ and 3,045.
Not verified: the counts against a real server's; more than 3,045 unread emails; the Gmail limit of 2,000 in the running app.

## Result (2026-11-30) — trusted image senders on a page of their own
Code: `ui/src/views/settings/ImageSenders.svelte`; the row in `ui/src/views/Settings.svelte`; `SearchList` (doc 03).
- Settings › Mail had a row for each sender. It now has one row with their number and **Show all**, while images are blocked. Its page lists them by address, 50 at a time, with a search that takes * and ?. **Remove** has Undo. When images are not blocked, the page (from Find a setting) says that they show from every sender.

Verified: e2e on the sample (`ui/e2e/settings-pages.spec.ts` with 122 senders; `mail.spec.ts`: a sender trusted from an email is removed there).
Not verified: the note shown when images are not blocked.

## Result (2026-12-01) — accounts: one list, and Remove asks first
Code: Accounts and `removeAccount` in `ui/src/views/Settings.svelte`, `ui/src/views/settings/ConfirmDialog.svelte`.
- **Remove** took an account away at once, without Undo. It now asks, with the focus on Cancel. It says that the calendars, events and mail no longer show, that the saved sign-in is deleted from this PC, that nothing is deleted from the account itself, and that email imported from files may not come back. What Remove does did not change (`remove_account` in `crates/timestack/src/commands/accounts.rs`). It leaves the emails in the database, where they no longer show.
- **Add account** is at the top. **Edit addresses** and **Remove** are in **⋯**.
- Trusted senders are one list too.

Verified: e2e (`ui/e2e/settings-pages.spec.ts`: Cancel and Remove; `accounts-repeat.spec.ts`, `status.spec.ts`, `mail.spec.ts`).
Verified in the release exe: `e2e:app` (94 pass, none failed; on this PC, the backup, app lock and AI key checks are skipped) removes an account after the question.
Not verified: whether imported email comes back when its account is added again.

## Result (2026-12-01) — removing an account deletes its email
Code: `crates/timestack-store/src/removed.rs`, `delete_account` in its `lib.rs`, `crates/timestack/src/erase.rs`; `removeAccount` in `ui/src/lib/mail-state.svelte.ts`, Accounts and Storage in `ui/src/views/Settings.svelte`.
- Seen in a run of `e2e:app`: the email of removed accounts stayed in the database. No list showed it, but address suggestions used it, it took space, and nothing removed it.
- **Remove account** says what is deleted, and that it cannot be undone. In one transaction, the account and its calendars are marked as removed, its events and follow-ups as deleted, what it had to send is canceled, its sync positions go, and an order to delete its email is kept (`erase-mail:<account>` in `meta`). From then on, no list, count, conversation or address suggestion uses its email, and the one open in the reader closes.
- The email is deleted in the background, also after a restart. Drafts kept only here go too. Storage shows how many are left. Nothing is deleted on the mail server.
- Only an account whose own record says it was removed counts, and this is looked up for each batch. One that is not in the list of accounts is not enough: a record that cannot be read empties that list. An account that is added again with the same ID takes its order back.
- Nothing comes back: email and email to send of a removed account are refused, so a sync or a download that still runs ends. A renewed sign-in is saved only while the account is there, and **Edit addresses** changes the account as it is now. Both could bring back what was removed.
- Email of accounts removed with earlier versions has no order. Accounts points to Storage, which names the accounts and the number of emails. **Delete email** asks first, and deletes only the email of the accounts it named.
- An email that could not be sent was taken out of the outbox and put back for the next try. One of a removed account was tried every minute, without an end. Now only its time changes, so one that was canceled meanwhile does not come back.
- What stays: the records of the account and its calendars, and its events, marked as deleted; Contacts; OpenPGP keys; backups; and copies of the data folder (`TimeStack` beside `TimeStack Preview`, `.previous`), which are separate databases. The file keeps its size, and its space is used again. Giving it back would copy all of the database, with everything waiting. SQLite is built to write zeros over what is deleted (`SQLITE_SECURE_DELETE`, checked in a test). The write-ahead log, encrypted like the database, can hold older pages until they are written over.

How it stays quick. Email is deleted for about 15 ms at a time, with pauses of 35 ms. That was not enough: a connection copies the write-ahead log into the file after a write, and waits for the disk with the database held. A connection of its own does this now (`LogCopier`). The log starts over with a small write when all of it was copied and nothing was written since. Otherwise only the deletion waits, and tries again. A last copy with the database held took 2 to 4 seconds, however little was left, so there is none. The database copies its log itself again once it has started over, and in any case from 256 MB on.

Measured on a server with a slow disk, with an encrypted database of 2,001 emails to delete (one of 25 MB) and 1,000 to keep, while someone opens lists and reads counts all the time, marks an email as read every 2 seconds, and a sync saves 5 emails every 13. Slowest times, with the wait for the database:

| | No deletion | Log copied by the database | Now |
|---|---|---|---|
| Open a list | 1 ms | 3,232 ms | 139 ms |
| Unread counts | 1 ms | 1,379 ms | 59 ms |
| Mark as read | 440 ms | 278 ms | 43 ms |
| Save an email | 535 ms | 993 ms | 9 ms |
| 1 second or more | none | 13 times | none |
| Log, at most | 4 MB | 25 MB | 73 MB |

Verified: Rust tests (only the email asked for, one at a time; nothing comes back; email of earlier versions only when asked; an account whose record cannot be read keeps its email; after the database is opened again; the log, encrypted and not, with SQLite's integrity checks). e2e on the sample (`ui/e2e/removed-mail.spec.ts`), which failed before. The exe on this PC, on made-up email in a scratch data folder:
- `ui/e2e-app/run.mjs`, with its steps for this: 120 checks passed (backup and app lock are left out on this PC). 460 emails, 400 of them with an attachment of about 115 KB, were deleted in 2 seconds. The slowest list, count, save and opening of an email meanwhile took 73 ms. The log had at most 42 MB.
- A test that is not in the repository, with the published 1.1.0-beta.14 and then this version on the same data folder: 15 checks passed. 460 emails of a mailbox removed in beta.14 were still there after the update, in no list, search or suggestion. **Cancel** deleted none, and **Delete email** only those; the 860 and 80 of two other mailboxes stayed. Then the one with 860 was removed, and the program was ended by force while it deleted them. Started again, it deleted the rest by itself. The last mailbox was unchanged, with the text of its emails, the mail servers still had everything, a sync brought nothing back, and beta.14 could still open the database.

Not verified: real mailboxes; a database as large as that of a mailbox used for years, in the exe; writes that never pause for as long as one copy takes (the deletion waits, and from 256 MB on the database copies its log itself, with a wait); a full disk.

## Result (2026-12-04) — sync one account, or only when asked
Code: `sync_one` and `set_manual_sync` in `crates/timestack/src/commands/accounts.rs`; `Account.manual` and `sync_due` in `crates/timestack-core/src/account.rs`; `ensure_watcher` in `crates/timestack/src/mail/mod.rs`; the account menu in `ui/src/views/Settings.svelte`.
- Asked by the owner: a way to sync one account, or to sync it only by hand.
- The menu of each account in Settings › Accounts has **Sync now**, which syncs that account alone (then the calendar copies), and **Sync only when I ask** or **Sync automatically**, with Undo. Such an account says "Syncs only when you ask" and is left out of the syncs every few minutes and of IDLE (its watcher stops); **Sync now** in Status, Refresh in Mail and its own **Sync now** still sync it. Older records sync automatically (`manual` false).

Verified: `npm run check`; e2e (`ui/e2e/status.spec.ts`: Sync now on one account shows Syncing…, then Connected and a message; the choice stays after a reload and goes back); Rust test `signs_in_with_the_login_when_set` (an account synced only when asked is never due).
Not verified: in the exe with real accounts; that an IMAP watcher ends after the choice (it ends when its 25-minute wait ends or mail arrives).

## Result (2026-12-07) — the folder pane
Asked by the owner: a colored folder pane, in the manner of Bulwark, with counts and a way to reach each account's folders.
Code: `ui/src/components/MailPane.svelte`; `mailGo`, `listMailIds` and `loadMailNow` in `ui/src/lib/mail-state.svelte.ts`; `folder_counts` in `crates/timestack-store/src/mail.rs`, `mail_folder_counts` in `crates/timestack/src/commands/mailbox.rs`; `--f-*` tokens and `.fsec`, `.fhead`, `.frow`, `.fold` in `ui/src/styles/app.css`.
- Sections that fold, with a chevron: **Favorites** (only once a folder is added), the space (**All accounts**, or the space's name) with its inbox, stacks, **Starred**, **Snoozed**, **Scheduled**, **Drafts**, **Sent**, **Archive**, **Spam**, **Trash**, **Attachments** and **Waiting for reply**, then, when the space has two mailboxes or more, one section per account (its name and address) with **Inbox**, **Drafts**, **Sent**, **Archive**, **Spam** and **Trash**. Account sections start folded; what is opened or folded is kept (`mailPane` in the settings). An account with an error shows it under its name. **Add account** ends the pane.
- An account's folder lists that mailbox alone; its title is "Archive · Contoso". The space's rows list every mailbox of the space, as before.
- Counts: unread in bold and the total, "14 / 41"; a folder with nothing unread shows its total. Settings › Mail › **Folder counts** (`folderCounts`): **Unread and total** (default) or **Unread**. Totals of 10,000 and more are written "12K". Drafts show their total only; Snoozed and Attachments show none; Sent shows the number waiting to send in bold while there is one; Scheduled shows the emails scheduled; Waiting for reply shows the replies due in bold, otherwise how many are waited for. Screen readers hear "7 unread, 8 in all".
- The counts come from one command, `mail_folder_counts`, with four reads on the existing indexes (`messages_unread`, `messages_by_account`, `messages_starred`); no change to the schema. Totals count copies of one email delivered to two mailboxes twice; unread counts them once, as before.
- Every row has **⋯** (shown on hover or focus) with **Add to Favorites**; in Favorites, **Move up**, **Move down** and **Remove from Favorites**. Favorites (`mailFavorites`) may hold a space's list or one account's folder; one of an account in another space is not shown.
- Below 1180 px the pane is a drawer: **Folders** beside the title opens it; choosing a folder or Esc closes it. Before, the pane could not be reached in a narrow window.

Verified: `npm run check`; e2e on the sample (`ui/e2e/mail-pane.spec.ts`: icon colors at least 3:1 and all different in light, dark and black; "unread / total" and Unread only; Favorites added, moved, opened and removed, kept after a reload; an account's section lists its mailbox alone and stays open after a reload; the drawer at 1000 px; the mail suites updated for the pane, 63 pass); store test `folder_counts_give_unread_and_total_by_account`; light and dark screenshots.
Not verified: in the exe with real mailboxes; with a screen reader; the time of `mail_folder_counts` on a large mailbox (it uses the same indexes as the lists).

## Result (2026-12-07) — folders of your own in the pane
The account sections of the folder pane list the account's own folders, Gmail labels and Outlook folders after its standard folders, and a space with one mailbox lists them under its lists. See doc 16 for the sync, Move to and the folder actions.

## Result (2026-12-07) — the sender's card
Code: `who` in `ui/src/views/Mail.svelte`, `ui/src/components/PersonCard.svelte`. In the email shown, the sender's name is a button and their picture opens the same card (docs/features/38-contacts.md): their recent email and files, Write, Search their email, and Open in Contacts or Add to Contacts. Your own emails and the folded emails of a conversation keep the plain name.
Verified: `ui/e2e/contact-card.spec.ts`.

## Result (2026-12-08) — clearer words for syncing by hand
Code: `ui/src/views/Settings.svelte`, `ui/e2e/status.spec.ts`.
- The account menu says **Turn off automatic sync** and **Turn on automatic sync** (was "Sync only when I ask" and "Sync automatically"); such an account says "Automatic sync is off" (was "Syncs only when you ask"), and the notices say "Automatic sync is off for {account}. Use Sync now to sync it." and "Automatic sync is on for {account}." Translated in the six languages; nothing stored changed (`manual` stays).

Verified on this PC (Chromium, sample backend): `npm run check`; `e2e/status.spec.ts` with the new words, kept after a reload.

## Result (2026-12-11) — Print
Code: `ui/src/lib/print.ts` (`printDoc`, `emailPage`); `printMail` and the Ctrl+P case of `keys` in `ui/src/views/Mail.svelte`; `print` in `ui/src/lib/icons.ts`; Ctrl+P in `ui/src/components/Shortcuts.svelte`.
- **Print** (an icon in the reader's bar, or Ctrl+P in Mail) prints the email open in the reader: its subject (the encrypted subject, when it has one), From, To, Cc and the date, then the email as its sender wrote it, black on white whatever the theme.
- The page is built in a frame of its own, as the reader's is: no scripts, and remote images only when they show in the reader (Show images or a trusted sender). It then opens the system's print dialog, which in the app is WebView2's print preview, with Save as PDF. The frame stays, hidden, until the next print.

Verified: e2e on the sample (`ui/e2e/print.spec.ts` › an email prints with its subject, people and date, and no remote images unless shown; the print dialog is replaced by a recorder).
Not verified: the print preview of the real app (WebView2), and a printer.
