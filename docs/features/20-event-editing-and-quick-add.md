# 20 — Event editing and quick add

Phase 3.

## Scope
- Create, edit, drag to move and resize; quick add from any app (Ctrl+Alt+Space); recurrence; conflicts shown.

## Notes
- Quick add understands plain words: "Lunch with Sam fri 12:30 #life 1h".

## Done when
An event made by quick add, moved by dragging and repeated weekly reaches its calendar.

## Result (2026-11-25) — first build
Code: `crates/timestack-core/src/quickadd.rs` (parser and tests), `crates/timestack/src/quick.rs`, `ui/src/lib/quick.ts` (same rules, for the sample backend), `ui/src/components/EventEditor.svelte`.
- Quick add understands weekdays (and "next"), today, tonight, tomorrow, "dec 3" and "3 dec", times (9am, 9:30, 21:15, noon, "at 9"), lengths (1h, 90m, 1h30, "for 45min"), "all day", "task", and #space.
- Editor: title, type, date, all day with a last day, start and end in 15-minute steps, space, icon, estimate for tasks, place, notes; shows overlaps.

Verified: core tests; in Chromium "Coffee with Ana fri 3pm 45m #life" previewed and added on Friday 15:00–15:45 in Life; editor opened from the details pane.
Not verified: recurrence (not built); resizing by dragging (not built); quick add from any app.
