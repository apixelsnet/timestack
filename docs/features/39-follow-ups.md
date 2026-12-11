# 39 — Follow-up reminders

## Scope
- "Remind me if no reply" on an email being written: after 1 day, 2 days, 3 days, 1 week or 2 weeks.
- Mail › Waiting for reply lists those emails; a notification comes when the time is up with no reply.
- Write a follow-up (a reply to the email sent) or put it away with Done.

## Done when
An email sent with a reminder waits until someone answers, and shows as due, once notified, when nobody did in time.

## Result (2026-11-28)
Code: `FollowUp`, `FollowState` and `due_after` in `crates/timestack-core/src/followup.rs`; records of kind `followup`, `follow_ups`, `put_follow_up` and `has_reply` in `crates/timestack-store/src/lib.rs`; `follow`, `list`, `done`, `check` and `follow_up_for` in `crates/timestack/src/people.rs`; the follow-up in `queue` (`crates/timestack/src/mail/send.rs`) and in `mail_unsend`; `check` in the reminders tick (`crates/timestack/src/reminders.rs`); commands `follow_ups` and `follow_up_done`; the reminder next to Send (`ui/src/components/Compose.svelte`), Waiting for reply (`ui/src/views/Mail.svelte`), Settings › Mail › Remind me if no reply.
- The reminder is set per email next to Send; Settings › Mail › Remind me if no reply sets what a new email starts with (Off at first).
- A reply counts when an email of the same mailbox, not in Sent or Drafts and newer than the one sent, answers it (In-Reply-To) or is in its conversation. Undo send, Edit in the outbox, and an email taken back before it is sent stop the reminder.
- Every 20 seconds (with the reminders): a reply marks it Replied; when the time is up, it becomes due and one notification says "No reply yet" with the subject and the first recipient (its button opens Waiting for reply).
- Waiting for reply shows waiting and due emails, and those answered in the last week; the count beside it is the number due, else the number waiting.

- A copy of the email itself arriving in your inbox (sent to yourself too, or through a list you are on) is not a reply.

Verified: Rust tests (`followup.rs`: states and times; store: a reply in the conversation, not one from before, not another mailbox, not a copy of the email itself); browser e2e (`ui/e2e/contacts-tools.spec.ts`): send with a 2-day reminder, waiting, due after 50 hours with the count, Write a follow-up (Re: subject), Done. Release exe with a test mail server (`ui/e2e-app/run.mjs`): an email sent to another address with a copy to yourself waits; the copy arrives and does not close it; a reply with In-Reply-To sent to the mailbox marks it Replied.
Not verified: the notification on Windows.
