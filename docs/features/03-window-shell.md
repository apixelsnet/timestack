# 03 — Window shell

Phase 1.

## Scope
- Tauri 2 window drawn by WebView2; Svelte 5 front end embedded in the exe.
- Title bar: navigation (Today, Calendar, Mail, Settings), space switcher, command palette button, focus pill.
- Themes: System, Light, Dark; accent from Windows or a space color; Comfortable and Compact density.
- Settings screen with grouped pages and "Find a setting".
- "Keep window ready": closing hides the window instead of ending it, for instant reopening.

## Notes
- The front end talks to Rust only through typed commands in `crates/timestack-window/src/commands.rs`; `ui/src/lib/backend/` has the Tauri backend and the sample backend used by `npm run dev` and tests.
- Draws from the local database before any network call.

## Done when
The window opens in under 500 ms cold and every page renders from the database.

## Result (2026-11-25) — first build
Code: `crates/timestack/src/commands/` (22 commands), `tauri.conf.json`, `capabilities/default.json`, `ui/` (Svelte 5, Vite 8, TypeScript 6): `src/App.svelte`, `src/lib/state.svelte.ts`, `src/lib/backend/{index,tauri,sample}.ts`, `src/views/*.svelte`, `src/components/*.svelte`.
- Native Windows title bar (snap layouts kept); the app bar below it carries the space switcher, the command palette button and the focus pill. Rail: Today, Calendar, Mail, Add, Settings.
- The window is created hidden and shown by the page's `ready` command after the first paint (3 s fallback), so there is no white flash.
- Settings are one JSON object in `meta`; Rust reads `autostart`, `startMode`, `onClose`, `keepReady`, `evLen` (`AgentSettings`). Saves are debounced 250 ms.
- Settings pages: General, Appearance, Accessibility, Language and time, Keyboard, Notifications, Spaces, Accounts, Calendar, Mail, AI, Storage, Backup and restore, Import, About, with "Find a setting". Pages for features not built yet say so and keep their choices.
- `npm run dev` serves the window in a browser with the sample backend (made-up spaces, events, tasks, habits, countdowns in localStorage).

Verified: `npm run check` (0 errors, 0 warnings) and build; in Chromium at 1440 x 900 with sample data: Today, Calendar, Settings › Spaces, quick add, command palette, event editor, dark theme. In the release exe on this PC: the window opened on Today in Windows' dark theme from the real database.
Not verified: cold open time (target 500 ms); Keep the window ready; When you close the window: Quit.

## Result (2026-11-29) — commands off the window's thread
Code: `off_ui`, `with_state`, `on_ui` in `crates/timestack/src/commands/mod.rs`.
- Tauri runs a command without `async` on the window's thread, and the window stops drawing until it returns. Every command that works on the database, on mail, contacts, keys or backups now runs on a thread of its own, so a slow query or a large email no longer freezes the window. Opening a file or showing it in its folder still runs on the window's thread (`on_ui`). Commands that call the shell, the jump list or the global shortcut (`ready`, `open_link`, `open_url`, `open_data_folder`, `test_reminder`, `save_settings`, `reset_settings`, `export_settings`, `import_settings`) stay as they were.

Verified: the real exe on a large mailbox (see docs/features/16, 2026-11-29): Windows reports the window responding through every mail call; `e2e:app` on the release exe (54 pass, among them the .ics and settings exports shown in their folder and the AI summary of an email); the remote build (clippy on Linux and Windows).
Not verified: a panic in a command still ends the program (release builds stop on a panic), as before.

