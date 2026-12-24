#!/usr/bin/env bash
# Builds TimeStack on the build server and copies timestack.exe to dist/.
#
# The server is read from TIMESTACK_BUILD_HOST, or from build/local.env
# (git-ignored), e.g.:  TIMESTACK_BUILD_HOST=my-server
#
#   bash build/remote-build.sh          full check and release build (build/ci.sh)
#   bash build/remote-build.sh --fmt    format the Rust code on the server and copy it back
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
if [ -f build/local.env ]; then . build/local.env; fi
: "${TIMESTACK_BUILD_HOST:?set TIMESTACK_BUILD_HOST or create build/local.env}"
host=$TIMESTACK_BUILD_HOST
remote=build/timestack   # relative to the remote home directory

echo "==> sync source to $host"
# The container runs as root, so files it made (node_modules, dist) are removed through it.
tar --exclude=./target --exclude=./dist --exclude=./.git --exclude=./.claude --exclude=./.playwright-mcp \
    --exclude=./CLAUDE.md --exclude=./AGENTS.md --exclude=./build/local.env \
    --exclude=./ui/node_modules --exclude=./ui/dist --exclude=./ui/test-results --exclude=./crates/timestack/gen -czf - . \
  | ssh "$host" "if [ -d $remote/src ]; then docker run --rm -v \$HOME/$remote:/w timestack-build rm -rf /w/src; fi && mkdir -p $remote/src $remote/target && tar -xzf - -C $remote/src"

echo "==> build image"
ssh "$host" "docker build -q -t timestack-build $remote/src/build >/dev/null"

# Sign-in client IDs (docs/features/04-google.md, 05-microsoft.md), when set.
provider_env=""
for name in TIMESTACK_GOOGLE_CLIENT_ID TIMESTACK_GOOGLE_CLIENT_SECRET TIMESTACK_MS_CLIENT_ID TIMESTACK_UPDATE_URL TIMESTACK_UPDATE_KEY; do
  if [ -n "${!name:-}" ]; then provider_env+=" -e $name=$(printf %q "${!name}")"; fi
done

run() {
  ssh "$host" "docker run --rm$provider_env \
    -v \$HOME/$remote/src:/src -v \$HOME/$remote/target:/target -e CARGO_TARGET_DIR=/target \
    -v timestack-cargo:/usr/local/cargo/registry -v timestack-xwin:/xwin-cache -v timestack-npm:/root/.npm \
    -w /src timestack-build bash -c '$1'"
}

if [ "${1:-}" = "--fmt" ]; then
  echo "==> cargo fmt"
  run "cargo fmt --all"
  ssh "$host" "cd $remote/src && tar -czf - \$(find crates -name '*.rs')" | tar -xzf - -C "$root"
  echo "formatted"
  exit 0
fi

echo "==> check, test, build"
run "bash build/ci.sh"

echo "==> fetch"
mkdir -p dist
scp -q "$host:$remote/target/x86_64-pc-windows-msvc/release/timestack.exe" dist/timestack.exe
scp -q "$host:$remote/target/package/*" dist/
scp -q "$host:$remote/src/Cargo.lock" Cargo.lock
ls -l dist/timestack.exe
