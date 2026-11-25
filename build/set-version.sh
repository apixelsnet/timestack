#!/usr/bin/env bash
# Sets the version of every TimeStack crate: the workspace version in
# Cargo.toml and the crates' entries in Cargo.lock, so a --locked build
# still passes. The Release workflow runs it before building.
#
#   bash build/set-version.sh 0.2.0
#   bash build/set-version.sh 0.2.0-beta.1
#
# Feature doc: docs/features/30-packaging-and-updates.md
set -euo pipefail
version=${1:-}
[[ $version =~ ^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(-(alpha|beta|rc)\.[1-9][0-9]*)?$ ]] ||
  { echo "Give a version as MAJOR.MINOR.PATCH, such as 0.2.0, or a pre-release such as 0.2.0-beta.1." >&2; exit 1; }

# The [package] name of each workspace crate.
members=$(for f in crates/*/Cargo.toml; do
  awk '/^\[package\]/ { p = 1; next } /^\[/ { p = 0 } p && /^name = / { gsub(/"/, "", $3); print $3; exit }' "$f"
done)

awk -v v="$version" '
  /^\[workspace\.package\]/ { w = 1 }
  /^\[/ && !/^\[workspace\.package\]/ { w = 0 }
  w && /^version = / { print "version = \"" v "\""; w = 0; next }
  { print }
' Cargo.toml > Cargo.toml.new
mv Cargo.toml.new Cargo.toml

awk -v v="$version" -v m="$members" '
  BEGIN { n = split(m, a, "\n"); for (i = 1; i <= n; i++) member[a[i]] = 1 }
  /^\[\[package\]\]/ { hit = 0 }
  /^name = / { name = $3; gsub(/"/, "", name); hit = (name in member) }
  hit && /^version = / { print "version = \"" v "\""; hit = 0; next }
  { print }
' Cargo.lock > Cargo.lock.new
mv Cargo.lock.new Cargo.lock

grep -q "^version = \"$version\"" Cargo.toml || { echo "Cargo.toml has no workspace version to set." >&2; exit 1; }
echo "TimeStack $version"