## Result (2026-11-29) — opening the data in the background
Code: `crates/timestack/src/startup.rs`; `open_data`, `start_services`, `guarded` and the close handling in `crates/timestack/src/app.rs`; `db::open_watched`; `Store::open_watched`, `Upgrade` and `copy_mail` in `crates/timestack-store`; `dataReady` and the `.prep` screen in `ui/src/App.svelte`.
- The database used to open, and its schema be brought up to date, before the tray icon or the window existed: on the first start after the mail table's rebuild (docs/features/16) a large mailbox showed nothing for minutes, and opening TimeStack again started a second copy that found the database busy. Now the tray icon is made first, the window opens at once when a person started TimeStack, and the data opens on a thread of its own (`open-data`).
- The rebuild copies the emails 100 at a time and reports after each batch. The window shows **Getting your mail ready** with a progress bar and "N of M emails", then "Building the indexes for lists and search" while the new table's indexes are made, then **Freeing disk space** during the compaction (both with an indeterminate bar); the tray icon's tooltip says the same with a percentage. Every command but `startup_status` and `ready` is refused with "TimeStack is still opening your data." until the data is ready; then the page goes on as before (lock screen or Today). Syncs, reminders, mail, updates, the shortcut, the jump list and notifications start only then.
- A failure to open (data from a newer version, no key on this PC) shows the same message as before, and TimeStack ends.
- Closing the window while the data is still opening just closes it; TimeStack stays in the tray.
- Off the window's thread now as well: saving and resetting settings, exporting and importing the settings file (the shortcut and start with Windows are still set on it), Lock now, and closing the window (it hides at once; Quit, Keep window ready or ending the web view follow once the settings are read).

Verified: e2e on the sample (`ui/e2e/startup.spec.ts`: the progress, the compaction, then the app; a start with nothing to upgrade opens straight away); Rust tests `the_mail_table_rebuild_copies_in_batches_and_reports_its_progress`, `the_status_reads_as_the_page_expects`.

## Result (2026-11-30) — Settings pages of their own, loaded when opened
Code: `SUBPAGES` in `ui/src/lib/settings-index.ts`; `PAGES`, `sub`, `more` and `back` in `ui/src/views/Settings.svelte`; `ui/src/views/settings/`; `ui/src/components/Lazy.svelte` and `SearchList.svelte`; `zones` in `ui/src/lib/time.ts`.
- Asked for by the owner: long lists filled Settings, and should be apart and load only when needed.
- Nine pages are opened from another page with **Open**, **Show all** or **Show backups**: Senders whose images always show, Rules, Names and signatures, Templates and Encryption (Mail), World clock (Calendar), Calendars and spaces and Copies in other calendars (Accounts), and Restore a backup (Backup and restore). Their rows say how many there are, where that helps. **Back** returns to the row, with the keyboard focus on its button, and the page they belong to stays marked. Find a setting, the command palette and the page kept between starts know them.
- `Lazy` loads a component with `import()` when it is first shown. Settings itself loads this way, and so does each of the nine pages. "Loading…" shows only after 0.4 s. A failed load offers to reload the window. The content policy already allows the app's own files; nothing was loosened.
- Measured with `npm run build`: the JavaScript loaded at the start went from 551 KB to 450 KB (18% less; gzip 180 KB to 153 KB). Settings is 81 KB when it opens, and each page 2 to 13 KB, with 2 KB shared by those with a search. How much faster the window opens was not measured.
- The time zones (418 here) were in two menus of Settings › Calendar, and read whenever Settings opened. They are now read when a menu with them first shows, and each page has one such menu at most. Whether the AI provider has a key is asked only on the AI page.
- `SearchList` shows 50 rows, then 50 more with **Show more**, and says how many it found. A search is for text that contains it, in any case; with * (any characters) or ? (one character) it has to match the whole text. `matches` compares step by step and goes back only to the last *, so a search cannot be slow as one made into a regular expression can. A template being edited, or a backup being restored, stays in the list.
- Found meanwhile: **Change** on World clock (Today) and **Settings** on an encrypted email that could not be opened (Mail) asked for pages that do not exist (`calendar`, `mail`), and showed an empty one. A kept page that this version does not have now opens General.

Verified: e2e on the sample (`ui/e2e/settings-pages.spec.ts`: 122 senders, 9 searches with and without wildcards, text with regular expression characters and a long search with 201 stars, Remove and Undo; Back and the focus; the nine pages each request their code only when opened, and Settings not at the start; the World clock link and an unknown kept page; 60 rules and 60 templates, where removing a found rule removes that one, and a new template stays while it is edited). 10 older tests open the new pages. Of all 152 e2e tests, 151 passed. The other, `startup.spec.ts` (a long upgrade), missed its step of 0.4 s; it fails at times without this change too (5 of 75 runs on `main` before it). Screenshots in black: Mail, Storage, the senders, and calendars. The remote build. `e2e:app` on the release exe (98 pass): Settings loads in the app, under its content policy; copies are started on their page, and Back to Accounts leads to Import tasks there. Its first run stopped because the test did not go back before that; the app was not changed. The backup and app lock checks were skipped on this PC, as before.
Not verified: restoring a backup from its page in the real app; the other pages in it, except copies; the Settings button on an encrypted email (its page has a test); a failed load of a page; with a screen reader; thousands of rows.

