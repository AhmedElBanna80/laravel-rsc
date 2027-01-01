#!/bin/sh
# Laravel's own starter app, set up as a stranger would: `npm install inertia-rsc` and
# `npx inertia-rsc init`, with the packed library. Then the app's own checks, and a page in a
# browser, in production and in development. Needs the network, and free ports 8000, 5173 and 13714.
#
#   CONTAINER=1 tests/starter/run.sh   the page from the container of deploy/ instead, as docs/deploying.md describes it. Needs Docker
set -e
unset CI # This is a developer's own computer: there the library writes the TypeScript of the actions.
cd "$(dirname "$0")"
node ../../scripts/example-packages.mjs # The checks use the browser tools of examples/venues.
HERE=$PWD
WORK=$(mktemp -d)
trap 'kill $SSR $APP $DEV 2>/dev/null || true; rm -rf "$WORK"' EXIT
export CARGO_TARGET_DIR="$HERE/../../target/starter" RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-1.99.1}"
BIN="$CARGO_TARGET_DIR/debug/laravel-rust-skeleton"
if nc -z localhost 8000 2>/dev/null; then echo 'Port 8000 is in use.'; exit 1; fi

../pack.sh "$WORK/packed" &
PACK=$!
git clone -q --depth 1 --branch v0.7.0 https://github.com/laravel/rust.git "$WORK/app" 2>/dev/null
wait $PACK
cd "$WORK/app"
{ echo; cat ../packed/patch.toml; } >> Cargo.toml
npm install --no-audit --no-fund --silent ../packed/inertia-rsc-*.tgz
npx inertia-rsc init > init.log 2>&1 || { cat init.log; exit 1; }
if grep -A9 'Left to you' init.log; then exit 1; fi

# As if the app had an older version. What follows builds it with the one that it gets.
VERSION=$(node -p "JSON.parse(require('fs').readFileSync('node_modules/inertia-rsc/package.json')).version")
sed -i.bak -E 's/^(inertia-rsc(-build)?) = "=.*"$/\1 = "=1.13.0"/' Cargo.toml && rm Cargo.toml.bak
if npx inertia-rsc upgrade --no-install > upgrade.log 2>&1 || ! grep -q 'Commit or undo your changes in Cargo.toml' upgrade.log; then echo 'FAIL  upgrade changes files that are not committed'; cat upgrade.log; exit 1; fi
git add -A && git -c user.name=test -c user.email=test@example.com -c commit.gpgsign=false commit -qm 'An older version'
npx inertia-rsc upgrade --no-install > upgrade.log || { cat upgrade.log; exit 1; }
[ "$(git diff --name-only)" = Cargo.toml ] && [ "$(grep -c "^inertia-rsc.* = \"=$VERSION\"$" Cargo.toml)" = 2 ] && grep -q '^  - 1\.24\.0: ' upgrade.log || { echo 'FAIL  upgrade'; git diff; cat upgrade.log; exit 1; }
echo 'PASS  an older app is brought to this version'

# Without a page yet, and then with one.
npx vp check
npm run --silent types:check
npx inertia-rsc make page Venue > make.log 2>&1 || { cat make.log; exit 1; }
if grep -A9 'Left to you' make.log; then exit 1; fi
npx vp check
cp -R "$HERE/page/." .

# The guide for coding agents: its files, in its order. The first run of the test writes the TypeScript and fails.
npx inertia-rsc make page Profile > make.log 2>&1 || { cat make.log; exit 1; }
node "$HERE/guide.mjs" "$PWD"
npx inertia-rsc props > props.log 2>&1 || true
sed -e 's/^SESSION_DRIVER=.*/SESSION_DRIVER=cookie/' -e 's/^CACHE_STORE=.*/CACHE_STORE=memory/' .env.example > .env
if cargo test --quiet --lib typescript > first.log 2>&1; then echo 'FAIL  the first test should write the interface'; exit 1; fi
grep -q 'server/actions.ts' first.log || { grep -A12 '^error' first.log | head -60; exit 1; }
npx inertia-rsc fmt --check
(cargo fmt --check && cargo test --quiet --lib typescript > /dev/null && cargo clippy --quiet --all-targets -- -D warnings && cargo build --quiet) &
RUST=$!
npx inertia-rsc props
npm run --silent types:check
npx vp check
if [ -n "$CONTAINER" ]; then
  wait $RUST
  # The library is not published, and the container sees only the app's own folder.
  cp -R "$WORK/packed" packed
  node -e '
    const { readFileSync, writeFileSync } = require("node:fs");
    for (const file of ["Cargo.toml", "package.json", "package-lock.json"]) {
      writeFileSync(file, readFileSync(file, "utf8").replaceAll(process.argv[1], "packed").replaceAll("../packed", "packed"));
    }' "$WORK/packed"
  cp -R "$HERE/../../deploy" deploy
  NAME=inertia-rsc-starter
  docker build -f deploy/Dockerfile --build-arg BIN=laravel-rust-skeleton -t $NAME .
  KEY=$(docker run --rm $NAME ./app key:generate --show | grep -o 'base64:.*')
  trap 'docker logs $NAME 2>&1 | tail -n 60; docker rm -f $NAME > /dev/null; rm -rf "$WORK"' EXIT
  docker run -d --name $NAME -p 8000:8000 -e APP_KEY="$KEY" -e APP_URL=http://localhost:8000 -e SESSION_DRIVER=cookie -e CACHE_STORE=memory $NAME > /dev/null
  healthy() { for _ in $(seq 60); do [ "$(docker inspect -f '{{.State.Health.Status}}' $NAME)" = healthy ] && return; sleep 1; done; echo 'The app does not answer at /up'; exit 1; }
  healthy
  node "$HERE/check.mjs"
  exit
fi
npm run --silent build:ssr > build.log 2>&1 || { cat build.log; exit 1; }
wait $RUST
$BIN key:generate > /dev/null

ready() { for _ in $(seq 240); do nc -z localhost 8000 2>/dev/null && nc -z localhost "$1" 2>/dev/null && return; sleep 0.25; done; echo "Nothing on port 8000 or $1"; exit 1; }
NODE_ENV=production npm run --silent ssr > ssr.log 2>&1 & SSR=$!
$BIN serve > app.log 2>&1 & APP=$!
ready 13714
node "$HERE/check.mjs"
npx inertia-rsc doctor --url http://localhost:8000/venue
kill $APP; pkill -P $SSR 2>/dev/null || true; kill $SSR 2>/dev/null || true
wait $APP $SSR 2>/dev/null || true

# macOS also reports files that were written before Vite started, such as `.env`. Vite then starts
# again in the middle of a check. And a busy Mac reports some changes never. Comparing the files has neither.
if [ "$(uname)" = Darwin ]; then export CHOKIDAR_USEPOLLING=1; fi
node_modules/.bin/vp dev > dev.log 2>&1 & DEV=$! # Not with npx: stopping that leaves Vite running.
ready 5173
node "$HERE/check.mjs" "$WORK/app" || { tail -80 dev.log; exit 1; }
