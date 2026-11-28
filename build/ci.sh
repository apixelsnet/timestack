#!/usr/bin/env bash
# Runs inside the timestack-build container: the front end, then format,
# lint, dependency checks, tests and docs, then the Windows release build.
# With --checks (pull requests, .github/workflows/checks.yml) it stops after
# the docs.
set -euo pipefail

checks_only=false
[ "${1:-}" = --checks ] && checks_only=true

target=x86_64-pc-windows-msvc
locked=--locked
linux_crates=(-p timestack-core -p timestack-store -p timestack-win -p timestack-os -p timestack-calendar -p timestack-mail -p timestack-ai -p timestack-linux -p timestack-mac -p timestack)

step() { printf '\n==> %s\n' "$*"; }

step "front end"
(cd ui && npm ci --no-audit --no-fund --loglevel=error && npm run check && npm run build)

# Record new or changed dependencies in Cargo.lock; remote-build.sh copies it back.
cargo fetch -q

step "fmt"
cargo fmt --all --check

step "clippy (linux)"
cargo clippy "${linux_crates[@]}" --all-targets $locked -- -D warnings

step "clippy (windows)"
cargo xwin clippy --workspace --all-targets --target "$target" $locked -- -D warnings

step "deny"
cargo deny --workspace check advisories licenses bans sources

step "test"
cargo test "${linux_crates[@]}" $locked

step "doc"
RUSTDOCFLAGS="-D warnings" cargo doc "${linux_crates[@]}" --no-deps $locked

if $checks_only; then
  echo "checks passed"
  exit 0
fi

step "build (windows release)"
cargo xwin build --release --target "$target" $locked -p timestack
exe="${CARGO_TARGET_DIR:-target}/$target/release/timestack.exe"
ls -l "$exe"

step "size (at most 15 MB)"
size=$(stat -c %s "$exe")
echo "$size of 15000000 bytes"
[ "$size" -le 15000000 ] || { echo "timestack.exe is larger than 15 MB" >&2; exit 1; }

step "build (linux app)"
cargo build --release $locked -p timestack
linux_exe="${CARGO_TARGET_DIR:-target}/release/timestack"

step "smoke (linux app under a virtual display)"
smoke=$(mktemp -d)
TIMESTACK_DATA_DIR="$smoke" "$linux_exe" --version
TIMESTACK_DATA_DIR="$smoke" "$linux_exe" add "Smoke test fri 10:00 1h"
agenda=$(TIMESTACK_DATA_DIR="$smoke" "$linux_exe" agenda --days 7)
grep -q "Smoke test" <<<"$agenda"
# A reader that stops early closes the pipe; the command must still succeed.
TIMESTACK_DATA_DIR="$smoke" "$linux_exe" agenda --days 31 | head -n 1 > /dev/null
set +e
TIMESTACK_DATA_DIR="$smoke" xvfb-run -a timeout 20 "$linux_exe" --tray > "$smoke/run.log" 2>&1
code=$?
set -e
grep -iE "panicked|error" "$smoke/run.log" || true
[ "$code" = 124 ] || { echo "the Linux app exited with $code instead of running"; cat "$smoke/run.log"; exit 1; }
echo "the Linux app ran for 20 seconds"

step "package (portable zip, installer, release files)"
bash build/package.sh "$exe" "${CARGO_TARGET_DIR:-target}/package"
bash build/appimage.sh "$linux_exe" "${CARGO_TARGET_DIR:-target}/package"
