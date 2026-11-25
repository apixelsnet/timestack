#!/usr/bin/env bash
# Picks the next release version under Semantic Versioning 2.0.0, from the
# Conventional Commits titles (and bodies) since the last v<version> tag:
#   - a breaking change (`type!:` or `BREAKING CHANGE:`) needs a major release;
#     while the major version is 0 it needs a minor one (SemVer 4: 0.y.z may
#     change anything),
#   - a `feat` needs a minor release,
#   - anything else needs a patch release.
# A smaller bump than the changes need, an exact version below that, or a
# version not above the last release is refused.
#
# Usage: build/next-version.sh <auto|patch|minor|major> [exact version]
# Prints the version, such as 0.2.0. With no release yet, the version is the
# exact one given or the one in Cargo.toml.
#
# Feature doc: docs/features/30-packaging-and-updates.md
set -euo pipefail

bump=${1:-auto}
want=${2:-}
want=${want#v}
semver='^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$'
fail() { echo "next-version: $*" >&2; exit 1; }
rank() { case $1 in patch) echo 1 ;; minor) echo 2 ;; major) echo 3 ;; *) echo 0 ;; esac; }
# Whether version $1 is at least version $2.
at_least() { [ "$(printf '%s\n%s\n' "$1" "$2" | sort -V | head -n1)" = "$2" ]; }

case $bump in auto | patch | minor | major) ;; *) fail "the bump is auto, patch, minor or major, not '$bump'" ;; esac
[ -z "$want" ] || [[ $want =~ $semver ]] || fail "'$want' is not MAJOR.MINOR.PATCH (such as 1.4.2)"

# The last release is the highest version tag that is not on this commit (a
# pushed tag being released is on it).
last=$(git tag --list 'v*' --no-contains HEAD | grep -E '^v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$' | sort -V | tail -n1 || true)
if [ -z "$last" ]; then
  version=${want:-$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)}
  [[ $version =~ $semver ]] || fail "the first version '$version' is not MAJOR.MINOR.PATCH"
  echo "$version"
  exit 0
fi
IFS=. read -r major minor patch <<< "${last#v}"

# The commit that dates the changelog after a release is not a change.
[ -n "$(git log --format=%s "$last..HEAD" | grep -v '^chore(release):' || true)" ] || fail "nothing to release: no changes since $last"
log=$(git log --format='%s%n%b' "$last..HEAD")
type='[a-z]+(\([^)]*\))?'
if grep -qE "^$type!:|^BREAKING[ -]CHANGE:" <<< "$log"; then
  need=major why="a breaking change"
elif grep -qE '^feat(\([^)]*\))?:' <<< "$log"; then
  need=minor why="a new feature"
else
  need=patch why="fixes and other changes"
fi
if [ "$need" = major ] && [ "$major" = 0 ]; then
  need=minor why="a breaking change, while the version is 0.y.z"
fi

next() {
  case $1 in
    major) echo "$((major + 1)).0.0" ;;
    minor) echo "$major.$((minor + 1)).0" ;;
    *) echo "$major.$minor.$((patch + 1))" ;;
  esac
}
least=$(next "$need")

if [ -n "$want" ]; then
  version=$want
  { [ "$version" != "${last#v}" ] && at_least "$version" "${last#v}"; } || fail "$version is not above the last release, $last"
  at_least "$version" "$least" || fail "the changes since $last ($why) need at least $least, not $version"
else
  chosen=$bump
  [ "$chosen" = auto ] && chosen=$need
  [ "$(rank "$chosen")" -ge "$(rank "$need")" ] || fail "the changes since $last ($why) need at least a $need release ($least), not a $chosen one"
  version=$(next "$chosen")
fi
echo "$version"
