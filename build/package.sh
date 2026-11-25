#!/usr/bin/env bash
# Packages a built timestack.exe: the portable zip, the per-user installer,
# and the unsigned release files (release.toml, release-notes.md) that
# build/sign-release.sh signs. Runs in the build container.
#
#   bash build/package.sh <timestack.exe> <out folder>
#
# Feature doc: docs/features/30-packaging-and-updates.md
set -euo pipefail

exe=$1
out=$2
root=$(cd "$(dirname "$0")/.." && pwd)
version=$(grep -m1 '^version' "$root/Cargo.toml" | cut -d'"' -f2)
rm -rf "$out"
mkdir -p "$out"

# Portable zip: the data folder beside the program keeps everything there.
stage=$(mktemp -d)
mkdir -p "$stage/TimeStack/data"
cp "$exe" "$stage/TimeStack/timestack.exe"
cp "$root/LICENSE" "$stage/TimeStack/LICENSE.txt"
printf 'TimeStack keeps its data in this folder while it is here.\r\nDelete this folder to use %%LOCALAPPDATA%%\\TimeStack instead.\r\n' > "$stage/TimeStack/data/README.txt"
(cd "$stage" && zip -qr "$out/TimeStack-$version-portable.zip" TimeStack)
rm -rf "$stage"

# Installer (per user, no administrator rights).
# Windows file versions are four numbers: a pre-release (0.2.0-beta.1) gives 0.2.0.0.
makensis -V2 -INPUTCHARSET UTF8 -DVERSION="$version" -DVERSION_NUM="${version%%-*}" -DEXE="$(realpath "$exe")" -DICON="$root/crates/timestack/icons/icon.ico" \
  -DLICENSE="$root/LICENSE" -DOUT="$out/TimeStack-$version-setup.exe" "$root/build/installer.nsi"

# Release files for the update channel.
cp "$exe" "$out/timestack.exe"
size=$(stat -c %s "$exe")
sha=$(sha256sum "$exe" | cut -d' ' -f1)
printf 'version = "%s"\nfile = "timestack.exe"\nsize = %s\nsha256 = "%s"\n' "$version" "$size" "$sha" > "$out/release.toml"
bash "$root/build/release-notes.sh" "$version" > "$out/release-notes.md"
ls -l "$out"
