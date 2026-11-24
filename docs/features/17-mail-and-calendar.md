# 17 — Mail and calendar together

Phase 2.

## Scope
- Invites (accept, decline, propose), reservations, bills and deadlines, reschedule replies, matching events, automatic replies from trips.

## Notes
- Extraction runs locally on schema.org markup and simple patterns; AI (31) only when turned on.

## Done when
An invite, a flight reservation and a bill each turn into the right item.

## Result (2026-11-25) — dates found in mail
Code: `crates/timestack-mail/src/extract.rs`. Invitations (a `text/calendar` part with METHOD:REQUEST: title, time, place, organizer), reservations (schema.org JSON-LD: flights, hotels, events, restaurants) and bills with a due date ("due on December 3", "due by Dec 3", an ISO date) become a banner in the reader with Add to calendar or Add task, and a tag in the list; Today's "Email that needs you" lists them with the mail that asks a question. `invite_reply` writes the iTIP answer.
Verified: Rust test (invite, flight, bill, nothing); e2e (a flight added to the calendar).
Not verified: answering invitations by email, reschedule replies, matching events and automatic replies (next).

## Result (2026-11-25) — answering invitations and automatic replies
- Invitations: Accept, Maybe and Decline send the iTIP answer (METHOD:REPLY, `reply.ics`) to the organizer from the mailbox that got it; Accept and Maybe add the event, remembering the invitation's UID. An invitation already on the calendar shows "On your calendar" with Show; an updated invitation whose time moved shows "This invitation changed" with Update the event (reschedule replies).
- Automatic replies (Settings › Mail): on or off, dates, message; a coming trip (an all-day travel event) offers its dates. Gmail uses the vacation responder and Outlook the scheduled automatic replies on their servers; for IMAP mailboxes TimeStack answers a person's first email in the period while it runs.
Verified: e2e (accept, then "On your calendar" and Show; automatic replies with the trip's dates kept after a reload).
Not verified: the organizer receiving the answer; the Gmail and Outlook automatic-reply calls against real servers.
