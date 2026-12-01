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
