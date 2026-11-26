# 10 — Filters and lenses

Phase 1.

## Scope
- Search, type chips (Events, Tasks, Focus, From email), calendar toggles, saved lenses (From email, Deep work, Travel, Evenings).

## Notes
- Search uses the FTS5 index.

## Done when
Filters combine and lenses save and restore their filters.

## Result (2026-11-25) — first build
Code: `visibility` and `LENSES` in `ui/src/lib/state.svelte.ts`; calendar bar and side pane in `ui/src/views/Calendar.svelte`; `Store::search` (FTS5) used by the command palette.
- Type chips, calendar toggles (saved), lenses (From email, Deep work, Travel, Evenings), search box over loaded items; other spaces as gray busy time.

Verified: store test for prefix search, place search and removal from the index after edits and deletes.

## Result (2026-11-26) — "Show only"
Code: the side pane in `ui/src/views/Calendar.svelte`. The lenses' heading reads **Show only** instead of Lenses, with a help tip saying what each one shows (From email, Deep work, Travel, Evenings at 6 PM or later) and that a second click shows everything; the narrow-window button is named "Calendars and filters". The lenses themselves are unchanged.
Verified: in Chromium on the sample, dark theme; e2e (the lens test passes unchanged).
