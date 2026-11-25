#!/usr/bin/env bash
# Signs release.toml and release-notes.md with the update key (minisign).
# The secret key never enters the repository: pass its file, and its
# password through MINISIGN_PASSWORD (an empty password for test keys).
#
#   bash build/sign-release.sh <folder> <secret key file>
#
# Feature doc: docs/features/30-packaging-and-updates.md
set -euo pipefail
dir=$1
key=$2
for f in release.toml release-notes.md; do
  printf '%s\n' "${MINISIGN_PASSWORD:-}" | tr -d '\r' | minisign -S -s "$key" -m "$dir/$f" -t "TimeStack $f"
done
