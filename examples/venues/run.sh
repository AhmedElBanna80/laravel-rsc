#!/bin/sh
# Builds the example and runs its browser checks.
#
#   ./run.sh                    built scripts, Inertia's Node process
#   MODE=development ./run.sh   Vite's dev server
#   ./run.sh serve              only start the servers, on http://localhost:8000
set -e
cd "$(dirname "$0")"
MODE=${MODE:-production}
BIN=../../target/debug/venues

[ -d ../../node_modules ] || npm --prefix ../.. install --no-audit --no-fund
npm --prefix ../.. run --silent build
[ -d node_modules ] || npm install --no-audit --no-fund
# The installed package is a copy; bring it up to date.
rm -rf node_modules/inertia-rsc/js/dist node_modules/.vite
cp -R ../../js/dist node_modules/inertia-rsc/js/dist
npx tsc --noEmit
[ -f .env ] || cp .env.example .env
cargo build --quiet -p venues
grep -q '^APP_KEY=.' .env || $BIN key:generate

if [ "$MODE" = development ]; then
  export SKIP_NODE_DOWN=1
  npx vite & SSR=$!
else
  rm -f public/hot
  npx vite build --logLevel warn
  npx vite build --ssr --logLevel warn
  NODE_ENV=production node bootstrap/ssr/app.js & SSR=$!
fi
trap 'kill $SSR $APP 2>/dev/null' EXIT
sleep 2
$BIN serve & APP=$!
sleep 2

if [ "$1" = serve ]; then
  wait
else
  STATUS=0
  node e2e/content.mjs || STATUS=1
  node e2e/hydration.mjs || STATUS=1 # Last: it stops the Node process.
  exit $STATUS
fi
