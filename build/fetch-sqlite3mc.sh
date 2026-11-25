#!/usr/bin/env bash
# Downloads the pinned SQLite3 Multiple Ciphers amalgamation, checks its
# SHA-256, and unpacks sqlite3mc_amalgamation.c and its headers into the
# folder given (default: vendor/sqlite3mc). vendor/libsqlite3-sys builds it.
# Feature doc: docs/features/29-storage-backup-and-import.md
set -euo pipefail

version=2.7.1
sqlite=3.54.1
sha256=d6bc59678e015c5ac6d3ec5d7b657c351230b36c8052b185e446c9d52ba01af0
dest="${1:-$(cd "$(dirname "$0")/.." && pwd)/vendor/sqlite3mc}"

if [ -f "$dest/sqlite3mc_amalgamation.c" ] && [ "$(cat "$dest/VERSION" 2>/dev/null)" = "$version" ]; then
  exit 0
fi
zip="sqlite3mc-${version}-sqlite-${sqlite}-amalgamation.zip"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
curl -fsSL "https://github.com/utelle/SQLite3MultipleCiphers/releases/download/v${version}/${zip}" -o "$tmp/$zip"
if command -v sha256sum >/dev/null; then sum=$(sha256sum "$tmp/$zip"); else sum=$(shasum -a 256 "$tmp/$zip"); fi
[ "${sum%% *}" = "$sha256" ] || { echo "sqlite3mc: checksum mismatch" >&2; exit 1; }
mkdir -p "$dest"
files=(sqlite3mc_amalgamation.c sqlite3mc_amalgamation.h sqlite3.h sqlite3ext.h)
if command -v unzip >/dev/null; then
  unzip -o -q -j "$tmp/$zip" "${files[@]}" -d "$dest"
else
  python3 -c 'import sys, zipfile; z = zipfile.ZipFile(sys.argv[1]); [open(sys.argv[2] + "/" + n, "wb").write(z.read(n)) for n in sys.argv[3:]]' "$tmp/$zip" "$dest" "${files[@]}"
fi
echo "$version" > "$dest/VERSION"
echo "sqlite3mc $version (SQLite $sqlite) in $dest"
