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

## Result (2026-12-11) — preview of images and PDFs
Code: `mail_attachment_preview`, `preview_kind` and `attachment_bytes` in `crates/timestack/src/commands/mailbox.rs`; `ui/src/components/AttachmentPreview.svelte` (dialog `preview`); `openAttachment` in `ui/src/views/Mail.svelte`; `.pview` in `ui/src/styles/app.css`; `frame-src … blob:` in `crates/timestack/tauri.conf.json`.
- An attachment named or typed as an image (PNG, JPEG, GIF, WebP, BMP) or a PDF opens in a preview, from the reader or from the Attachments folder: its name, size and place among the email's images and PDFs ("1 of 2"), ‹ and › (or ← and →), **Open in its app**, and ✕ (or Esc). Any other file opens in its app, as before.
- The file is read from the email each time, decrypted for an encrypted email, and never written to disk. The program decides what it is from its first bytes, never from the name or type the sender gave, and refuses anything else and anything over 25 MB ("This file cannot be shown here. Open it in its app."). An image shows as a `data:` picture; a PDF as a `blob:` of type `application/pdf` in the built-in PDF viewer.
- The sample has a boarding pass (`boarding-pass.png`) next to the e-ticket.

Verified: Rust test `previews_are_known_by_their_bytes_not_their_names` (each type, a web page and an SVG refused, an empty file, a 25 MB PDF refused); clippy on Linux and Windows; e2e on the sample (`ui/e2e/attachments.spec.ts`), and a screenshot of the preview.
Not verified: WebView2's PDF viewer in the real app (the sample's browser has none, so the test checks the frame's `blob:` address), and a large real PDF.
