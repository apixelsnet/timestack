# 36 — App lock

Phase 4 (added before the first release).

## Scope
- An optional lock, off by default: Windows Hello (PIN, fingerprint or face) before the window shows anything.
- Locks when the window opens, when it is closed or hidden to the tray, after a time without input, and on Lock now.
- Settings › Privacy and security: Lock TimeStack, Lock after, Lock now; the database encryption status.

## Notes
- The lock is kept in the app, not in the page: while locked, every command but the lock's own is refused, so a page with its lock screen removed still reads nothing. Unlocking reloads the page.
- Turning it on asks Windows Hello first, so the lock is known to open again. Without Windows Hello set up it cannot be turned on; if Windows Hello is removed later, the window stays open (a warning is logged) rather than locking you out.
- Reminders still arrive while locked. The command line and the MCP server are not covered: they run as you, outside the window.
- The setting is per PC: a settings file never carries or changes it.

## Done when
With the lock on, the window shows only the lock screen until Windows Hello confirms you, and the app refuses data to a locked page.

## Result (2026-11-25) — first build
Code: `crates/timestack/src/lock.rs` (state, `lock_status`, `lock_now`, `unlock`, `lock_verify`, the list of commands open while locked), `guarded` in `crates/timestack/src/app.rs` (refuses other commands while locked; locks on close), `crates/timestack-win/src/hello.rs` (`UserConsentVerifier` through `IUserConsentVerifierInterop` over the window), `app_lock` and `lock_after` in `crates/timestack-core/src/settings.rs`, `ui/src/components/LockScreen.svelte`, the idle timer in `ui/src/App.svelte`, Settings › Privacy and security in `ui/src/views/Settings.svelte`; `appLock` and `lockAfter` are device-only settings (`DEVICE_KEYS` in `crates/timestack-core/src/settings_file.rs`), so a settings file never carries or changes them.
- Lock after: 1, 5, 15 (default), 30 or 60 minutes, or only when the window opens.

Verified: e2e on the sample (off by default; turning it on; Lock now shows only the lock screen, also after a reload; Unlock brings the app back; turning it off); settings unit test; the release exe end to end (the lock check is skipped on this PC, which has no Windows Hello set up).
Not verified: the Windows Hello prompt itself and the refusal of commands while locked on a PC with Windows Hello (the end-to-end check runs where it is set up).
