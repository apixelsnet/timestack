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
Code: `crates/timestack-mail/` (`parse.rs` with mail-parser, `clean.rs` with ammonia, `stacks.rs`, `imap.rs` with async-imap and IDLE), `crates/timestack-core/src/mail.rs`, store migration 3 and `crates/timestack-store/src/mail.rs`, `crates/timestack/src/mail.rs` (`sync_imap`, `ensure_watcher`, `notify_new`), mail commands; UI `ui/src/views/Mail.svelte`, mail state in `state.svelte.ts`, Add account › Any other mailbox (IMAP).
- IMAP over TLS (`imaps://`, port 993) or plain (`imap+plain://`, for a server on the network only). Presets: Fastmail, iCloud Mail, Yahoo Mail, another server. Password in Windows Credential Manager.
- Sync of the standard folders (inbox, sent, drafts, archive, trash, spam; found by special-use flags or common names) for the offline period (Settings › Storage › Offline mail, 90 days by default), new UIDs after the last one per folder with UIDVALIDITY checked, flags (read, starred) refreshed and removals noticed. Every 2 minutes, and at once through one IDLE connection per account on the inbox.
- Messages are kept with their raw form, cleaned HTML and text; FTS5 search over subject, people and text. Conversations by References/In-Reply-To; the reader shows earlier messages of the conversation.
- Safe HTML: ammonia removes scripts, forms, frames and handlers, keeps styles; links open in the browser (http, https, mailto only, through `open_url`). The reader is a sandboxed frame without scripts whose own content policy blocks remote images until Show images (Settings › Mail › Block remote images).
- Lists: All inboxes or the space's inboxes, stacks, Screener, Attachments, Starred, Snoozed, Drafts, Sent, Archive, Spam, Trash; chips Unread, Starred, Attachments, Has a date; search; unread counts and the badge on Mail. Mark as read when opened, after 3 seconds, or never.
- New-mail notifications per space (Settings › Notifications › email: All email, Important people only, Off), not in quiet hours, not for muted or screened mail.

Verified: Rust tests (parsing people, threads, dates, HTML, attachments and their bytes; cleaning; stacks and needs-a-reply; store lists, stacks, screener, files, search, counts, pins kept over a sync, outbox). e2e with the sample backend (inbox, stacks, reading marks read, thread, search, images, keyboard). the release exe on this PC (`npm run e2e:app` with `TIMESTACK_E2E_MAIL_HOST` pointing at a GreenMail test server on the build server, IMAP and SMTP without TLS, sign-in off): the inbox read after adding the mailbox; a message from a new sender arrived through IDLE.
Not verified: a real provider over TLS (Fastmail, iCloud, Yahoo); 100,000 messages; Gmail and Outlook mail (they come next).

## Result (2026-11-25) — Gmail and Outlook mail
Code: `crates/timestack-mail/src/gmail.rs`, `graph.rs`, `b64.rs`; `sync_gmail`, `sync_graph`, `intake`, `web_action` in `crates/timestack/src/mail.rs`; mail scopes in `crates/timestack-calendar/src/oauth.rs`.
- Signing in to Google or Microsoft now also asks for mail (Gmail: modify, send, basic settings; Microsoft: Mail.ReadWrite, Mail.Send, MailboxSettings.ReadWrite); accounts added before must sign in again for mail.
- Gmail: the offline period's messages the first time (`newer_than:<days>d`), then changes through history IDs (new, removed, relabeled); a history too old starts again. Labels give the folder (Inbox, Sent, Drafts, Archive, Spam, Trash), unread and starred.
- Outlook: each well-known folder (inbox, sentitems, drafts, archive, deleteditems, junkemail) through its own delta link; new messages are read as MIME; an expired link starts again.
- Both go through the same screener, rules and notifications as IMAP mail.
Verified: Rust tests with mock Gmail and Graph servers (profile, list, raw, history, too-old history, modify and send bodies; delta over two pages with a removal, MIME, patch, move, send). The release exe against mock Google and Microsoft servers: Gmail and Outlook messages in the inbox, a star and read sent to Gmail, an archive sent to Outlook.
Not verified: real Gmail and Outlook mailboxes (they need registered client IDs).
