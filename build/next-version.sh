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
# A pre-release (alpha, beta or rc) of the next version comes before it:
# 0.2.0-beta.1 < 0.2.0-beta.2 < 0.2.0-rc.1 < 0.2.0. Its number follows the
# ones already tagged; going back a stage (beta after an rc) is refused.
#
# Usage: build/next-version.sh <auto|patch|minor|major> [exact version] [alpha|beta|rc]
# Prints the version, such as 0.2.0 or 0.2.0-beta.1. With no release yet, the
# version is the exact one given or the one in Cargo.toml.
#
# Feature doc: docs/features/30-packaging-and-updates.md
set -euo pipefail

bump=${1:-auto}
want=${2:-}
want=${want#v}
stage=${3:-}
[ "$stage" = none ] && stage=
core='(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)'
semver="^$core(-(alpha|beta|rc)\.[1-9][0-9]*)?\$"
stable="^$core\$"
fail() { echo "next-version: $*" >&2; exit 1; }
rank() { case $1 in patch) echo 1 ;; minor) echo 2 ;; major) echo 3 ;; *) echo 0 ;; esac; }
# A key that sorts like Semantic Versioning: the numbers, then the stage
# (alpha 1, beta 2, rc 3, a release 9) and its number.
key() {
  local v=$1 c p s n=0
  c=${v%%-*}
  p=; [ "$c" = "$v" ] || p=${v#*-}
  case ${p%%.*} in alpha) s=1 ;; beta) s=2 ;; rc) s=3 ;; *) s=9 ;; esac
  [ -z "$p" ] || n=${p#*.}
  IFS=. read -r a b d <<< "$c"
  printf '%06d%06d%06d%d%06d' "$a" "$b" "$d" "$s" "$n"
}
# Whether version $1 is at least version $2.
at_least() { [[ ! "$(key "$1")" < "$(key "$2")" ]]; }

case $bump in auto | patch | minor | major) ;; *) fail "the bump is auto, patch, minor or major, not '$bump'" ;; esac
case $stage in "" | alpha | beta | rc) ;; *) fail "the pre-release stage is alpha, beta or rc, not '$stage'" ;; esac
[ -z "$want" ] || [[ $want =~ $semver ]] || fail "'$want' is not MAJOR.MINOR.PATCH (such as 1.4.2) or a pre-release (such as 1.4.2-beta.1)"
# Every version tag but the one being released (a pushed tag is already
# there), highest first by Semantic Versioning.
tags=$(git tag --list 'v*' | sed 's/^v//' | grep -E "$semver" | grep -vxF "${want:-.}" | while read -r t; do echo "$(key "$t") $t"; done | sort -r | cut -d' ' -f2)

# The last release: the highest version tag without a pre-release.
last=$(grep -E "$stable" <<< "$tags" | head -n1 || true)
newest=$(head -n1 <<< "$tags")
if [ -z "$last" ]; then
  version=${want:-$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)}
  [ -z "$stage" ] || [ -n "$want" ] || version="${version%%-*}-$stage.1"
  [[ $version =~ $semver ]] || fail "the first version '$version' is not MAJOR.MINOR.PATCH"
  [ -z "$newest" ] || ! at_least "$newest" "$version" || fail "$version is not above v$newest"
  echo "$version"
  exit 0
fi
last=v$last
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
elif [ -n "$stage" ]; then
  chosen=$bump
  [ "$chosen" = auto ] && chosen=$need
  [ "$(rank "$chosen")" -ge "$(rank "$need")" ] || fail "the changes since $last ($why) need at least a $need release ($least), not a $chosen one"
  base=$(next "$chosen")
  n=0
  for t in $tags; do
    case $t in "$base"-*) ;; *) continue ;; esac
    s=${t#"$base"-}
    s=${s%%.*}
    [ "$(key "$base-$s.1")" \< "$(key "$base-$stage.1")" ] || [ "$s" = "$stage" ] || fail "v$t is already out: the next pre-release of $base is an $s or later, not $stage"
    [ "$s" = "$stage" ] && [ "${t##*.}" -gt "$n" ] && n=${t##*.}
  done
  version="$base-$stage.$((n + 1))"
else
  chosen=$bump
  [ "$chosen" = auto ] && chosen=$need
  [ "$(rank "$chosen")" -ge "$(rank "$need")" ] || fail "the changes since $last ($why) need at least a $need release ($least), not a $chosen one"
  version=$(next "$chosen")
fi
# A pre-release of the version the changes need is fine: compare the numbers.
at_least "${version%%-*}" "$least" || fail "the changes since $last ($why) need at least $least, not $version"
[ "$version" != "$newest" ] && at_least "$version" "$newest" || fail "$version is not above v$newest"
echo "$version"
