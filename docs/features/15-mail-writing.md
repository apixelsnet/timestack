# 15 — Writing mail

Phase 2.

## Scope
- Compose, reply, forward, rich text, signatures per mailbox, drafts, Undo send (10 s outbox), Send later, insert free times.

## Notes
- SMTP through lettre for IMAP accounts; Gmail and Graph send through their APIs.

## Done when
Each account type sends, undoes and schedules a message.

## Result (2026-11-25) — writing and sending (IMAP accounts)
Code: `crates/timestack-mail/src/compose.rs` (mail-builder), `smtp.rs` (lettre: `smtps://` 465, `smtp://` 587 with STARTTLS, `smtp+plain://`), outbox in the store, `queue` and the outbox worker in `crates/timestack/src/mail/send.rs`; UI `ui/src/components/Compose.svelte`.
- New mail, Reply, Reply all, Forward (quoted, threaded with In-Reply-To and References), quick reply in the reader; From any mailbox; To and Cc; bold, italic, lists, links; signatures per mailbox (settings `sigs`); files up to 20 MB each; Insert free times (the next three working days with an hour free between 9:00 and 17:00).
- Undo send: the message waits in the outbox for the Undo time (Settings › Mail, 10 seconds by default; Off sends at once) and the toast's Undo brings the draft back. Send later: in 1 hour, tomorrow at 8:00, Monday at 8:00, or **Choose a date and time…**. A failed send stays in the outbox and is tried again each minute.
- A copy goes to the Sent folder by IMAP APPEND, except on servers that keep one themselves (Gmail, Outlook).

Verified: Rust test (built message read back: subject, threading, text part, attachment). e2e (send, Undo, send again; reply prefill). the release exe on this PC (`npm run e2e:app` with `TIMESTACK_E2E_MAIL_HOST` pointing at a GreenMail test server on the build server, IMAP and SMTP without TLS, sign-in off): a message written in the window was sent through SMTP after the Undo time and arrived in the inbox.
Not verified: STARTTLS and TLS servers.

## Result (2026-11-27) — faster sending, your name, fewer emails taken for spam
Code: `start`, `send_due`, `keep_sent_copy`, `sender_name` and `DraftIn::from_name` in `crates/timestack/src/mail/mod.rs`, `crates/timestack/src/mail/send.rs`; `document` in `crates/timestack-mail/src/compose.rs`; Settings › Mail (`senderNames`, Undo send Off) in `ui/src/views/Settings.svelte`; `sendMail` in `ui/src/lib/mail-state.svelte.ts`; every address under the mailbox in `ui/src/views/Mail.svelte`.
- Faster: "Sent." comes as soon as the server takes the message. The copy put in an IMAP Sent folder and the sync after it run afterward, instead of first (a second sign-in to the server). The outbox worker wakes at once when an email is queued or sent now, instead of at its next 2-second turn. **Undo send** can be **Off (sends at once)**.
- **Your name** (Settings › Mail, per mailbox): the From header carries it ("Alex Morgan" <alex@example.com>); one line, at most 80 characters, also on automatic replies and invitation answers. Empty sends the bare address as before.
- The HTML part is a whole document (`<!DOCTYPE html>`, `<html>`, `<body>`); a bare fragment is scored as spam by some filters. Date, MIME-Version and Message-ID are checked by a test.
- Mail's list of accounts shows every address of a mailbox, not only its own.
- Whether email lands in the inbox mostly depends on the domain's SPF, DKIM and DMARC records, which the provider signs and the domain owner publishes; docs/SETUP.md (Troubleshooting) says what to add.

Verified: e2e on the sample (`ui/e2e/mail.spec.ts`: your name on a sent email, every address in Mail); Rust test of the built message; the remote build; the release exe on this PC with a GreenMail test mailbox on the local network: with Undo send Off, 1.6 s from Send to "Sent." and 1.9 s to the email in the inbox (sent to itself), from "Ana Tester".
Not verified: delivery to Gmail's inbox after these changes; the time saved against an internet mail server.

## Result (2026-11-27) — send later at any time, and the outbox in Sent
Code: `Compose.svelte` (Send later), `Mail.svelte` and `showOutbox`, `editOutbox`, `sendOutboxNow` in `ui/src/lib/mail-state.svelte.ts`; `send_due`, `send_now`, `send_error` in `crates/timestack/src/mail/send.rs`; `mail_outbox`, `mail_send_now` in `crates/timestack/src/commands/mailbox.rs`.
- Send later › **Choose a date and time…** shows a date and a time, starting an hour from now rounded up to 15 minutes; **Schedule** (or Enter) queues the email, and a time less than a minute away says "Choose a time at least a minute from now." The notice names the day: "Scheduled for Thu, Dec 3, 09:30."
- Emails still in the outbox are listed first in **Sent** under **Waiting to send**, with the recipients, subject and state: "Sending…" during the Undo time, "Scheduled for …", or "Not sent: <the server's reason> Tries again at …" after a failed try. **Send now** sends a scheduled or failed one at once; **Edit** takes it out and opens it again. Sent's count in the folder list is the number waiting, red while one is failing, and other folders show "1 email is not sent yet" with **Show**. The "Not sent yet" notice has **Show** too.
- The reason of a failed try is kept in memory by the outbox worker (filled again by the next try after a restart).
- After a send works, the account syncs at once so the sent copy is in Sent without waiting for the next sync. A copy that cannot be put in an IMAP Sent folder (no Sent folder, or APPEND refused) is logged as `sent copy: …` instead of being dropped silently.

