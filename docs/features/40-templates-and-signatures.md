# 40 — Templates, signatures, header and footer

## Scope
- Templates: saved text put into an email with Templates, with words filled in (first name, name, your name, date, day, subject).
- Signatures with your details: name, pronouns, job title, department, company, phone, mobile, email, website, address, links, a logo or photo, in a layout of your choice.
- A header above your message and a footer below the signature (such as a confidentiality line or a legal notice).
- Which signature each address uses, for new email and for replies; a picker in the email to change it.

## Notes
- Everything is plain text until the email is written: values are escaped, links must be https, mailto or tel, colors are hex, pictures are small data images. A template or signature cannot carry code.
- Signatures, header and footer are left out of what Write with AI and suggestions send.
- Signatures are settings of this PC: not in the settings file export.

## Done when
A new email from an address gets its signature, header and footer, the picker swaps them, a template fills in, and the email sent holds no marks of the app.

## Result (2026-11-28)
Code: `ui/src/lib/mailtools.ts` (`signatureHtml`, `headerHtml`, `footerHtml`, `blocks`, `fillTemplate`, `safeLink`, `safeLogo`, `safeColor`); `profileFor`, `edgesFor` and `newMail` in `ui/src/lib/mail-state.svelte.ts`; Templates, Save this email as a template, the signature picker and the AI exclusion in `ui/src/components/Compose.svelte`; `ui/src/components/MailTemplates.svelte` and `ui/src/components/SigProfiles.svelte` in Settings › Mail; settings `templates`, `sigProfiles`, `sigUse`; `sigProfiles` and `sigUse` in `DEVICE_KEYS` (`crates/timestack-core/src/settings_file.rs`).
- **Templates** (Settings › Mail › Templates, or Templates › Save this email as a template in a new email): name, subject (put in when the email has none) and text. Templates puts the text at the cursor with {first name} and {name} of the first person in To, {my name} (Settings › Mail › Your name, else the signature's name), {date}, {day} and {subject} filled in.
- **Signatures** (Settings › Mail › Signatures, header and footer): any number, each with the details above, up to 8 links, a layout (Simple, Line with a colored rule, Card, or Custom text with {placeholders}), one of the 12 colors, a picture of at most 48 KB sent inside the email, an optional "-- " line, a header and a footer, and whether the signature and the header and footer go into replies and forwards. A live preview shows the result in a sandboxed frame.
- **Which one**: each address of each mailbox chooses a signature for new email and one for replies, None at first (with a single address, the first signature made is chosen for it). The picker beside the formatting buttons swaps the header, signature and footer of the email being written; changing From swaps to that address's own, or removes them when it has none, so details meant for one mailbox never go out from another.
- The plain-text signature per mailbox stays, for addresses without a signature above.
- The email keeps marks on these blocks while it is written so they can be swapped; the marks are removed before it is sent.

Verified: browser e2e (`ui/e2e/contacts-tools.spec.ts`): a template and a signature with header and footer made in Settings, the preview, None until an address is given a signature, the blocks in a new email, the blocks removed when From changes to an address without one and back, the template filled in with the first name, the picker removing and putting back the blocks, and the sent HTML holding the signature without marks.
Release exe with a test mail server (`ui/e2e-app/run.mjs`): an email sent with a signature profile arrives with the name and footer and without the composer's marks.
Not verified: how Outlook, Gmail and Apple Mail show each layout and the picture.

## Result (2026-12-01) — the new design
Code: `ui/src/components/MailTemplates.svelte`; `TemplateDialog`, `MailNames`, `SignatureEditor` and `PlainSignatureDialog` in `ui/src/views/settings/`. `SigProfiles.svelte` is gone: its list is in `MailNames`, its editor in `SignatureEditor`.
- A template is added and edited in a window. Cancel adds nothing; before, **New template** added one at once. A template needs a name, and a subject or text.
- A signature is edited on a page of its own, beside its preview, and saved as you make changes. Undo of Delete puts a template or signature back in its place.
- The plain-text signature of a mailbox is edited in a window. What is saved did not change.
- The page says the signature is left out of what AI gets when it helps you write (`Compose.svelte`). It said "never sent to AI", but an earlier email with a signature can be part of a thread sent to AI.

Verified: e2e (`ui/e2e/contacts-tools.spec.ts`, `settings-pages.spec.ts`).
Not verified: the exe; Undo of a deleted signature has no test.
