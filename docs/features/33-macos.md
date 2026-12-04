# 33 — macOS

Phase 5.

## Scope
- timestack-mac: menu bar, Keychain, login item, notarized .dmg.

## Done when
The app runs on macOS with the same data model.

## Result (2026-11-25)
Code: `crates/timestack-mac` (secrets in the Keychain through `keyring` with the Apple backend; notifications through `notify-rust`), `secrets()` in `crates/timestack/src/app.rs`, `show` in `crates/timestack/src/reminders.rs`, `system_dir` in `crates/timestack/src/paths.rs` (`~/Library/Application Support/TimeStack`); `.github/workflows/macos.yml`.
- The same exe code builds for macOS: the menu bar icon is the tray, the login item is the autostart plugin's LaunchAgent, and the window, sync, mail, AI and backups are shared code. Windows-only parts are left out.
- `.github/workflows/macos.yml` (run by hand) builds a universal .app and .dmg with the Tauri bundler on a macOS runner, runs the tests there, and signs and notarizes when the Apple certificate and account secrets are set.
- Decided: the workflow does not run by itself, because macOS runners cost ten times the minutes on a private repository; the owner runs it once the Apple Developer secrets exist.
Verified: the shared code and the Linux build of the same code (see 34); `timestack-mac` builds and its tests pass on Linux, where it refuses every call.
Not verified: anything on macOS itself (no Mac here and the workflow was not run): the Keychain, notifications, the menu bar, the .dmg, signing and notarization. The Done when stays open until the workflow runs.

## Result (2026-11-25) — sign-in in the macOS build
Code: `.github/workflows/macos.yml` passes `TIMESTACK_GOOGLE_CLIENT_ID`, `TIMESTACK_GOOGLE_CLIENT_SECRET` and `TIMESTACK_MS_CLIENT_ID` to the build, as the Release workflow does. How to run it and the Apple secrets: `docs/MAINTAINER-GUIDE.md`, part 8.
Not verified: a run on GitHub.

## Result (2026-12-04) — built on every push
Code: `.github/workflows/macos.yml`, `docs/MAINTAINER-GUIDE.md` part 7.
- Changes the 2026-11-25 decision: the repository is public, so macOS runners cost no minutes. The workflow now runs on every push to main that changes the code (crates, the front end, the lock file, the workflow), and still by hand. A newer push stops a build still running.
- Without the Apple secrets the bundler signs ad hoc (`-`). Before, the empty identity made it fail with "failed codesign application", and Apple silicon runs no unsigned code.
- Linux (doc 34): built, tested and started under Xvfb on every full build; no package is offered since the AppImage was removed.

Verified: run 47297783060 (by hand, on main) passed Rust, the front end, SQLite3 Multiple Ciphers and the tests on macOS, built the universal app, and failed at signing with the empty identity, which this change fixes.
Verified: run 47302793865 (by hand, on this branch) passed every step with the fix: tests, the universal app, the .dmg signed ad hoc, and the upload.
Not verified: the .dmg on a Mac; signing and notarization with real Apple secrets.