## Result (2026-12-01) — a Settings page two levels down, and windows loaded when opened
Code: `mail-signature` in `SUBPAGES`; `top`, `parentName` and `back` in `ui/src/views/Settings.svelte`; `sigId` in `ui/src/lib/state.svelte.ts`; `FORMS` in `ui/src/App.svelte`.
- **Edit signature** is opened from Names and signatures, which is opened from Mail. Back names the page it goes to. The buttons that open pages are now **Manage** and **View backups**, and Senders whose images always show is **Trusted senders**.
- The windows with forms (doc 11) load when they open.

Verified: e2e (Back, the focus, the page marked at the left, and opening at a signature page with nothing to edit).
Not verified: the exe.

## Result (2026-12-04) — speed measured
Code: `ui/screens/speed.spec.ts` (run by `cd ui && npm run screens`; times in `ui/screens-out/speed.json`).
- Over the production build of the window with the sample backend in Chromium, on this PC: first contentful paint 104–124 ms, DOM ready 61–67 ms. That leaves most of the 500 ms cold-open target to the exe's own start (process, WebView2, database).
- The work of a view switch (median of 5, from the click until the new view is laid out, without the wait for the next frame): Today 4.4–4.6 ms, Calendar 5.7–5.9, Mail 3.8–3.9, Insights 7.4–8.0, Settings 1.3–1.7. All within one frame (16 ms).

Verified: two runs of the timing on this PC (numbers above).
Not verified: the cold open of the exe itself (the real-app tests are not run while the PC is in use); a busy month of real data.

## Result (2026-12-07) — keyboard shortcuts and first-visit tips
Asked by the owner (from the comparison with Bulwark): features that are easier to find.
Code: `ui/src/components/Shortcuts.svelte`, `Tip.svelte`; `onKey` and `whatsNew` in `ui/src/App.svelte`; Settings › General › Help in `ui/src/views/Settings.svelte`; settings `showTips`, `tipsSeen`, `mailPaneNarrow` in `ui/src/lib/types.ts`.
- **?** (when not typing) and **Ctrl+/** (anywhere, and again to close) open **Keyboard shortcuts**: groups Everywhere, Mail, New email and Command palette, with the page you are on first (Mail in Mail, New email while writing one). The palette and quick add keys are those set in Settings › Keyboard; **Change shortcuts** opens that page.
- A first-visit tip on Today, Calendar, Mail and Contacts: one line with **×**. A closed tip does not come back; **Settings › General › Help** has **Show tips** (on by default), **Show the tips again** and **Show shortcuts**.
- **Ctrl+Shift+B** in Mail folds the folder pane to icons (see docs/features/11-design.md).
Verified: `npm run check`; e2e on the sample (`ui/e2e/find-features.spec.ts`, `ui/e2e/mail-pane.spec.ts`); the whole suite (208 pass); the full remote build.
Not verified: in the real window (WebView2); a screen reader on the sheet and the tips.

## Result (2026-12-11) — the largest files split by subject

Code: `crates/timestack/src/mail/` (`mod.rs` with what the others share; `sync.rs` IMAP sync; `web.rs` Gmail and Outlook sync; `send.rs` outbox, sending and drafts; `actions.rs` read, star, move, invitations, unsubscribe, automatic replies; `import.rs` files and Thunderbird), `crates/timestack/src/commands/` (`mod.rs` with the shared helpers and the calendar, space and settings commands; `accounts.rs`, `mailbox.rs`, `data.rs`, `assist.rs`, `contacts.rs`), and `ui/src/lib/mail-state.svelte.ts` and `ui/src/lib/progress-state.svelte.ts` beside `ui/src/lib/state.svelte.ts`, which exports them too. A move only: no command, text or behavior changed.

Verified: `npm run check`; the whole e2e suite on the sample (221 pass); Rust tests and clippy on Linux and Windows on the build server.
