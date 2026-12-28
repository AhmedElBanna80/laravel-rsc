#!/bin/sh
# Packs the crates and the npm package as they would be published, into the folder $1:
# `crates/<name>-<version>` and `inertia-rsc-<version>.tgz`. Then `patch.toml` makes an app use them.
set -e
ROOT=$(cd "$(dirname "$0")/.." && pwd)
OUT=$1
export CARGO_TARGET_DIR="$ROOT/target/fresh-app"
CRATES="inertia-rsc-macros inertia-rsc-build inertia-rsc"

# From a copy in which publishing is allowed: cargo does not package crates that need
# each other otherwise.
mkdir -p "$OUT/source" "$OUT/crates"
(cd "$ROOT" && git ls-files -co --exclude-standard README.md Cargo.toml Cargo.lock crates examples | tar cf - -T -) | tar xf - -C "$OUT/source"
sed -i.bak 's/^publish = false$/publish = true/' "$OUT/source/Cargo.toml"
rm -rf "$CARGO_TARGET_DIR/package"
(cd "$OUT/source" && cargo package --quiet --offline --no-verify --allow-dirty $(printf -- '-p %s ' $CRATES))
for crate in "$CARGO_TARGET_DIR"/package/*.crate; do tar xzf "$crate" -C "$OUT/crates"; done
rm -rf "$OUT/source"

npm --prefix "$ROOT" run --silent build
(cd "$ROOT" && npm pack --silent --ignore-scripts --pack-destination "$OUT" > /dev/null)

{
  echo '[patch.crates-io]'
  for crate in $CRATES; do echo "$crate = { path = \"$(echo "$OUT/crates/$crate-"[0-9]*)\" }"; done
} > "$OUT/patch.toml"
