#!/usr/bin/env bash
# Runs inside the timestack-build container: the front end, then format,
# lint, dependency checks, tests and docs, then the Windows release build.
set -euo pipefail

target=x86_64-pc-windows-msvc
locked=--locked
linux_crates=(-p timestack-core -p timestack-store -p timestack-win -p timestack-os -p timestack-calendar -p timestack-mail -p timestack-ai -p timestack-server)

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
cargo deny --workspace check licenses bans sources

step "test"
cargo test "${linux_crates[@]}" $locked

step "doc"
RUSTDOCFLAGS="-D warnings" cargo doc "${linux_crates[@]}" --no-deps $locked

step "build (sync server, linux release)"
cargo build --release $locked -p timestack-server

step "build (windows release)"
cargo xwin build --release --target "$target" $locked -p timestack
exe="${CARGO_TARGET_DIR:-target}/$target/release/timestack.exe"
ls -l "$exe"

step "size (at most 15 MB)"
size=$(stat -c %s "$exe")
echo "$size of 15000000 bytes"
[ "$size" -le 15000000 ] || { echo "timestack.exe is larger than 15 MB" >&2; exit 1; }

step "package (portable zip, installer, release files)"
bash build/package.sh "$exe" "${CARGO_TARGET_DIR:-target}/package"
