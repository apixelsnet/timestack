# 15 — Writing mail

Phase 2.

## Scope
- Compose, reply, forward, rich text, signatures per mailbox, send-as, drafts, Undo send (10 s outbox), Send later, insert free times.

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
Not verified: STARTTLS and TLS servers; Gmail and Outlook sending (next).

## Result (2026-11-25) — sending from Gmail and Outlook
Gmail accounts send through the Gmail API (`messages/send`, raw MIME in base64url) and Outlook accounts through Graph (`sendMail` with MIME); both keep the sent copy themselves. Verified with mock servers in Rust tests; not with real mailboxes.
