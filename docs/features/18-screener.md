# 18 — Screener

Phase 2.

## Scope
- The first email from a new sender waits in the Screener until it is allowed or blocked.

## Notes
- On by default; Settings › Mail › Screen new senders.

## Done when
A new sender lands in the Screener and an allowed one never does again.

## Result (2026-11-25) — Screener
The first email from an address with no decision lands in Screener instead of the inbox (Settings › Mail › Screen new senders, on). Allow sends that sender's mail to the inbox from then on; Block moves it to Trash and later mail from them goes to Trash on arrival. The people already in a mailbox when it is added, and everyone you write to, are allowed. Decisions are kept in the `senders` table.
Verified: store test; e2e (Allow); the release exe: a new sender's message arrived in Screener through IDLE.

## Result (2026-11-27) — named New senders
Code: the folder list and titles in `ui/src/views/Mail.svelte`; Screen new senders in `ui/src/views/Settings.svelte`.
- The folder is called **New senders** in Mail (it was Screener), so its name says what it holds. Settings › Mail › **Screen new senders** turns it off. Code and settings keep the name `screener`.

Verified: e2e on the sample (`ui/e2e/mail.spec.ts`); `npm run check`.
Not verified: the Windows build.
