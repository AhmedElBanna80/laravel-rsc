#!/bin/sh
# Installs the packages as a new app would get them, in a folder outside this
# repository, and opens the app in a browser. `template` is that app.
set -e
cd "$(dirname "$0")"
node ../../scripts/example-packages.mjs # The checks use the browser tools of examples/venues.
HERE=$PWD
ROOT=$(cd ../.. && pwd)
WORK=$(mktemp -d)
trap 'kill $SSR $APP 2>/dev/null; rm -rf "$WORK"' EXIT

../pack.sh "$WORK"
export CARGO_TARGET_DIR="$ROOT/target/fresh-app"

cp -R "$HERE/template" "$WORK/app"
cd "$WORK/app"
{ echo; cat "$WORK/patch.toml"; } >> Cargo.toml
cp "$ROOT/Cargo.lock" . # The versions that were tested.
npm install --no-audit --no-fund --silent "$WORK"/inertia-rsc-*.tgz
npx inertia-rsc props
npx tsc --noEmit
npx vite build --logLevel warn
npx vite build --ssr --logLevel warn
cargo build --quiet
cp .env.example .env
BIN="$CARGO_TARGET_DIR/debug/fresh"
$BIN key:generate
NODE_ENV=production node bootstrap/ssr/app.js & SSR=$!
$BIN serve & APP=$!
until nc -z localhost 8000 2>/dev/null && nc -z localhost 13714 2>/dev/null; do sleep 0.2; done
node "$HERE/check.mjs"
