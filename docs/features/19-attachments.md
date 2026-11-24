# 19 — Attachments

Phase 2.

## Scope
- Every file from email in one searchable library with previews.

## Notes
- Downloads only what was opened, or everything, per Settings › Storage.

## Done when
Files list, filter by type, and open from the library.

## Result (2026-11-25) — attachments
Attachments lists every file of the mail in the space (not Trash, Spam or Screener) with its type, size, sender and subject. Opening one writes it to `%LOCALAPPDATA%\TimeStack\attachments\<message>\` (a safe file name) and opens it with its app; files of mail older than the offline period are not kept. Verified: Rust test (attachment bytes); e2e (the list). Not verified: previews inside TimeStack (it opens the file's own app).
