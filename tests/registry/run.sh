#!/bin/sh
# What a stranger will do once the library is published, with the commands of the README: Laravel's starter app gets version
# 1.19.0, and then the version of this repository with `npx inertia-rsc@latest upgrade`. Both come from a registry on
# this computer, server.mjs. Nothing is published. Needs the network, and free ports 8000 and 13714.
set -e
unset CI # This is a developer's own computer: there the library writes the TypeScript of the actions.
cd "$(dirname "$0")"
node ../../scripts/example-packages.mjs # The checks use the browser tools of examples/venues.
HERE=$PWD
ROOT=$(cd ../.. && pwd)
OLD=1.19.0
WORK=$(mktemp -d)
trap 'if [ -n "$SSR" ]; then pkill -P $SSR 2>/dev/null || true; fi; kill $REGISTRY $SSR $APP 2>/dev/null || true; rm -rf "$WORK"' EXIT
trap 'exit 130' INT TERM
export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-1.99.1}"
for PORT in 8000 13714; do if nc -z localhost $PORT 2>/dev/null; then echo "Port $PORT is in use."; exit 1; fi; done
quiet() { "$@" > "$WORK/step.log" 2>&1 || { echo "FAIL  $*"; grep -A12 -E '^error|panicked' "$WORK/step.log" | head -80 || true; tail -30 "$WORK/step.log"; exit 1; }; }
fail() { echo "FAIL  $1"; shift; "$@"; exit 1; }

# Both versions, each packed by its own script.
git -C "$ROOT" rev-parse -q --verify "v$OLD^{commit}" > /dev/null || {
  # With `--depth`, a whole copy of the repository would lose its history.
  if [ "$(git -C "$ROOT" rev-parse --is-shallow-repository)" = true ]; then DEPTH='--depth 1'; fi
  git -C "$ROOT" fetch -q $DEPTH origin tag "v$OLD"
}
mkdir -p "$WORK/old-source" "$WORK/old/archives" "$WORK/new/archives"
git -C "$ROOT" archive "v$OLD" | tar xf - -C "$WORK/old-source"
git -C "$WORK/old-source" init -q # The script asks git for its files.
ln -s "$ROOT/node_modules" "$WORK/old-source/node_modules"
quiet cargo fetch --locked --manifest-path "$WORK/old-source/Cargo.toml" # Packing works without the network.
quiet "$WORK/old-source/tests/pack.sh" "$WORK/old"
cp "$WORK"/old-source/target/fresh-app/package/*.crate "$WORK/old/archives"
rm -rf "$WORK/old-source"
quiet ../pack.sh "$WORK/new"
cp "$ROOT"/target/fresh-app/package/*.crate "$WORK/new/archives"

node "$HERE/server.mjs" "$WORK/port" "$WORK/old" "$WORK/new" > "$WORK/registry.log" 2>&1 & REGISTRY=$!
for _ in $(seq 100); do [ -s "$WORK/port" ] && break; sleep 0.1; done
[ -s "$WORK/port" ] || fail 'the registry does not start' cat "$WORK/registry.log"
HOST="http://127.0.0.1:$(cat "$WORK/port")"

# Nothing of this stays on the computer: npm and cargo keep what they fetch in this folder.
export CARGO_HOME="$WORK/cargo" CARGO_TARGET_DIR="$WORK/target" CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
export npm_config_registry="$HOST/" npm_config_cache="$WORK/npm" npm_config_audit=false npm_config_fund=false npm_config_yes=true
mkdir "$CARGO_HOME"
cat > "$CARGO_HOME/config.toml" <<CONFIG
[source.crates-io]
replace-with = "here"
[source.here]
registry = "sparse+$HOST/index/"
CONFIG

git clone -q --depth 1 --branch v0.7.0 https://github.com/laravel/rust.git "$WORK/app" 2>/dev/null
cd "$WORK/app"
commit() { git add -A && git -c user.name=test -c user.email=test@example.com -c commit.gpgsign=false commit -qm "$1"; }
versions() { grep -hoE '^inertia-rsc(-build)? = .*"=?[0-9.]+"' Cargo.toml | grep -c "\"=$1\"" || true; }

# The README's commands, and the older version where it says `inertia-rsc`.
node "$ROOT/tests/readme/place.mjs" commands 'inertia-rsc init' | sed "s/ inertia-rsc\$/ inertia-rsc@$OLD/" > "$WORK/setup.sh"
grep -q "inertia-rsc@$OLD" "$WORK/setup.sh" || fail 'the README installs in another way' cat "$WORK/setup.sh"
quiet sh -e "$WORK/setup.sh"
if grep -A9 'Left to you' "$WORK/step.log"; then fail "init of $OLD leaves something" true; fi
[ "$(versions $OLD)" = 2 ] || fail "init of $OLD" cat Cargo.toml
quiet npx inertia-rsc make page Venue
cp -R "$ROOT/tests/starter/page/." .
quiet npx inertia-rsc props
quiet cargo build
commit "With $OLD"
echo "PASS  an app with $OLD is set up from the registry, and builds"

NEW=$(node -p 'require(process.argv[1]).version' "$ROOT/package.json")
node "$ROOT/tests/readme/place.mjs" commands 'inertia-rsc@latest upgrade' > "$WORK/upgrade.sh"
[ -s "$WORK/upgrade.sh" ] || fail 'the README does not show the command for a new version' true
sh -e "$WORK/upgrade.sh" > "$WORK/upgrade.log" 2>&1 || fail 'upgrade' cat "$WORK/upgrade.log"
[ "$(versions "$NEW")" = 2 ] || fail 'the crates' cat "$WORK/upgrade.log"
[ "$(node -p 'require("./node_modules/inertia-rsc/package.json").version')" = "$NEW" ] || fail 'the npm package is not installed' cat "$WORK/upgrade.log"
grep -q '^  - 1\.24\.0: ' "$WORK/upgrade.log" && ! grep -q '^  - 1\.16\.0: ' "$WORK/upgrade.log" || fail 'what to change by hand' cat "$WORK/upgrade.log"
# The text for coding agents may have changed since.
if sed -n '/^Left to you/,/^$/p' "$WORK/upgrade.log" | grep '^  - ' | grep -v 'SKILL.md, for coding agents'; then fail 'something is left' true; fi
echo "PASS  \`upgrade\` installs $NEW"

# What it names as next.
quiet npx inertia-rsc props
quiet cargo build
grep -q "^own /crates/inertia-rsc/$NEW\$" "$WORK/registry.log" || fail 'the crates are not from the registry' tail "$WORK/registry.log"
sed -e 's/^SESSION_DRIVER=.*/SESSION_DRIVER=cookie/' -e 's/^CACHE_STORE=.*/CACHE_STORE=memory/' .env.example > .env
quiet "$CARGO_TARGET_DIR/debug/laravel-rust-skeleton" key:generate
quiet npm run --silent types:check
quiet npm run --silent build:ssr
NODE_ENV=production npm run --silent ssr > ssr.log 2>&1 & SSR=$!
"$CARGO_TARGET_DIR/debug/laravel-rust-skeleton" serve > app.log 2>&1 & APP=$!
. "$ROOT/examples/wait.sh"
wait_for 8000 $SSR $APP
wait_for 13714 $SSR $APP
quiet npx inertia-rsc doctor --url http://localhost:8000/venue
echo 'PASS  doctor finds nothing wrong'
node "$ROOT/tests/starter/check.mjs"
