#!/usr/bin/env bash
# Packages the Linux build as an AppImage. It uses the system's WebKitGTK
# 4.1 (installed on current GNOME and KDE desktops) rather than bundling it.
#
#   bash build/appimage.sh <timestack> <out folder>
#
# Feature doc: docs/features/34-linux.md
set -euo pipefail
bin=$1
out=$2
root=$(cd "$(dirname "$0")/.." && pwd)
version=$(grep -m1 '^version' "$root/Cargo.toml" | cut -d'"' -f2)
app=$(mktemp -d)/TimeStack.AppDir
mkdir -p "$app/usr/bin" "$app/usr/share/applications" "$app/usr/share/icons/hicolor/256x256/apps"
cp "$bin" "$app/usr/bin/timestack"
cp "$root/build/linux/timestack.desktop" "$app/timestack.desktop"
cp "$root/build/linux/timestack.desktop" "$app/usr/share/applications/timestack.desktop"
cp "$root/crates/timestack/icons/icon.png" "$app/timestack.png"
cp "$root/crates/timestack/icons/icon.png" "$app/usr/share/icons/hicolor/256x256/apps/timestack.png"
ln -s usr/bin/timestack "$app/AppRun"
desktop-file-validate "$app/timestack.desktop"
mkdir -p "$out"
ARCH=x86_64 appimagetool --appimage-extract-and-run --no-appstream "$app" "$out/TimeStack-$version-x86_64.AppImage" >/dev/null
ls -l "$out/TimeStack-$version-x86_64.AppImage"
