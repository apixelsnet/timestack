# 12 — Command palette and keyboard

Phase 1.

## Scope
- Ctrl+K opens the palette over every action, view, space, setting, event, email and task.
- Settings › Keyboard lists every shortcut; each can be recorded anew, with conflict checks; Reset to defaults.

## Notes
- Defaults: palette Ctrl+K, quick add N, global quick add Ctrl+Alt+Space (registered by the agent).

## Done when
Every action reachable from a menu is reachable from the palette.

## Result (2026-11-25) — first build
Code: `ui/src/components/Palette.svelte`, `ui/src/lib/keys.ts`, Settings › Keyboard.
- Ctrl+K: actions (quick add, focus, go to, theme, views, spaces), events and tasks from the database search, settings. Arrow keys and Enter; no match runs quick add with the words.
- Keyboard page records new shortcuts with conflict checks; Reset.

Verified in Chromium: "active hours" found Settings › Spaces and Enter opened it.
Not verified: the global shortcut from any app (Ctrl+Alt+Space): the agent does not register it yet.

## Result (2026-11-25) — quick add from any app
Code: `tauri-plugin-global-shortcut` in `crates/timestack/src/app.rs` (`register_shortcut`), re-registered when Settings › Keyboard › Quick add from any app changes (a shortcut another app holds is reported).
Verified: the release exe, Ctrl+Alt+Space sent through Windows (SendKeys) opened quick add while the calendar was showing.

## Result (2026-12-07) — saved searches
Code: `ui/src/components/Palette.svelte`. Saved searches of Mail (docs/features/10-filters-and-lenses.md) are a **Saved searches** group: three with nothing typed, five that match the name or the search; Enter opens Mail on that search.
Verified: `ui/e2e/mail-search.spec.ts`.

## Result (2026-12-07) — folders, people, emails, shortcuts and recent commands
Code: `ui/src/components/Palette.svelte`.
- With something typed (two characters for people and emails), new groups: **Mail folders** (the inbox, its stacks, the space's lists and folders of your own), **People** (as suggested for addresses), **Emails** (subject search, four, of the space's mailboxes; Enter opens Mail on that search and the email), and **Settings**, which now also matches the page's name, six at most.
- An action shows its shortcut at the right: quick add, **C** for New email in Mail, **?** for Keyboard shortcuts, **0** for all spaces, **Ctrl+Shift+B** for Fold the folder pane. New actions: **New email**, **Keyboard shortcuts**, **What's new**, **Fold the folder pane**.
- The last three actions run lead the list as **Recent** before anything is typed. They are kept on this PC only (`timestack-palette-recent` in the window's storage), five at most.
- Quick add has **Examples**: six (one read with AI, shown only with AI on), each with what it makes; choosing one puts it in the box to change before Enter.
Verified: `npm run check`; e2e on the sample (`ui/e2e/find-features.spec.ts`, `ui/e2e/mail-pane.spec.ts`); the whole suite (208 pass); the full remote build.
Not verified: the email search against a large real mailbox (it is the store's subject search, four results).

## Result (2026-12-24) — words in any order, and typos
Code: `ui/src/lib/match.ts`, `ui/src/components/Palette.svelte`.
- Every word typed has to be there, in any order, without accents or case; what has a word starting that way comes first. Commands are also found by their English name in another language. When no command, saved search, folder or setting matches, words of four letters or more may have one mistake ("calender", "isnights").
- New actions: **Go to Contacts**, **Go to Insights**, **Day view**, **Agenda view**, **Print the calendar**, **Sync now**, and **Lock now** when App lock is on.

Verified: `ui/e2e/everyday-fixes.spec.ts`, `ui/e2e/find-features.spec.ts`, `ui/e2e/quickadd-palette.spec.ts`.

## Result (2026-12-24) — shortcuts of the calendar
Code: `ui/src/components/Shortcuts.svelte`.
- The list of shortcuts has **Calendar**, first when it is opened there, and **Ctrl+Z** and **Shift+F10** under Everywhere.

Verified: `ui/e2e/everyday-use.spec.ts`.
