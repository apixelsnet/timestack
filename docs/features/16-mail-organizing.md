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
Not verified: rules and unsubscribe (next).
