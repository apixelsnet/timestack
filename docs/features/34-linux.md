# 34 — Linux

Phase 5.

## Scope
- timestack-linux: tray, Secret Service, autostart, AppImage and Flatpak.

## Done when
The app runs on a GNOME and a KDE desktop.

## Result (2026-11-25)
Code: `crates/timestack-linux` (secrets in the Secret Service through `keyring`, run off the async runtime; desktop notifications through `notify-rust`), `secrets()` in `crates/timestack/src/app.rs`, `show` in `crates/timestack/src/reminders.rs`, `system_dir` in `crates/timestack/src/paths.rs` (`$XDG_DATA_HOME/timestack`, else `~/.local/share/timestack`); `build/appimage.sh`, `build/linux/timestack.desktop`, `deploy/flatpak/net.apixels.timestack.yml`; the build image has WebKitGTK 4.1, GTK 3, Ayatana AppIndicator, Xvfb and appimagetool.
- The same exe code runs on Linux: the window (WebKitGTK), the tray (StatusNotifierItem through Ayatana AppIndicator, which GNOME shows with the AppIndicator extension and KDE shows itself), autostart (an XDG autostart entry through the autostart plugin), the global shortcut (X11), sync, mail, AI and backups. Windows-only parts (toasts, jump list, the Windows registry) are left out; the update installer runs on Windows only.
- Packages: an AppImage (`TimeStack-<version>-x86_64.AppImage`, made by `build/ci.sh`; it uses the system's WebKitGTK 4.1 rather than bundling it) and a Flatpak manifest on the GNOME runtime.
- Decided: Linux secrets go through the Secret Service (GNOME Keyring or KWallet) under the service "TimeStack"; without one, adding an account says the secret store is not available.
Verified: `build/ci.sh` builds and lints the Linux app (clippy `-D warnings`), runs its tests (including the exe's), and runs it: `--version`, `add` and `agenda` on a scratch folder, and the app with its tray under Xvfb for 20 seconds without exiting; the AppImage builds and its .desktop file validates.
Not verified: GNOME and KDE desktops (no desktop here: the Done when stays open until it is run on both), the Secret Service and notifications on a real session, Wayland, the Flatpak build.

## Result (2026-12-01) — no AppImage for now
Code: `build/ci.sh`, `build/Dockerfile`; `build/appimage.sh` is gone (the last commit with it is `add81a5`).
- The AppImage was made in every full build and release, but was never published. `appimagetool` downloaded its runtime each time, which failed twice on this day with status 618, once in a release and once on the build server. The Windows packages were made by then, but the build ended. Why only its own download failed is not known: `curl` got the same file each time.
- `appimagetool` had no fixed version or checksum, and ran as root beside `timestack.exe` before `release.toml`, which has its checksum, was signed. Nothing shows that it changed anything.
- The Linux app is still built, checked, tested and started under Xvfb. `build/ci.sh` now checks `build/linux/timestack.desktop`, which the Flatpak manifest uses.
- To offer an AppImage again: fixed versions and checksums of the tool and its runtime, as `build/fetch-sqlite3mc.sh` does, in a job apart from the Windows packages.

Verified: the full build on the build server, with every step, the check of the desktop file and the copy of the packages.
Not verified: the Release workflow without the AppImage, until the next release; building the Flatpak.
