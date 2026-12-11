# 23 — Habits

Phase 3.

## Scope
- Repeating goals such as "gym 3 times a week" placed into free time, logged in one click, kept as streaks.

## Done when
A habit plans itself into the week and its streak counts.

## Result (2026-11-25) — first build
Code: `Habit` in `crates/timestack-core/src/item.rs` (weekly count, streak, tests), `put_habit` in the store, habit dialog in `ui/src/components/Dialogs.svelte`, Today's habits card, `planHabit` and `nextSlot` in `state.svelte.ts`.
- Times a week (or every day), minutes, space; tick to log today; dots for the week; streaks in weeks (days for daily habits); Plan puts it into the next free slot this week.

Verified: core test for weeks and streaks; in Chromium the card and dialog.

## Result (2026-11-26) — rest days and best streaks
Code: `habitStreak` in `ui/src/lib/progress.ts`, `habitStreaks` in `progress-state.svelte.ts`, Today's habits card. Streaks keep going over rest days (Settings › Progress), and the card shows the best streak once it is longer than the current one. Details in [37-progress.md](37-progress.md).
Verified: e2e unit tests for daily and weekly streaks with and without rest.

## Result (2026-11-30) — better times, and Edit on every habit
Code: `ui/src/lib/habits.ts` (`habitTimes`, `ahead`, `needIn`, `isSession`); `ui/src/components/HabitPlan.svelte`; `habitItems`, `habitIn` and `addSessions` in `ui/src/lib/progress-state.svelte.ts`; the habits card in `ui/src/views/Today.svelte`; **Best time** in `ui/src/components/Dialogs.svelte`; `DayPart`, `Habit::part` and `Item::habit` in `crates/timestack-core/src/item.rs`; the AI request in doc 31.
- Reported by the owner: a habit 3 times a week had no way to edit it, and pressing **Plan** 3 times put 3 sessions one after another on the next day.
- Causes: only every-day habits had **Edit**. `nextSlot` took the first free gap from 8:00 to 21:00, from today on. It did not know of sessions planned before, so the next one went right after the last, and it did not look at the hours of the space.
- **Edit** is on every habit. **Best time** is any time (7:00 to 22:00), morning (6:00 to 12:00), afternoon (12:00 to 18:00) or evening (18:00 to 23:00). An older record, or a value from a newer version, is any time.
- **Plan** opens a dialog with times for every session left this week. When none is left, or no time is free, it looks at next week, then says so. A habit that has its sessions for this week shows **Planned**, which opens the same dialog. Every-day habits still have no **Plan**.
- What counts: days it was done, and days with a session still to come, each day once. A session that passed and was not ticked is to plan again. Sessions now keep their habit (`habit`), so they count after it is renamed. An event without one counts when it has the habit's name and space, such as those **Plan** added before, or your own repeating event.
- Times are on the half hour and free (with travel and the time kept after events), today's at least 30 minutes ahead. A day with an all-day travel event, or with a session, is left out. First come times in the hours of the space; when none fits, the habit's time of day alone; when still none, and it has one set, 7:00 to 22:00.
- The score of a time prefers: the usual start (the median of up to 10 sessions done in the last eight weeks, from two on), else 18:30 (10:00 on weekends; 8:00 for morning, 15:00 for afternoon); weekdays it was done on; less on the calendar that day; and 30 minutes free before and after it. The best time of each day is then tried in every combination of days (at most 35), adding for how far each is from the other sessions, up to 7 days divided by the times a week.
- Nothing is added before **Add**. Each time can be changed or left out. One that has passed, or ends after midnight, cannot be added; one on a day with a session, or at a time that is taken, says so and can. What is planned is listed with **Remove** (with Undo), except repeating and synced events, which are changed in Calendar. The dialog says when a day has more than one. If some cannot be added, it says how many. Undo takes back all that were added.
- AI (doc 31) chooses only among the free times. The ones above show meanwhile, and stay when AI is off or cannot be used. Once you change something, its answer is not used.

Verified: e2e (`ui/e2e/habits.spec.ts`, 8 tests). On its own: days apart, 3 sessions stacked on one day count once, and planning again and again gives one a day, then none; other habits' and missed sessions do not count; hours, times of day, travel, full days, next week, the usual time, light days. On the sample: one a day, Cancel adds nothing, leaving one out, Undo, then this week, next week only up to the trip to Tokyo, then **Planned**; changed, passed and taken times; Remove; Edit, Best time, and sessions after a rename; AI. Rust test `older_habits_and_events_load_and_the_new_fields_are_kept`; the remote build (197 Rust tests). `e2e:app` on the release exe (98 pass): a habit keeps its time of day, and a session its habit. Of all 160 e2e tests, 159 passed. The other, `status.spec.ts` (Check connection), missed a message that shows briefly; in 75 runs each, it failed 3 times on `main` and once with this change. Screenshots in light: the card, and the dialog with 3 sessions on one day.
Not verified: the owner's habit and calendar; adding that fails partway; repeating and synced sessions; with a screen reader; dark and black.

## Result (2026-12-01) — the new design
Code: `ui/src/components/Dialogs.svelte`. Habits and countdowns have their labels above their fields, and **Create habit**, **Create countdown** or **Save changes**.

Verified: e2e (`ui/e2e/habits.spec.ts`, `today.spec.ts`).

## Result (2026-12-04) — asked when a session ends, and yesterday
Code: `toAsk` in `ui/src/lib/habits.ts`; `logHabit` (now with a day), `tickSessions`, `skipAsk` and `toggleDone` in `ui/src/lib/progress-state.svelte.ts`, `ui/src/lib/state.svelte.ts`; the habits card in `ui/src/views/Today.svelte`; `check_ins` and `check_in_key` in `crates/timestack-core/src/reminders.rs`; `ask_check_in` and `log_habit` in `crates/timestack/src/reminders.rs`; `habit/` links in `handle_uri` (`crates/timestack/src/app.rs`).
- Reported by the owner: the tick of a habit is easy to forget.
- Under a habit, Today asks about a session of today that has ended: "Your 15:00 session has ended. Did you do it?", with **Done** and **Not today**. When today is logged, or has no session that ended, it asks about yesterday: "Yesterday's 18:00 session is not logged." (or "Yesterday is not logged." for an every-day habit without a session), with **Log yesterday** (Undo) and **Skip**. Nothing is asked about yesterday for a habit with nothing logged before it, such as a new one. Skipped days are kept in the window's storage, the last 50.
- When a session ends, a notification asks "Did you do it?" with **Done**, which logs the habit for that day without opening the window. One a habit, up to 2 hours after the end (for a PC that slept), once a session, not in Do not disturb hours, and only with reminders on. Its sound is the reminders' sound.
- Logging a habit ticks that day's sessions of it on the calendar, and ticking or unticking a session logs or takes back the habit for its day.
- The tick box is 22 px and says what it does when pointed at.

Verified: `npm run check`; e2e (`ui/e2e/habits.spec.ts`: what is asked when, on its own; Done logs the habit and ticks the session, Log yesterday and its Undo, Skip kept after a reload); Rust test `a_session_that_ended_is_asked_about_once`.
Not verified: the notification and its **Done** button in the exe on this PC; ticking a session in the calendar of the exe; a session in a CalDAV calendar; with a screen reader; dark and black.
