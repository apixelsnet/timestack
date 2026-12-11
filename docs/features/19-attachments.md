# 19 — Attachments

Phase 2.

## Scope
- Every file from email in one searchable library with previews.

## Notes
- Downloads only what was opened, or everything, per Settings › Storage.

## Done when
Files list, filter by type, and open from the library.

## Result (2026-11-25) — attachments
Attachments lists every file of the mail in the space (not Trash or Spam) with its type, size, sender and subject. Opening one writes it to `%LOCALAPPDATA%\TimeStack\attachments\<message>\` (a safe file name) and opens it with its app; files of mail older than the offline period are not kept. Verified: Rust test (attachment bytes); e2e (the list). Not verified: previews inside TimeStack (it opens the file's own app).

## Result (2026-11-27) — attachments that run code
Code: `mail_attachment` and `runs_code` in `crates/timestack/src/commands/mailbox.rs`.
- Every saved attachment gets a `Zone.Identifier` stream (zone 3, the internet), as a browser writes, so SmartScreen and Office's Protected View check it.
- A file whose type runs code (exe, com, scr, pif, bat, cmd, ps1, vbs, js, wsf, hta, msi, msix, appx, lnk, url, reg, cpl, inf, scf, jar, chm, iso, img, vhd, xll, dll and others) is shown in its folder and never opened by the click; the message says it can run programs and to open it only if the sender is trusted.

Verified: Rust test `programs_in_attachments_are_not_opened` (double extensions, upper case, trailing dots and spaces); the remote build.
Not verified: SmartScreen with a real program attachment on this PC.
