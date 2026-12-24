# 21 — Tasks

Phase 3.

## Scope
- Tasks with dates and estimates; plan into free time; import from Google Tasks, Microsoft To Do, Todoist.

## Done when
A task plans into a free gap and checks off from Today.

## Result (2026-11-25) — first build
Code: tasks are items of kind `task` (`crates/timestack-core/src/item.rs`); `open_tasks` command; Today's task list and "Plan" into free gaps.


## Result (2026-11-25) — imports
Code: `crates/timestack-calendar/src/tasks.rs` (Google Tasks, Microsoft To Do through Graph, Todoist API v1), command `import_tasks` in `crates/timestack/src/commands/data.rs`, Settings › Accounts › Import tasks (`ui/src/views/Settings.svelte`).
- Open tasks (not completed) come in once as TimeStack tasks in the chosen space: title, notes, due day (today when none), and Todoist durations as estimates. Each keeps an ID made from its source, so importing again adds only new ones.
- Decided: one-way and one-time, as the plan says "import"; nothing is changed at the provider. Google and Microsoft use the account's sign-in (new read-only scopes `tasks.readonly` and `Tasks.Read`, so accounts added earlier sign in again); the Todoist API token is pasted, used once and not kept.
Verified: Rust test with a mock server (two pages each from Google and Todoist, completed and empty tasks skipped, To Do fields, a refused token); e2e (a wrong Todoist token, import, importing again skips, the task checks off from Today; Google Tasks through the account); the release exe imports one task each from mock Google Tasks, To Do and Todoist into the database.
Not verified: real Google Tasks, To Do and Todoist accounts.

## Result (2026-12-01) — imports in a window
Code: `ui/src/views/settings/ImportTasksDialog.svelte`; the row in `ui/src/views/Settings.svelte`.
- Settings › Accounts has one row, **Import tasks**, which opens a window: where from, the Todoist API token (only for Todoist) and the space. Errors show in the window. The token is cleared after every try, also one that failed.

Verified: e2e (`ui/e2e/tasks-import.spec.ts`: a refused token, an import, the same import again, Google Tasks).
Verified in the release exe: `e2e:app` (94 pass, none failed; on this PC, the backup, app lock and AI key checks are skipped) imports from mock Google Tasks, To Do and Todoist through the window.
Not verified: real accounts.

## Result (2026-12-04) — tasks kept in step
Code: `crates/timestack/src/task_sync.rs` (`push`, `push_delete`, `pull`, `start`, `stop`, `accounts`); `update`, `delete`, `Change`, `Imported.list_id` and `id` in `crates/timestack-calendar/src/tasks.rs`; `Item.task_link` (`TaskLink`) in `crates/timestack-core/src/item.rs`; `sync::push`, `push_delete` and `sync_account` in `crates/timestack/src/sync.rs`; commands `import_tasks`, `task_sync_accounts`, `stop_task_sync`; scopes in `crates/timestack-calendar/src/oauth.rs`; `ui/src/views/settings/ImportTasksDialog.svelte`, the account menu in `ui/src/views/Settings.svelte`.
- Decided, changing the 2026-11-25 decision: tasks imported from a Google or Microsoft account stay in step both ways from then on. Each task keeps where it is there (account, list, ID). A change here (title, notes, day, done) is sent there with a PATCH, a deletion with a DELETE; a task already gone there counts as done. Each sync of the account then reads its open tasks: new ones come into the space chosen at the import, ones changed there since last seen (`task-seen:<item>`) are changed here, and linked tasks no longer open there (completed or deleted) are checked off here.
- The day here is sent as the due day there, also for a task that had none (it came in on the day of the import).
- **Stop syncing tasks** in the account's "…" menu ends it (`tasks:<account>` removed, links of open tasks cleared); the tasks stay. Importing again starts it again.
- The scopes are now `tasks` (Google) and `Tasks.ReadWrite` (Microsoft): accounts added earlier sign in again. Until they do, their syncs log that tasks were not synced and calendars and mail go on; a change to a task fails with "The account needs to be signed in again to change its tasks."
- Todoist stays one-time: its token is not kept.

Verified: Rust test with a mock server (`sends_changes_and_deletions_to_google_and_microsoft`: paths for both, an encoded list ID, a refused token, Todoist refused); e2e (`ui/e2e/tasks-import.spec.ts`: Google Tasks stay in step until **Stop syncing tasks**, the tasks staying); the real-app mock takes task changes.
Not verified: real Google Tasks and To Do accounts; a change there arriving here in the running app.

