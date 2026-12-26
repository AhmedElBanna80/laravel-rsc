#!/bin/sh
# Installs the packages as a new app would get them, in a folder outside this
# repository, and opens the app in a browser. `template` is that app.
set -e
cd "$(dirname "$0")"
HERE=$PWD
ROOT=$(cd ../.. && pwd)
WORK=$(mktemp -d)
trap 'kill $SSR $APP 2>/dev/null; rm -rf "$WORK"' EXIT

# The crates, from a copy in which publishing is allowed: cargo does not package crates
# that need each other otherwise.
mkdir "$WORK/source" "$WORK/crates"
(cd "$ROOT" && git ls-files -co --exclude-standard README.md Cargo.toml Cargo.lock crates examples/venues | tar cf - -T -) | tar xf - -C "$WORK/source"
sed -i.bak 's/^publish = false$/publish = true/' "$WORK/source/Cargo.toml"
export CARGO_TARGET_DIR="$ROOT/target/fresh-app"
rm -rf "$CARGO_TARGET_DIR/package"
CRATES="inertia-rsc-macros inertia-rsc-build inertia-rsc"
(cd "$WORK/source" && cargo package --quiet --offline --no-verify --allow-dirty $(printf -- '-p %s ' $CRATES))
for crate in "$CARGO_TARGET_DIR"/package/*.crate; do tar xzf "$crate" -C "$WORK/crates"; done

# The npm package.
npm --prefix "$ROOT" run --silent build
(cd "$ROOT" && npm pack --silent --ignore-scripts --pack-destination "$WORK" > /dev/null)

cp -R "$HERE/template" "$WORK/app"
cd "$WORK/app"
{
  echo '\n[patch.crates-io]'
  for crate in $CRATES; do echo "$crate = { path = \"$(echo "$WORK/crates/$crate-"[0-9]*)\" }"; done
} >> Cargo.toml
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
