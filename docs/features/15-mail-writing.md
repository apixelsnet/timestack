# 15 — Writing mail

Phase 2.

## Scope
- Compose, reply, forward, rich text, signatures per mailbox, drafts, Undo send (10 s outbox), Send later, insert free times.

## Notes
- SMTP through lettre for IMAP accounts; Gmail and Graph send through their APIs.

## Done when
Each account type sends, undoes and schedules a message.

## Result (2026-11-25) — writing and sending (IMAP accounts)
Code: `crates/timestack-mail/src/compose.rs` (mail-builder), `smtp.rs` (lettre: `smtps://` 465, `smtp://` 587 with STARTTLS, `smtp+plain://`), outbox in the store, `queue` and the outbox worker in `crates/timestack/src/mail.rs`; UI `ui/src/components/Compose.svelte`.
- New mail, Reply, Reply all, Forward (quoted, threaded with In-Reply-To and References), quick reply in the reader; From any mailbox; To and Cc; bold, italic, lists, links; signatures per mailbox (settings `sigs`); files up to 20 MB each; Insert free times (the next three working days with an hour free between 9:00 and 17:00).
- Undo send: the message waits in the outbox for the Undo time (Settings › Mail, 10 seconds by default) and the toast's Undo brings the draft back. Send later: in 1 hour, tomorrow at 8:00, Monday at 8:00. A failed send stays in the outbox and is tried again each minute.
- A copy goes to the Sent folder by IMAP APPEND, except on servers that keep one themselves (Gmail, Outlook).

Verified: Rust test (built message read back: subject, threading, text part, attachment). e2e (send, Undo, send again; reply prefill). the release exe on this PC (`npm run e2e:app` with `TIMESTACK_E2E_MAIL_HOST` pointing at a GreenMail test server on the build server, IMAP and SMTP without TLS, sign-in off): a message written in the window was sent through SMTP after the Undo time and arrived in the inbox.
Not verified: STARTTLS and TLS servers.

## Result (2026-11-25) — sending from Gmail and Outlook
Gmail accounts send through the Gmail API (`messages/send`, raw MIME in base64url) and Outlook accounts through Graph (`sendMail` with MIME); both keep the sent copy themselves. Verified with mock servers in Rust tests; not with real mailboxes.

## Result (2026-11-27) — AI while writing
Write with AI (**/** at the start of a line, or the toolbar button) and gray suggestions taken with Tab, in `ui/src/components/Compose.svelte`. See `docs/features/31-ai.md` (Result 2026-11-27).

## Result (2026-11-26) — sending from another address
Code: `from` on `DraftIn` and `queue` in `crates/timestack/src/mail.rs`; From in `ui/src/components/Compose.svelte`; `replyTo` and `addressesOf` in `ui/src/lib/state.svelte.ts`.
- From lists every address of every mailbox ("Name · address"). A draft carries `from`, one of the account's addresses (empty: its own); any other address is refused with "… does not send from …; add it to the mailbox's addresses in Settings › Accounts". It is the From header, the SMTP sender and the domain of the Message-ID.
- A reply goes out from the address the email was sent to (To or Cc), or the one it was sent from in Sent; Reply all leaves out every address of the mailbox. Automatic replies and invitation answers do the same, and the invitation answer names that address as the attendee.

Verified: e2e on the sample (From offers the other addresses; the sent email is from the chosen one); the remote build.
Not verified: a reply from another address through a real server.
