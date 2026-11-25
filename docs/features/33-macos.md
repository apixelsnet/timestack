# 33 — macOS

Phase 5.

## Scope
- timestack-mac: menu bar, Keychain, login item, notarized .dmg.

## Done when
The app runs on macOS with the same data model.

## Result (2026-11-25)
Code: `crates/timestack-mac` (secrets in the Keychain through `keyring` with the Apple backend; notifications through `notify-rust`), `secrets()` in `crates/timestack/src/app.rs`, `show` in `crates/timestack/src/reminders.rs`, `system_dir` in `crates/timestack/src/paths.rs` (`~/Library/Application Support/TimeStack`); `.github/workflows/macos.yml`.
- The same exe code builds for macOS: the menu bar icon is the tray, the login item is the autostart plugin's LaunchAgent, and the window, sync, mail, AI, backups and device sync are shared code. Windows-only parts are left out.
- `.github/workflows/macos.yml` (run by hand) builds a universal .app and .dmg with the Tauri bundler on a macOS runner, runs the tests there, and signs and notarizes when the Apple certificate and account secrets are set.
- Decided: the workflow does not run by itself, because macOS runners cost ten times the minutes on a private repository; the owner runs it once the Apple Developer secrets exist.
Verified: the shared code and the Linux build of the same code (see 34); `timestack-mac` builds and its tests pass on Linux, where it refuses every call.
Not verified: anything on macOS itself (no Mac here and the workflow was not run): the Keychain, notifications, the menu bar, the .dmg, signing and notarization. The Done when stays open until the workflow runs.

## Result (2026-11-25) — sign-in in the macOS build
Code: `.github/workflows/macos.yml` passes `TIMESTACK_GOOGLE_CLIENT_ID`, `TIMESTACK_GOOGLE_CLIENT_SECRET` and `TIMESTACK_MS_CLIENT_ID` to the build, as the Release workflow does. How to run it and the Apple secrets: `docs/MAINTAINER-GUIDE.md`, part 8.
Not verified: a run on GitHub.
