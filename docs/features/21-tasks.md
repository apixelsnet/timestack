# 21 — Tasks

Phase 3.

## Scope
- Tasks with dates and estimates; plan into free time; import from Google Tasks, Microsoft To Do, Todoist.

## Done when
A task plans into a free gap and checks off from Today.

## Result (2026-11-25) — first build
Code: tasks are items of kind `task` (`crates/timestack-core/src/item.rs`); `open_tasks` command; Today's task list and "Plan" into free gaps.


## Result (2026-11-25) — imports
Code: `crates/timestack-calendar/src/tasks.rs` (Google Tasks, Microsoft To Do through Graph, Todoist API v1), command `import_tasks` in `crates/timestack/src/commands.rs`, Settings › Accounts › Import tasks (`ui/src/views/Settings.svelte`).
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
