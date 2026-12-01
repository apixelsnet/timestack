# 07 — Today

Phase 1.

## Scope
- The home screen: progress ring, up next, focus timer card, the day timeline with stacks and free time, tasks, habits, email that needs you, countdowns, week balance, wins.

## Notes
- Wins and streaks; never a guilt counter. Muted email is left out.

## Done when
Today renders from the database alone and updates as items change.

## Result (2026-11-25) — first build
Code: `ui/src/views/Today.svelte`, `ui/src/components/Ring.svelte`, `freeToday` and `planTask` in `ui/src/lib/state.svelte.ts`.
- Hero with the day, items left, free time and all-day items; progress ring (events ended and tasks done of the day's total).
- Up next; focus timer card; Your day: timeline with the now line, free gaps from now (or 8:00) to 22:00 of at least 45 minutes, a "Plan …" button that puts a task with an estimate into the gap, stacks of overlapping items that open and close.
- Countdowns, tasks for today (tick to finish), habits, Email that needs you (empty until mail exists), This week (goals per space, or planned and done so far), wins (tasks done, focus time, focus streak, events behind you).

Verified in Chromium with sample data: every card renders; quick-added items appear; planning a task moves it into the gap. In the exe: Today renders from an empty database.
Not verified: "Email that needs you" with real mail (14).

## Result (2026-11-25) — This week without goals
Code: `ui/src/views/Today.svelte`. This week shows planned and done so far per space only; the Goals view and its rings are gone with the weekly goal (`balTab` is no longer a setting). With nothing planned it says "Nothing planned this week yet."
Verified: e2e on the sample; the card in Chromium.

## Result (2026-11-26) — close the day
Code: `ui/src/views/Today.svelte`. From the time set in Settings › Progress (18:00 at first), a Close the day card leads the page: tasks done, focus time, habits logged and events behind you, Move to tomorrow for open tasks, and Done for today. The ring pulses once when everything is done. Details in [37-progress.md](37-progress.md).
Verified: e2e at 23:30 on the sample.

## Result (2026-12-01) — email that still needs you
Code: `crates/timestack/src/needs.rs` (`mail_needs`), `Store::answered`, `one_time_code` and `asks` in `crates/timestack-mail/src/stacks.rs`; `markRead` in `ui/src/views/Today.svelte`, `openMail` in `ui/src/lib/state.svelte.ts`.
- Seen: an expired one-time code stayed on the card, also after **Read**. The card never looked at whether an email was read, nothing took the mark that it needs a reply away, and any question mark set it. With a search left on in Mail that did not find the email, **Read** did not show it.
- The card now shows unread email only, up to three of the newest 200: a question without an answer from you after it, or something for the calendar that is not over. A bill stays after its day, as it can still be unpaid. One-time codes, and links to sign in or to confirm an address, are left out, also those already in the mailbox.
- Decided: the subject decides when only a code has it ("Your verification code"). When people write it too ("Login code"), the text decides. A reply, a forward or a question in the subject is not a code. Such email stays in Mail and in its notifications.
- A question mark in a link no longer counts as a question. This is for new email; what older email was marked with is kept.
- **Read** is now **Open**. **Mark as read** takes an email off the card at once, with Undo.

Verified: Rust tests (`needs.rs`, `stacks.rs`, with the subject that was seen); e2e (`ui/e2e/mail.spec.ts`; its test of an email hidden by a search fails without the change). The exe (`e2e:app` with GreenMail): a question is listed, a one-time code and a link with a question mark are not, and the question goes once it is opened.
Not verified: real mailboxes; codes in other languages than English are not found.
