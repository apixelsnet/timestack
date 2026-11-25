#!/usr/bin/env bash
# Prints release-notes.md for a version: "# TimeStack <version>", then that
# version's section of CHANGELOG.md (or Unreleased, before the release).
#
# Feature doc: docs/features/30-packaging-and-updates.md
set -euo pipefail
version=$1
root=$(cd "$(dirname "$0")/.." && pwd)
echo "# TimeStack $version"
echo
section=$(awk -v v="$version" '
  /^## / { if (found) exit; if ($2 == v || $2 == "["v"]" || $2 == "Unreleased") found = 1; next }
  found { print }
' "$root/CHANGELOG.md")
printf '%s\n' "$section" | sed -e 's/^### /## /'
