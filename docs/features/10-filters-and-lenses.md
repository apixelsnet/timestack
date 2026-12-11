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

## Result (2026-12-07) — search words and saved searches in Mail
Code: `crates/timestack-core/src/mailsearch.rs` (the words), `search_words` and `MailQuery::{named, space_accounts}` in `crates/timestack-store/src/mail.rs` (the SQL), `scoped` and `mail_unread_count` in `crates/timestack/src/commands/mailbox.rs`, `folders::named` in `crates/timestack/src/folders.rs`; `ui/src/lib/searchwords.ts` (the same rules for chips and the sample), the search box in `ui/src/views/Mail.svelte`, `SearchDialog.svelte`, the Searches section of `MailPane.svelte`, `views/settings/SavedSearches.svelte`, `Palette.svelte`.
- Mail search understands `from:`, `to:` (Cc too), `with:` (from or to, several split by commas: a person's card uses it), `subject:`, `has:file`, `has:link` (a meeting link), `is:unread`, `is:read`, `is:starred`, `is:pinned`, `is:muted`, `in:` (a standard folder, or a folder of your own by name or path), `after:` and `before:` (YYYY-MM-DD, on this PC's clock), `space:` and `stack:`. Values in double quotes stay whole. A word with a value that means nothing is searched as text. `in:` replaces the list's folder; `space:` replaces its mailboxes, and names no email when no space has that name.
- Under the box, a chip for each word understood, with × to take it out, and **Save search** once the search finds email. A word that looks like a search word and is not one is searched as text, and its chip says **Searched as text: …**. While the box is empty and focused, it lists the search words; after `from:`, `to:` or `cc:` it suggests people (the same list as To in a new email), chosen with the arrow keys and Enter or Tab, closed with Esc.
- **Save search** asks for a name, which starts as the chips' words. Saved searches are kept in the settings file, show under **Searches** in the folder pane with their unread emails (counted after the pane shows, up to 999+), and in the command palette. Settings › Mail › **Saved searches** edits, orders and deletes them (Delete has Undo); the pane's ⋯ menu has Edit, Move up, Move down and Delete. A saved search looks in every folder but Spam and Trash (`all`), with what is typed in the box as well.
- No schema change and no new network use: `from:`, `to:` and `subject:` read the stored record with `LIKE` (`%` and `_` are plain text), the rest use columns already there.

Verified: `mailsearch::tests::search_words`, `mail::tests::search_words_narrow_the_list`, `folders::tests::folders_by_name_and_path`; `ui/e2e/mail-search.spec.ts` (words offered, people for from:, chips, in: a folder of your own, Save search, the pane's count, the palette, Settings edit and delete); the full e2e suite on the sample (198) and the remote CI.
Not verified: with a large real mailbox (`from:` and `to:` read each email's record when no text narrows the search); a screen reader.
