#!/usr/bin/env bash
# Puts the website together in dist/site: the pages of site/ with the icon and
# the pictures of the README. The Website workflow publishes that folder.
# Feature doc: docs/features/46-website.md
set -euo pipefail
cd "$(dirname "$0")/.."

out=dist/site
rm -rf "$out"
mkdir -p "$out/img"
cp -r site/. "$out/"
cp crates/timestack/icons/icon.png "$out/img/"
for name in today calendar mail; do
  cp "docs/screenshots/$name.png" "$out/img/"
done

# Every local link and picture must exist.
missing=0
while IFS= read -r page; do
  while IFS= read -r link; do
    path=${link%%#*}
    [ -n "$path" ] || continue
    target="$(dirname "$page")/$path"
    [ -d "$target" ] && target="$target/index.html"
    [ -f "$target" ] || { echo "$page links to $link, which is not there" >&2; missing=1; }
  done < <(grep -oE '(href|src)="[^"]+"' "$page" | sed -E 's/^[a-z]+="//; s/"$//' | grep -vE '^(https?:|mailto:)')
done < <(find "$out" -name '*.html')
exit "$missing"
