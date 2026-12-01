#!/usr/bin/env bash
# Dates a release in CHANGELOG.md: a section of its own with what was under
# Unreleased in the commit it was built from. What was added since then is
# not in the release, and stays under Unreleased. A release can be built days
# before it is published: the Microsoft Store comes first. An entry changed
# since then is in both, for a person to sort out in the pull request.
#
#   bash build/date-changelog.sh <version> <date, such as 2026-12-01> <commit it was built from>
#
# Feature doc: docs/features/30-packaging-and-updates.md
set -euo pipefail

version=$1
day=$2
commit=$3
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

if grep -qF "## $version (" CHANGELOG.md; then
  echo "CHANGELOG.md already has $version."
  exit 0
fi
git show "$commit:CHANGELOG.md" | tr -d '\r' > "$tmp/built"
grep -q '^## Unreleased' "$tmp/built" && grep -q '^## Unreleased' CHANGELOG.md || { echo "CHANGELOG.md has no Unreleased section." >&2; exit 1; }

# The section as it was built, without the empty lines around it.
awk '/^## Unreleased/ { on = 1; next } on && /^## / { exit } on' "$tmp/built" | sed -e '/./,$!d' > "$tmp/section"
printf '%s\n' "$(cat "$tmp/section")" > "$tmp/shipped"

tr -d '\r' < CHANGELOG.md | awk -v version="$version" -v day="$day" -v shipped="$tmp/shipped" '
  BEGIN { while ((getline line < shipped) > 0) { was[line] = 1; text = text line "\n" } }
  # What is left of Unreleased, then the release.
  function release() {
    if (left != "") printf "%s\n", left
    printf "## %s (%s)\n\n%s\n", version, day, text
    done = 1
  }
  !done && !on && /^## Unreleased/ { print; print ""; on = 1; next }
  on && /^## / { release(); on = 0 }
  on {
    if (/^### /) { head = $0; next }
    if ($0 == "" || ($0 in was)) next
    if (head != "") { left = left (left == "" ? "" : "\n") head "\n"; head = "" }
    left = left $0 "\n"
    next
  }
  { print }
  END { if (on) release() }
' > "$tmp/new"
cat "$tmp/new" > CHANGELOG.md
