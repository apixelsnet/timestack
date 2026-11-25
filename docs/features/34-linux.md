# 34 — Linux

Phase 5.

## Scope
- timestack-linux: tray, Secret Service, autostart, AppImage and Flatpak.

## Done when
The app runs on a GNOME and a KDE desktop.

## Result (2026-11-25)
Code: `crates/timestack-linux` (secrets in the Secret Service through `keyring`, run off the async runtime; desktop notifications through `notify-rust`), `secrets()` in `crates/timestack/src/app.rs`, `show` in `crates/timestack/src/reminders.rs`, `system_dir` in `crates/timestack/src/paths.rs` (`$XDG_DATA_HOME/timestack`, else `~/.local/share/timestack`); `build/appimage.sh`, `build/linux/timestack.desktop`, `deploy/flatpak/net.apixels.timestack.yml`; the build image has WebKitGTK 4.1, GTK 3, Ayatana AppIndicator, Xvfb and appimagetool.
- The same exe code runs on Linux: the window (WebKitGTK), the tray (StatusNotifierItem through Ayatana AppIndicator, which GNOME shows with the AppIndicator extension and KDE shows itself), autostart (an XDG autostart entry through the autostart plugin), the global shortcut (X11), sync, mail, AI, backups and device sync. Windows-only parts (toasts, jump list, the Windows registry) are left out; the update installer runs on Windows only.
- Packages: an AppImage (`TimeStack-<version>-x86_64.AppImage`, made by `build/ci.sh`; it uses the system's WebKitGTK 4.1 rather than bundling it) and a Flatpak manifest on the GNOME runtime.
- Decided: Linux secrets go through the Secret Service (GNOME Keyring or KWallet) under the service "TimeStack"; without one, adding an account says the secret store is not available.
Verified: `build/ci.sh` builds and lints the Linux app (clippy `-D warnings`), runs its tests (including the exe's), and runs it: `--version`, `add` and `agenda` on a scratch folder, and the app with its tray under Xvfb for 20 seconds without exiting; the AppImage builds and its .desktop file validates.
Not verified: GNOME and KDE desktops (no desktop here: the Done when stays open until it is run on both), the Secret Service and notifications on a real session, Wayland, the Flatpak build.
