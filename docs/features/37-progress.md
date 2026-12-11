# 37 — Progress

## Scope
- Show how far you have come, only ever against your own past: records, milestones, a mosaic of what got done, streaks that forgive a missed day, closing the day, short messages when something is done, and a pixel companion.
- Every part can be turned off (Settings › Progress), each on its own or all at once.

## Notes
- Wins and streaks, never a guilt counter: nothing is lost, nothing nags, nothing is compared with anyone else.
- Everything is worked out from history already kept (focus sessions, done tasks, habits); only the milestones already announced are stored.

## Done when
Focus sessions are kept in the database, and records, milestones and the mosaic match the sessions, tasks and habits they come from.

## Result (2026-11-26)
Code: `FocusSession` and `DoneTask` in `crates/timestack-core/src/progress.rs`; `focus_sessions`, `put_focus` and `done_tasks` in `crates/timestack-store/src/lib.rs` (records of kind `focus`, with change-log rows) and focus sessions in backups (`backup.rs`); commands `save_focus` and `done_tasks` and `focus` in `bootstrap` (`crates/timestack/src/commands/mod.rs`); `ui/src/lib/progress.ts` (pure: streaks, records, milestones, tiles); the progress part of `ui/src/lib/state.svelte.ts`; Today's Close the day card and ring pulse (`ui/src/views/Today.svelte`); Mosaic, Records and Milestones on Insights (`ui/src/views/Insights.svelte`); Settings › Progress (`ui/src/views/Settings.svelte`).
- **Focus sessions in the database**: each run of the focus timer is one record (day, start, minutes, what it was for, space, ran to the end). The space is the task's when the timer ran for a task, else the space showing. Minutes that earlier versions kept in the window's storage move into the database once, as one session per day (at most 24 hours each), and are then removed from the window's storage; if that fails, starting goes on and they stay for the next start. Backups include focus sessions; older backups restore without them.
- **Rest days** (Settings › Progress › Rest days: none, 1, 2 or 3 a month; 2 at first): a missed day keeps a daily streak (focus, every-day habits) going without adding to it; with any rest days, a weekly habit may miss one week in four. Today not done yet never ends a streak. Habits show their best streak beside the current one once the best is longer.
- **Records**: most focus in a day and in a week, longest focus session, longest focus streak, most tasks done in a day and in a week, and each habit's longest streak, with the day or week each was set. A new record (never the first one) adds "New record: …" to the message of the action that set it.
- **Milestones**: focus hours (1 to 1,000), full focus sessions (1 to 500), focus streak (3 to 100 days), tasks done (1 to 1,000), weekly habit streak (4 to 52 weeks) and every-day habit streak (7 to 365 days). Each shows the day it was earned, worked out from history, and the next one shows how far along it is. A newly earned one adds "Milestone: …" to the message; the first time progress is read, milestones already earned are marked as seen without a message.
- **Mosaic** (Insights): a tile for every started 25 minutes of focus, every task done and every habit logged, in its space's color: stacked per day for the week shown, and 26 weeks of days, each in the color of the space with the most tiles. A task counts on its own day.
- **Close the day** (Today, from 18:00 at first; Never, or 16:00 to 22:00): tasks done, focus time, habits logged and events behind you today; Move to tomorrow moves today's open tasks; Done for today puts the card away until tomorrow.
- **Celebrations**: "Everything for today is done." once a day when the ring fills (with a pulse of the ring, none with Reduce motion), "<habit>: done for this week." when a weekly habit reaches its count, and "Inbox empty." after archiving or deleting the last email of the inbox.
- Turning off Progress features hides all of the above and makes streaks strict again.

Verified: Rust tests for the session record (`progress.rs`) and the store (oldest first, change-log row, only checked-off tasks with their day and space; `crates/timestack-store/src/tests.rs`); browser e2e (`ui/e2e/progress.spec.ts`, 7 tests): streaks with and without rest days, records, milestones and tiles from hand-made history, Insights with the sample's ten weeks of history and the switch hiding it, a focus session kept after a reload, the old window minutes moved once, closing the day at 23:30 (move to tomorrow, stays closed after a reload), the ring message after the last task, and Never. The whole browser suite passes. Screenshots of Today, Insights and Settings › Progress checked in light and dark.
Not verified: the release exe with real history, and a backup made before this version restored into it.

## Result (2026-11-27) — companion
Code: `ui/src/lib/companion.ts` (pure: the four sprites, their poses and frames), `ui/src/components/Companion.svelte`, `cheer`, `companionKind`, `companionPose`, `companionStage` and `companionColor` in `ui/src/lib/progress-state.svelte.ts`, the hero of `ui/src/views/Today.svelte`, the title bar in `ui/src/App.svelte`, Settings › Progress › Companion.
- Pick one in Settings › Progress › Companion: Off (at first), Tick (a calico cat), Sprout (a flower), Bit (a blob) or Hoot (an owl); Show it: On Today, or On Today and beside the focus timer. Hidden when Progress features is off.
- Pixel art on a 24 × 22 grid, one box-shadow per pixel, drawn at whole-pixel sizes (5× on Today, 2× in Settings, 1× in the title bar); a frame every 120 ms, paused while the window is hidden, and still with Reduce motion.
- Poses: celebrates for 4 seconds when a focus session runs to the end, the ring fills, a milestone or record is set, a weekly habit is met or the inbox is emptied; focuses (with an hourglass) while the focus timer runs; naps (with a z) after the day is closed or until something is done today; otherwise idles (blinks, sways, swishes, bounces).
- Sprout grows with all focus time: seed, shoot (1 h), leaves (10 h), bud (25 h), bloom (50 h). Bit takes the color of the space showing, or the accent in All.
- The sprites were drawn from the user's reference pictures as style guides, not copied.
Verified: e2e unit test (every frame of every kind and pose inside the grid with one color per pixel, Sprout's stages); e2e (each companion picked in Settings, on Today idle, focus while the timer runs and in the title bar, idle after Stop, gone with Progress features off); screenshots of all four on Today in light and dark, the title bar and Settings › Progress.
Not verified: the release exe.
