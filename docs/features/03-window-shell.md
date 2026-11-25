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
Code: `crates/timestack/src/commands.rs` (22 commands), `tauri.conf.json`, `capabilities/default.json`, `ui/` (Svelte 5, Vite 8, TypeScript 6): `src/App.svelte`, `src/lib/state.svelte.ts`, `src/lib/backend/{index,tauri,sample}.ts`, `src/views/*.svelte`, `src/components/*.svelte`.
- Native Windows title bar (snap layouts kept); the app bar below it carries the space switcher, the command palette button and the focus pill. Rail: Today, Calendar, Mail, Add, Settings.
- The window is created hidden and shown by the page's `ready` command after the first paint (3 s fallback), so there is no white flash.
- Settings are one JSON object in `meta`; Rust reads `autostart`, `startMode`, `onClose`, `keepReady`, `evLen` (`AgentSettings`). Saves are debounced 250 ms.
- Settings pages: General, Appearance, Accessibility, Language and region, Keyboard, Notifications, Spaces, Accounts, Calendar, Mail, AI, Storage, Backup and restore, Import, About, with "Find a setting". Pages for features not built yet say so and keep their choices.
- `npm run dev` serves the window in a browser with the sample backend (made-up spaces, events, tasks, habits, countdowns in localStorage).

Verified: `npm run check` (0 errors, 0 warnings) and build; in Chromium at 1440 x 900 with sample data: Today, Calendar, Settings › Spaces, quick add, command palette, event editor, dark theme. In the release exe on this PC: the window opened on Today in Windows' dark theme from the real database.
Not verified: cold open time (target 500 ms); Keep the window ready; When you close the window: Quit.
