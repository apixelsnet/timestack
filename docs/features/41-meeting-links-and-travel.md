# 41 — Meeting links and travel time

## Scope
- An online meeting link on an event: pasted, made by the calendar (Google Meet on a Google calendar, Teams on a Microsoft one), or a Jitsi Meet link made on this PC.
- Join on the event, on Today's next event and on the reminder.
- Travel time before an event: shown in the day and week views, counted as busy, and the reminder says when to leave.
- Time between events, kept free when TimeStack looks for free time.

## Done when
An event with a link shows Join for that service, a Meet or Teams link is made when the event is saved there, and travel time moves the reminder and the free time.

## Result (2026-11-28)
Code: `crates/timestack-core/src/meeting.rs` (call hosts, `find`, `checked`, `service`, `notes_with_link`, `split_notes`); `meeting`, `meeting_new` (`MeetingKind`), `travel`, `join_link` and `travel_minutes` on `Item` (`crates/timestack-core/src/item.rs`); leaving in `due` and `leave_words` (`crates/timestack-core/src/reminders.rs`); copies without them (`crates/timestack-core/src/mirror.rs`); Google `hangoutLink`, `conferenceData` and `conferenceDataVersion=1` (`crates/timestack-calendar/src/google.rs`); Graph `onlineMeeting`, `isOnlineMeeting` and `teamsForBusiness` (`crates/timestack-calendar/src/graph.rs`); `URL` and the call properties of Google and Teams in .ics (`crates/timestack-calendar/src/ics.rs`, `map.rs`); travel kept through a sync (`replace_calendar_items`); `save_item` checks (`crates/timestack/src/commands/mod.rs`); the toast's Join and Leave words (`crates/timestack/src/reminders.rs`); free time with travel in `ai_assist.rs`; `ui/src/lib/mailtools.ts` (`jitsiLink`, `joinLink`, `joinLabel`), `busySpans` in `ui/src/lib/state.svelte.ts`, `ui/src/components/EventEditor.svelte`, `ui/src/views/Calendar.svelte`, `ui/src/views/Today.svelte`, Settings › Calendar › Travel time and Time between events.
- **Online meeting** in the event editor: paste any https link, or Add a link › Google Meet (Google calendars), Microsoft Teams (Microsoft calendars), Jitsi Meet (any calendar: `https://meet.jit.si/TimeStack-` and 16 random letters, made on this PC, no account), or Remove the link. A link that is not one https address is refused.
- Google and Outlook make the Meet or Teams link when the event reaches them, and it comes back with the event. Another link goes to them as a last "Join: <link>" line of the notes, so the people invited get it; that line comes back as the event's link. CalDAV and .ics carry it as `URL`.
- **Join** (Join Zoom, Join Teams, Join Google Meet, Join Webex, Join Jitsi Meet, or Join) opens the link in the browser: the event's own link, else the first call link in its place or notes. A call link is recognized by its host (Teams, Zoom, Google Meet, Webex, Jitsi, Whereby, GoTo, Chime, BlueJeans and their subdomains); a host in the path or a user name in the link does not count.
- **Travel time** (None, or 5 minutes to 2 hours before) in the editor for timed events; Settings › Calendar › Travel time sets what a new event with a place starts with (None at first). The day and week views show a dashed block before the event; the details say "leave at"; Today's next event too. The reminder counts down to leaving: "Leave in 10 minutes". Travel time is kept on this PC: syncing does not remove it, and copies to other calendars and busy holds leave it out.
- **Time between events** (Settings › Calendar; None at first, up to 30 minutes) is kept free after each event when finding free time: Today's free time, free blocks in the calendar, habits, free times in replies, Plan my day.
- Busy holds copy no meeting link.

Verified: Rust tests (`meeting.rs`: hosts, user info refused, notes line; `reminders.rs`: leave time; `ics.rs`: URL round trip); browser e2e (`ui/e2e/contacts-tools.spec.ts`): a javascript: link refused, Jitsi link made, Join Jitsi Meet in the details and on Today, leave at 10:30, Join Zoom from a link in the place, the travel block in the week.
Release exe (`ui/e2e-app/run.mjs`): Save keeps no javascript: meeting link, caps travel time at 600 minutes, and keeps an https link.
Not verified: Meet and Teams links made by Google and Microsoft (no test accounts here), and the toast's Join button on Windows.

## Result (2026-12-11) — links as invitations carry them
Code: `find`, `unwrapped`, `percent_decoded` and `HOSTS` in `crates/timestack-core/src/meeting.rs`.
- A call link wrapped by Outlook's Safe Links (`…safelinks.protection.outlook.com/?url=…`) or Google's redirect (`www.google.com/url?q=…`) is unwrapped, so Join opens the call itself. A redirect to a host that is not a call host is not a call.
- A call link written without `https://` (`meet.google.com/abc-defg-hij`) is found and gets it.
- Teams' newer hosts count: `teams.cloud.microsoft` and `teams.microsoft.us` (government).

Verified: Rust test `invitations_as_services_write_them`, on the text of a Teams invitation from Outlook (the link in angle brackets), the new `teams.microsoft.com/meet/` links, Safe Links around a Teams link, Google Calendar's description with its redirect, and a Zoom invitation with its password.
Not verified: links made by Google and Microsoft accounts (no test accounts here).
