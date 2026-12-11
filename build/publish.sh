#!/usr/bin/env bash
# Publishes the signed files of a release on GitHub: the installer, the
# portable zip and SHA256SUMS.txt on the version's release, then the program, its notes and its
# manifest on the update-channel release that TimeStack checks. Used by the
# Release workflow for a pre-release, and by the Publish on GitHub workflow
# for a release, once the Microsoft Store offers it.
#
#   bash build/publish.sh <folder> <commit> [--check]
#
# Checks everything first and publishes nothing if a check fails. With
# --check, it stops after the checks. Needs gh
# (GH_TOKEN), minisign and TIMESTACK_UPDATE_KEY, the public key. After a
# failure half way, it can run again.
#
# Feature docs: docs/features/30-packaging-and-updates.md, 44-microsoft-store.md
set -euo pipefail

p=$1
commit=$2
store="https://apps.microsoft.com/detail/9N7JBBP5X65G"
fail() { echo "publish: $*" >&2; exit 1; }
# A value of a release.toml.
value() { tr -d '\r' < "$2" | sed -n "s/^$1 = \"\{0,1\}\([^\"]*\)\"\{0,1\}\$/\1/p"; }

version=$(value version "$p/release.toml")
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+(-(alpha|beta|rc)\.[0-9]+)?$ ]] || fail "'$version' is not a version"
tag="v$version"
for f in "TimeStack-$version-setup.exe" "TimeStack-$version-portable.zip" timestack.exe release.toml.minisig release-notes.md release-notes.md.minisig SHA256SUMS.txt; do
  [ -s "$p/$f" ] || fail "$f is missing"
done
# The checksums name the three downloads and match them.
named=$(sed 's/^[0-9a-f]\{64\} [ *]//' "$p/SHA256SUMS.txt" | sort | paste -sd' ')
[ "$named" = "TimeStack-$version-portable.zip TimeStack-$version-setup.exe timestack.exe" ] \
  || fail "SHA256SUMS.txt does not name the three downloads"
(cd "$p" && sha256sum --quiet -c SHA256SUMS.txt) || fail "SHA256SUMS.txt does not match the files"

# The files are the ones that were signed.
[ -n "${TIMESTACK_UPDATE_KEY:-}" ] || fail "TIMESTACK_UPDATE_KEY is not set"
for f in release.toml release-notes.md; do
  minisign -Vqm "$p/$f" -P "$TIMESTACK_UPDATE_KEY" || fail "$f is not signed with the update key"
done
[ "$(value size "$p/release.toml")" = "$(wc -c < "$p/timestack.exe" | tr -d ' ')" ] || fail "timestack.exe does not have its signed size"
[ "$(value sha256 "$p/release.toml")" = "$(sha256sum < "$p/timestack.exe" | cut -d' ' -f1)" ] || fail "timestack.exe does not match its signed SHA-256"
[ "$(head -n1 "$p/release-notes.md" | tr -d '\r')" = "# TimeStack $version" ] || fail "the notes are not for $version"

# The update channel never goes back from a release to an older one.
channel=
if gh release view update-channel >/dev/null 2>&1; then
  channel=1
  now=$(mktemp -d)
  gh release download update-channel -p release.toml -D "$now" || fail "the update channel cannot be read"
  current=$(value version "$now/release.toml")
  rm -rf "$now"
  case $current in
    '') fail "the version on the update channel cannot be read" ;;
    *-*) ;;
    *)
      newer=$(printf '%s\n%s\n' "$current" "${version%%-*}" | sort -V | tail -n1)
      if [ "$current" != "$version" ] && [ "$newer" = "$current" ]; then
        fail "the update channel already has $current"
      fi
      ;;
  esac
fi

if [ "${3:-}" = --check ]; then
  echo "$tag can be published."
  exit 0
fi

# The version's release. GitHub publishes it only when all its files are there.
if gh release view "$tag" >/dev/null 2>&1; then
  echo "$tag is already released: only the update channel is written."
else
  notes=$(mktemp)
  case $version in
    *-*) kind=--prerelease ;;
    *)
      kind=--latest
      printf '**[Get TimeStack from the Microsoft Store](%s)** (Windows 10 and 11). New releases are available there first, and your purchase supports development. The downloads below remain free.\n\n' "$store" > "$notes"
      ;;
  esac
  cat "$p/release-notes.md" >> "$notes"
  gh release create "$tag" "$p/TimeStack-$version-setup.exe" "$p/TimeStack-$version-portable.zip" "$p/SHA256SUMS.txt" \
    --target "$commit" --title "TimeStack $version" --notes-file "$notes" "$kind"
  rm -f "$notes"
fi

[ -n "$channel" ] || gh release create update-channel --prerelease \
  --title "Update channel" --notes "Files TimeStack checks for updates. Download TimeStack from the versioned releases."
# The program and the notes first, the manifest last, so a check never sees a manifest without its program.
gh release upload update-channel "$p/timestack.exe" "$p/release-notes.md" "$p/release-notes.md.minisig" --clobber
gh release upload update-channel "$p/release.toml" "$p/release.toml.minisig" --clobber
echo "Published $tag"