## Result (2026-12-04) — signing in again, for accounts added earlier
Code: `needs_sign_in`, `granted`, `wait`, `flush` and the `task-grant:`, `task-refused:`, `task-pending:` keys in `crates/timestack/src/task_sync.rs`; `sign_in_again`, `authorize`, `keep`, `note_grant` in `crates/timestack/src/providers.rs`; `Tokens.scope`, `grants`, `can_change_tasks`, `Provider.tasks_scope` in `crates/timestack-calendar/src/oauth.rs`; `Store::meta_prefixed`; command `sign_in_again` and `AccountView.renew` in `crates/timestack/src/commands/accounts.rs`; `signInAgain`, `tasksOf` in `ui/src/lib/state.svelte.ts`, `accountTone` and `attention` in `ui/src/lib/health.ts`, the account row and menu in `ui/src/views/Settings.svelte`, the question in the tasks card of `ui/src/views/Today.svelte`.
- Accounts added before 1.2 were granted `tasks.readonly` or `Tasks.Read`. Nothing about them is stored differently: each token (sign-in and every refresh) says which scopes it carries, and TimeStack keeps whether they allow changing tasks (`task-grant:<account>`, `write` or `read`). A provider that refuses a change (401 or 403) marks the account too (`task-refused:<account>`). Both are of this PC only and not synced to other PCs, as the sign-in itself.
- Such an account, while its tasks are kept in step, still brings in its tasks. A change made here is not sent: it waits (`task-pending:<item>`, with the task's link, and whether it was deleted), and a task waiting there is not changed or checked off by what comes in. A change that fails for another reason waits the same way and the person is told it is tried again at the next sync.
- The account says **Sign in again** (status mark and a line with the button in Settings › Accounts), the Settings rail and section are marked ("1 account needs to be signed in again"), and the tasks card on Today asks, with **Sign in again** and **Not now** (asks again the next day).
- **Sign in again**, also in the "…" menu of every Google and Microsoft account, signs in through the browser with the account's address as a hint and keeps the same account: the new refresh token replaces the old one, and its calendars, email and sync positions stay. Signing in as another address is refused. When the provider's page left out the task permission (Google lets people untick it), TimeStack says so. The sync that follows sends what waited, then reads what changed there.
- Unknown until the first token of this version: no question is asked before then.

Verified: Rust tests (`tells_whether_tasks_can_be_changed`: Google read-only and renewed, Microsoft with its address and in lower case, `Tasks.ReadWrite.Shared` not taken for it; `an_account_signs_in_again_only_when_its_kept_tasks_cannot_change`; `a_waiting_change_keeps_its_link_and_reads_as_before`; `meta_by_prefix_lists_only_those_keys`); e2e (`ui/e2e/tasks-import.spec.ts`: an account that may only read its tasks is asked on Today and in Settings, **Not now**, **Sign in again** from the menu keeps the one account and the question goes).
Not verified: real Google and Microsoft sign-ins of an account added before 1.2; a waiting change reaching Google Tasks or To Do after signing in again.

## Result (2026-12-24) — overdue tasks on Today
Code: `ui/src/views/Today.svelte`; `loadOpenTasks`, `overdueTasks`, `moveToToday` in `ui/src/lib/state.svelte.ts`.
- Seen: a task not done on its day was gone from Today, and only Insights still listed it. **Overdue** now stands above today's tasks, newest first: three, and **Show all**. Each has **Move to today**, and with more than one there is **Move all to today**. Moving and checking off can be undone.
- A time that has already passed today is dropped when the task moves, as it could not be kept.
- The open tasks of any date come from `open_tasks`, after the page is drawn; the page does not wait for them.

Verified: `ui/e2e/everyday-fixes.spec.ts` (a task seven weeks old, one with a time, both ways of moving, Undo).
Not verified: a task of Google Tasks or Microsoft To Do moved this way on a real account; it is the same change as in the event window.

## Result (2026-12-24) — the Tasks page, and one day of a repeating task
Code: `ui/src/views/Tasks.svelte`, `ui/src/lib/tasks.ts`; `Item.done_on` in `crates/timestack-core/src/item.rs`; `put_item`, `expand`, `done_tasks` in `crates/timestack-store/src/lib.rs`.
- **Tasks** in the rail, between Calendar and Mail: every open task of the space shown, in the groups **Overdue**, **Today**, **Tomorrow**, **Next 7 days** and **Later**. A line has its box, title, space, day, time, estimate and how it repeats. The box checks it off, with Undo; the title opens the editor; right-click has the menu of the calendar. **Overdue** has **Move to today** and **Move all to today**.
- **Add a task** reads plain words as quick add does, always as a task.
- **Show done tasks** lists those done in the last 30 days, to open again. They are read when asked for.
- A repeating task is listed once, on its next day that is not done.
- Seen: checking off one day of a repeating task marked every day done, and its reminders stopped. The days done are now kept in `doneOn` of the task (a list of dates; left out when empty). A task marked done as a whole before this version stays so until one of its days is opened again. Progress counts each day.
- **All tasks** on Today opens the page, **Go to Tasks** is in the command palette, and Settings › General › **Open on** offers it.
- No request more at the start: the page uses the open tasks Today already reads after the page is drawn.

Verified: Rust test (`one_time_of_a_repeating_task_is_done_alone`); `ui/e2e/tasks.spec.ts`; screenshots in light and dark at 1440 px and in the smallest window.
Not verified: in the exe; a copy of TimeStack before this version on the same backup, which does not know `doneOn` and shows those days open.
