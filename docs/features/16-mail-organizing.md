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
