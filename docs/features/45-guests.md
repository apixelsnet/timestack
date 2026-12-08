# 45 — Guests and free/busy

## Scope
- Guests on your own events, with their answers, on calendars whose server sends the invitations and records the answers. TimeStack never sends invitations itself: answers would come back as email it would have to match to events.
- When guests are free, and Find a time.

## Done when
A guest added to a Google event gets Google's invitation, their answer shows after the next sync, and Find a time offers times when everyone who shares free/busy is free.

## Result (2026-12-07)
Code: `Guest`, `Answer`, `Item.guests`, `Item.organizer`, `Calendar.invites` in `crates/timestack-core/src/item.rs`; `attendees`, `guests_body`, `send_updates`, `free_busy` in `crates/timestack-calendar/src/google.rs`; `attendees`, `guests_body`, `schedule` in `graph.rs`; `schedules` (OPTIONS) in `caldav.rs`; ATTENDEE and ORGANIZER in `ics.rs` and `map.rs`; `push`, `without_me`, `guests_changed`, `free_busy` in `crates/timestack/src/providers.rs`; `sends_invitations` and `push_scoped` in `sync.rs`; `guests_allowed` and the `free_busy` command in `commands.rs`; `ui/src/components/GuestsField.svelte`, the Guests rows in `ui/src/views/Calendar.svelte`, Upcoming events in `ui/src/components/PersonMail.svelte`.

Which calendars can have guests:

| Calendar | Invitations | Answers | Free/busy |
|---|---|---|---|
| Google (personal and Workspace) | Google sends them: writes and deletes of events with guests ask for `sendUpdates=all` | `attendees[].responseStatus` | `freeBusy`: people in the same Workspace and people who share their calendar; others "Not shared" |
| Microsoft work or school | Outlook sends them | `attendees[].status` | `getSchedule` |
| Microsoft personal (Outlook.com) | Outlook sends them | as above | Not offered by Microsoft: every guest "Not shared", with "Outlook.com accounts do not show when guests are free." |
| CalDAV whose OPTIONS answer lists `calendar-auto-schedule` (Fastmail; Nextcloud with invitations on) | the server sends them (RFC 6638) | PARTSTAT | "This calendar does not show when guests are free." |
| iCloud | off: other mail apps report invitations with wrong dates and replies that are lost; on only after a test with a real account | | |
| Other CalDAV, calendar links, On this PC | off: "This calendar cannot send invitations. Use a Google, Outlook or Fastmail calendar." | | |

- **Guests** in the event window, for events: type a name or address for the same people as To (Contacts first), Enter, comma or Tab to add; each guest shows **Accepted**, **Declined**, **Maybe** or **No answer yet**, and × removes them. A typed address gets the name Contacts or mail has for it. On a calendar that cannot invite the field is off and says why; guests already there stay, with "Remove the guests or pick another calendar to save.", and saving is refused.
- Saving says who emails them: "Google will email the invitations.", "Outlook will …", or "The calendar's server will …"; with people only taken off, "… will tell the people taken off." Deleting your event with guests has Google send the cancellation (`sendUpdates=all`); Outlook and CalDAV servers send it themselves.
- **Events you were invited to** show "Invited by" and their guests; their guests are not changed here ("This event is … 's; only they can change its guests.").
- Guests are sent only when they were changed, so an event is never sent with fewer guests than its server has. Calendars synced before this version are read again in full once (meta `guests-read:<calendar>`), so their events have their guests first. You are left out of your own guest list, by your address, sign-in name and aliases.
- New events can now be saved to Google and Microsoft calendars from the event window (Calendar), not only to this PC and CalDAV.
- **When guests are free**: under Guests, a row per guest across your active hours of the event's day (the space's hours, or 9 to 5): busy times solid, the event's own time outlined in the accent color, "Not shared" in a dashed row. Asked 300 ms after the guests or the day change, only while the window is open with guests in it, for 7 days, at most 20 guests; only start and end times come back, never titles.
- **Find a time**: the next three times within your active hours, in the next 7 days and not before now, when you (your events here) and every guest who shares free/busy are free; picking one moves the event there and keeps its length. Guests who do not share are named under them.
- **Details** of an event list its guests with their answers; a guest's name opens them in Contacts. A person's card (Contacts and from an email) shows **Upcoming events** with them in the next 60 days (doc 38).
- Copies of events (busy holds, `.ics` export) never carry guests.

Verified: Rust tests (`guests_answers_invitations_and_free_busy` for Google: guests and answers read, you, the organizer and rooms left out, `sendUpdates=all` only when asked, `freeBusy` with one person not shared; `guests_answers_and_free_busy` for Graph; `finds_whether_the_server_sends_invitations` for CalDAV OPTIONS; `guests_round_trip_with_their_answers` for ATTENDEE and ORGANIZER; `guests_are_sent_only_when_changed_and_never_include_you`); e2e on the sample (`ui/e2e/event-guests.spec.ts`: the field off on this PC, suggestions, free/busy rows, Not shared, Find a time, removing a guest, the saved message, an Outlook event's answers in details, and Upcoming events on the person's card).
Not verified: real accounts. Before release, a test with the owner: a Google account, an Outlook.com account and, where there is one, Fastmail and iCloud accounts, each inviting another of the owner's own addresses. A provider that fails stays off and is listed here.
