#!/bin/sh
# Follows the README in Laravel's starter app: runs its commands, puts every block of code where the README says,
# compiles and checks them, opens the page, and makes the mistakes whose messages it shows.
# Needs the network, and free ports 8000 and 13714.
set -e
unset CI # This is a developer's own computer: there the library writes the TypeScript of the actions.
cd "$(dirname "$0")"
node ../../scripts/example-packages.mjs # The checks use the browser tools of examples/venues.
HERE=$PWD
WORK=$(mktemp -d)
trap 'for P in $SSR $TEST; do pkill -P $P 2>/dev/null || true; done; kill $SSR $APP $TEST 2>/dev/null || true; rm -rf "$WORK"' EXIT
export CARGO_TARGET_DIR="$HERE/../../target/starter" RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-1.99.1}"
BIN="$CARGO_TARGET_DIR/debug/laravel-rust-skeleton"
for PORT in 8000 13714; do if nc -z localhost $PORT 2>/dev/null; then echo "Port $PORT is in use."; exit 1; fi; done
quiet() { "$@" > "$WORK/step.log" 2>&1 || { echo "FAIL  $*"; grep -A12 -E '^error|panicked' "$WORK/step.log" | head -80 || true; tail -20 "$WORK/step.log"; exit 1; }; }

../pack.sh "$WORK/packed" &
PACK=$!
git clone -q --depth 1 --branch v0.7.0 https://github.com/laravel/rust.git "$WORK/app" 2>/dev/null
wait $PACK
cd "$WORK/app"
{ echo; cat ../packed/patch.toml; } >> Cargo.toml
# Not published yet, so the README's `inertia-rsc` is the packed file.
node "$HERE/place.mjs" commands 'inertia-rsc init' | sed "s| inertia-rsc\$| $(echo "$WORK"/packed/inertia-rsc-*.tgz)|" > setup.sh
quiet sh -e setup.sh
quiet sh -ec "$(node "$HERE/place.mjs" commands '@playwright/test')"
node "$HERE/place.mjs" "$WORK/app"
# The features that the README names.
sed -i.bak 's/^inertia-rsc = "\(.*\)"$/inertia-rsc = { version = "\1", features = ["ai", "images", "og"] }/' Cargo.toml
grep -q '"ai", "images", "og"' Cargo.toml
sed -e 's/^SESSION_DRIVER=.*/SESSION_DRIVER=cookie/' -e 's/^CACHE_STORE=.*/CACHE_STORE=memory/' .env.example > .env

# The starter's tests want Postgres. Those of the README ask nothing of a database.
grep -q 'refresh_database()' src/testing.rs
sed -i.bak '/\.refresh_database()/d' src/testing.rs

# As the README says: the first run of the test writes the TypeScript interface and fails, the second passes.
# Before that, a component that imports it cannot be checked.
if npx inertia-rsc props > props.log 2>&1; then echo 'FAIL  NoteForm.tsx has its types too early'; exit 1; fi
if cargo test --quiet --lib > first.log 2>&1; then echo 'FAIL  the first test should write the interface'; exit 1; fi
grep -q 'server/notes.ts' first.log || { grep -A12 '^error' first.log | head -80; exit 1; }
quiet npx inertia-rsc props
quiet cargo test --quiet --lib &
TEST=$!
quiet npm run --silent types:check
quiet npm run --silent build:ssr
wait $TEST
TEST=
quiet cargo build --quiet
quiet "$BIN" key:generate
echo 'PASS  every block of code compiles'

ready() { for _ in $(seq 240); do nc -z localhost 8000 2>/dev/null && nc -z localhost 13714 2>/dev/null && return; sleep 0.25; done; echo 'The app did not start'; tail -20 app.log ssr.log; exit 1; }
NODE_ENV=production npm run --silent ssr > ssr.log 2>&1 & SSR=$!
$BIN serve > app.log 2>&1 & APP=$!
ready
node "$HERE/place.mjs" commands doctor > doctor.sh
quiet sh -e doctor.sh
echo 'PASS  doctor finds nothing'
# Its test in a browser, with the browser that the other checks use.
cat > playwright.config.mjs <<CONFIG
import { defineConfig } from '@playwright/test';
import { chromeAt } from '$HERE/../../examples/venues/e2e/support.mjs';
const executablePath = chromeAt();
export default defineConfig({
  testDir: 'tests/browser',
  use: { baseURL: 'http://localhost:8000', ...(executablePath ? { launchOptions: { executablePath } } : { channel: 'chrome' }) },
});
CONFIG
# Its types too, with Playwright's own.
echo '{ "compilerOptions": { "strict": true, "noEmit": true, "module": "nodenext", "target": "es2022", "skipLibCheck": true, "types": ["node"] }, "include": ["tests/browser"] }' > tsconfig.browser.json
quiet npx tsc -p tsconfig.browser.json
quiet npx playwright test
grep -q '1 passed' "$WORK/step.log"
echo 'PASS  the test in a browser'
node "$HERE/check.mjs" "$WORK/app"
