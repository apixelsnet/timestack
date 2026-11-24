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
