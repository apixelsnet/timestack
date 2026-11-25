# 30 — Packaging and updates

Phase 4.

## Scope
- Portable zip, installer and winget.
- Updates: daily check; Ask before installing (default), Install automatically, Off; minisign-signed `release.toml` and release notes on the GitHub `update-channel` release, as in Huedra; Update available dialog; settings are never touched by an update.

## Notes
- Release address and public key are set at build time (`TIMESTACK_UPDATE_URL`, `TIMESTACK_UPDATE_KEY`).

## Done when
A signed test release installs and a tampered one is refused.