Verified: e2e on the sample (`ui/e2e/mail.spec.ts`: the date and time picker, a scheduled email waiting in Sent and Send now; a refused email with its reason, the notice in other folders, Edit); the remote build.
Not verified: a failing SMTP server with the Windows build.

## Result (2026-11-25) — sending from Gmail and Outlook
Gmail accounts send through the Gmail API (`messages/send`, raw MIME in base64url) and Outlook accounts through Graph (`sendMail` with MIME); both keep the sent copy themselves. Verified with mock servers in Rust tests; not with real mailboxes.

## Result (2026-11-27) — AI while writing
Write with AI (**/** at the start of a line, or the toolbar button) and gray suggestions taken with Tab, in `ui/src/components/Compose.svelte`. See `docs/features/31-ai.md` (Result 2026-11-27).

## Result (2026-11-26) — sending from another address
Code: `from` on `DraftIn` and `queue` in `crates/timestack/src/mail/send.rs`; From in `ui/src/components/Compose.svelte`; `replyTo` and `addressesOf` in `ui/src/lib/mail-state.svelte.ts`.
- From lists every address of every mailbox ("Name · address"). A draft carries `from`, one of the account's addresses (empty: its own); any other address is refused with "… does not send from …; add it to the mailbox's addresses in Settings › Accounts". It is the From header, the SMTP sender and the domain of the Message-ID.
- A reply goes out from the address the email was sent to (To or Cc), or the one it was sent from in Sent; Reply all leaves out every address of the mailbox. Automatic replies and invitation answers do the same, and the invitation answer names that address as the attendee.

Verified: e2e on the sample (From offers the other addresses; the sent email is from the chosen one); the remote build.
Not verified: a reply from another address through a real server.

## Result (2026-11-27) — the quote in a reply
Code: `quotedBody` and `quote` in `ui/src/lib/mail-state.svelte.ts`.
- The composer is part of the window, not a sandboxed frame, so the quoted email is put in it safely: a text-only email and the sender's name are escaped, and while images are blocked for that email its remote images are left out and CSS backgrounds (`url(…)`) removed. The signature is escaped too.

Verified: e2e on the sample (`ui/e2e/mail.spec.ts`: a reply to the newsletter quotes its text without its remote image).

## Result (2026-11-28) — drafts and one row of controls
Code: `save_draft`, `open_draft`, `delete_draft` and the draft case of `apply_local` in `crates/timestack/src/mail/drafts.rs`; `mail_draft_save`, `mail_draft_open`, `mail_draft_delete` in `crates/timestack/src/commands/mailbox.rs`; `openDraft` and `sendMail` in `ui/src/lib/mail-state.svelte.ts`; the drafts block and the footer in `ui/src/components/Compose.svelte`; `openRow` in `ui/src/views/Mail.svelte`; `mailDraft*` in `ui/src/lib/backend/sample.ts`.
- What is written is saved two seconds after a change (input in any field, From, a suggestion taken, the reminder, Encrypt, Sign) and when Compose closes (✕, or another draft opened in its place); one save runs at a time, so a new draft is made once. Nothing is saved while To, Cc, Subject and the email's own words (without signature blocks and quote) are empty. The footer says "Saving…" then "Saved to Drafts"; ✕ says "Saved to Drafts."
- A draft is a `messages` row in `drafts` with an empty remote place, built through `compose::build` and `parse::parse` like a sent email, plus meta `draft:<id>` with the composer's JSON (`DraftIn` without files and send time, signature marks kept). Syncs leave it alone: IMAP skips rows with no remote place, and a folder rebuilt on the server (UIDVALIDITY) no longer removes mail kept only on this PC (imports too). Gmail and Outlook remove only IDs they report.
- Clicking a draft in Drafts opens it in Compose (title "Draft"); a reply draft stays a reply. Send removes the draft once the email is in the outbox; Discard (and Delete in the reader) removes it, "Draft discarded."
- The footer is one row: **Send** with a chevron menu (Send later: In 1 hour, Tomorrow at 8:00, Monday at 8:00, Choose a date and time…), then icon buttons Attach files, Remind me if no reply (a bell menu; the button shows "2 days" when set), Encrypt, Sign (with a key), the draft state, and Discard (trash).

Verified: e2e on the sample (`ui/e2e/mail.spec.ts`: a new email closed, listed in Drafts as "To: …", opened again with its text, discarded; `contacts-tools.spec.ts`: the reminder menu; the whole suite, 105 tests); screenshots of Compose in the dark theme; the remote build.
Not verified: drafts with the Windows build against real mailboxes. Drafts are not put on the server (IMAP APPEND, Gmail drafts, Graph), so they do not show in other mail apps.

## Result (2026-12-07) — Scheduled
Code: `ui/src/components/MailPane.svelte`, `outboxHere` in `ui/src/views/Mail.svelte`, `sendMail` in `ui/src/lib/mail-state.svelte.ts`.
- Emails sent later are listed in **Scheduled** in the folder pane, with their time, **Send now** and **Edit**; its count is how many are scheduled. **Sent** keeps **Waiting to send** for emails in their Undo time and those the server refused. Empty, Scheduled says "Nothing is scheduled. In a new email, choose Send later beside Send."
- The folder counts are read again as soon as an email is sent or scheduled.

Verified: e2e on the sample (`ui/e2e/mail.spec.ts` › send later at a date and time of your own: listed in Scheduled with its count, not in Sent; Send now moves it to Sent).
Not verified: in the exe.

## Result (2026-12-07) — @mentions
Code: `mentionCheck`, `takeMention`, `mentionKeys` and `sentMentions` in `ui/src/components/Compose.svelte`; `mentionSeen` in `ui/src/lib/types.ts`.
- Typing @ and a name in the message (after a space, a parenthesis or at the start of a line) lists **People to mention**: the same people as To, Contacts first, then people from mail, up to 6. Arrow keys move, Enter or Tab takes one, Esc closes the list and keeps the text.
- The person chosen is a chip in the text, "@Sam Lee" in accent text with no fill, that moves and deletes as one piece, and goes to To unless they are in To or Cc already. A message says **Added Sam Lee to To.** with **Undo**, which takes them out of To and leaves the chip; the first time, it also says that taking out the mention leaves them there. Taking the chip out does not change To.
- Sent, a chip is bold text with a `mailto:` link, so it reads well in any mail app; drafts keep the chip. AI writing and Tab suggestions leave chips as they are, as they cannot be edited inside.

Verified: `ui/e2e/mail-mentions.spec.ts` (keyboard, To, Undo, the first-time message, no second copy in To, Esc, the sent HTML).
Not verified: a draft opened again after a restart in the real app; a screen reader.

## Result (2026-12-11) — drafts on the mail server
Code: `crates/timestack/src/mail/drafts.rs` (`save_draft`, `upload_later`, `upload`, `upload_pending_drafts`, `remove`, `take_place_of`, `open_draft`, `is_own_draft`, `delete_draft`); `Conn::save_draft` and `remove_draft` in `crates/timestack-mail/src/imap.rs`; `save_draft`, `drafts_with` and `delete_draft` in `gmail.rs`; `create_draft` and `delete` in `graph.rs`; the skip in `keep` (`crates/timestack/src/mail/sync.rs`); the call after each sync in `sync_account` (`crates/timestack/src/sync.rs`); `replaces` on `DraftIn`; `openDraft` in `ui/src/lib/mail-state.svelte.ts` and `openRow` in `ui/src/views/Mail.svelte`.
- A draft is still saved here first, as before. Five seconds after its last change it goes to the server, one draft at a time: IMAP appends it to Drafts (`\Seen \Draft`) and then deletes its earlier copies, found by the Message-ID that every version shares (made from its ID here); Gmail replaces it with `drafts.update`, or makes it again with `drafts.create` when it was sent or deleted elsewhere; Outlook makes a new draft from the MIME and deletes the earlier one, as it cannot change one from MIME. No new sign-in permission: `gmail.modify` and `Mail.ReadWrite` cover drafts.
- Meta `draft-server:<id>` keeps where the copy is (account, Message-ID, Gmail draft ID or Outlook message ID, and the message ID a sync reads); `draft-own:<Message-ID or server ID>` names the draft here, so a sync leaves the server's copy out and the draft shows once; `draft-pending:<id>` marks a version not on the server yet. After each sync of an account, its marked drafts, and drafts kept here before this version, go up.
- Sent or discarded, the draft goes from this PC at once and from the server after any upload under way, so the copy that upload made is the one removed. Moved to another account in From, its copy leaves the first account. Marked **Encrypt**, it is never uploaded, and a copy already there is removed.
- A draft that a sync brings from the server (written on another device) opens in New email: To and Cc as typed (`Name <address>`), the subject, the body and the answered email. Nothing changes until it is saved; the draft saved from it then takes its place, here at once and on the server in the background.

Verified: Rust tests (Gmail drafts replaced, made again, found by Message-ID and deleted; Outlook draft made from MIME and deleted; names as typed), clippy on Linux; `a_draft_saved_again_keeps_one_copy_on_a_test_server` in `imap.rs` against GreenMail on the build server (`TIMESTACK_TEST_IMAP`, run with `--ignored`): saved twice, one copy left, the newest, marked read; removed, then nothing left; e2e on the sample (`ui/e2e/mail.spec.ts` › a draft started on another device opens in Compose, and the draft saved from it takes its place; the whole suite, 222 pass).
Not verified: the real app (the real-app tests need TimeStack closed), Gmail and Outlook with real accounts; whether Outlook keeps the Message-ID of a draft made from MIME (the copy is matched by its ID too, so it is not shown twice either way).
