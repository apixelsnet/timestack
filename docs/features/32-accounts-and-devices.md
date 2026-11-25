# 32 — Accounts and devices

Phase 5.

## Scope
- TimeStack account; change-log sync server (axum and Postgres) on the home server; subscribe links; booking pages.

## Notes
- Only TimeStack's own data syncs (spaces, lenses, tasks, rules, settings, snoozes); calendars and mail keep syncing straight from their providers.

## Done when
Two PCs share spaces and tasks.

## Result (2026-11-25)
Code: `crates/timestack-server` (axum and Postgres: accounts, device tokens, the change log, subscribe links, booking pages; `lib.rs` holds the rules that need no database), `crates/timestack-store/src/cloud.rs` (what leaves this PC, applying other devices' changes without logging them), `crates/timestack/src/cloud.rs` (sign-in, sync every 2 minutes, subscribe links, the booking page), Settings › Devices and sharing; `deploy/sync-server/` (Dockerfile and compose file with Postgres).
- Decided: the TimeStack account lives on your own sync server (the home server in the plan); there is no hosted service. An account is an email and a password (Argon2id on the server, at least 10 characters); each PC gets its own token (only its SHA-256 is kept), kept in Credential Manager as `TimeStack/cloud-token`; the password is not kept on the PC. Devices are listed and can be signed out from any PC.
- Sync: the store's change log is pushed and pulled every 2 minutes and with Sync now; only TimeStack's own data travels (its events and tasks, spaces and their order, habits, countdowns, settings), never accounts, provider calendars or mail. Changes from other PCs are applied without being logged again, and the newest change wins. Settings that belong to one PC (start with Windows, closing, backups, copies, updates, jump list, MCP, signatures) stay as they are on each PC.
- Subscribe links: a private `.ics` link per space (`/feeds/<random>.ics`), refreshed at every sync; turning it off removes it.
- Booking pages: `/book/<link name>` shows free times in one space (30 or 60 minutes, next two weeks, within the space's active hours, around events); only the free windows are uploaded. A request becomes "Meeting with <name>" on the calendar at the next sync, with a notification, and is sent on to the other PCs at once. A time already asked for is not offered again.
- Plan items not built: a hosted TimeStack server, email verification and password reset (an administrator resets in Postgres), lenses and mail snoozes in sync (lenses are built in; snoozes belong to mail, which each PC syncs from its provider).
Verified: Rust tests (server: passwords, tokens, names, free times and the page; store: two devices share own records only, no echo, older changes lose, deletes win); e2e on the sample (account errors, create, devices, Sync now, sign out, subscribe link, booking page name); on the home server (deploy/sync-server with Postgres 17): the API by curl (sign-up, push, pull, booking page, a wrong token, a wrong password), and the release exe: an account made from Settings, a subscribe link that serves the Life space, a booking posted to the page that lands on the calendar, and a second, fresh install that signs in and gets the first PC's task and booking.
Not verified: HTTPS in front of the server (a reverse proxy is the plan); many devices at once; a large change log.

## Result (2026-11-25) — HTTPS in front
Code: `deploy/sync-server/compose.yml` (an `https` profile with Caddy, `caddy reverse-proxy --from $DOMAIN --to server:8080`, certificates kept in the `caddy` volume); `docs/MAINTAINER-GUIDE.md` part 7 (home network only, Tailscale, or Caddy with a domain).
Verified: `docker compose config` with and without the profile on the home server (the `https` service is added only with it), and Caddy 2's `reverse-proxy` command and flags.
Not verified: a certificate for a real domain, and Tailscale serve.

## Result (2026-11-25) — first-start setup
`welcomed` (35) is a setting that belongs to one PC: each PC shows its own first-start setup once.

## Result (2026-11-25) — sync server addresses
Code: `server_ok` in `crates/timestack/src/cloud.rs`.
- Sign-in, and every later request with the device token, needs HTTPS, or plain HTTP to this PC or a home-network IP address; a name over plain HTTP, or an address with `user:password@`, is refused.

Verified: the release exe end to end (sign-in and sync to the home server over HTTP by its IP address).
