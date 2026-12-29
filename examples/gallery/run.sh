#!/bin/sh
# Builds the gallery and runs its browser checks.
#
#   ./run.sh                    built scripts, Inertia's Node process
#   MODE=development ./run.sh   Vite's dev server
#   ./run.sh serve              only start the servers, on http://localhost:8000
set -e
cd "$(dirname "$0")"
MODE=${MODE:-production}
BIN=../../target/debug/gallery

[ -d ../../node_modules ] || npm --prefix ../.. install --no-audit --no-fund
npm --prefix ../.. run --silent build
node ../../scripts/example-packages.mjs # The checks use the browser tools of examples/venues.
[ -d node_modules ] || npm install --no-audit --no-fund
# The installed package is a copy; bring it up to date.
rm -rf node_modules/inertia-rsc/js/dist node_modules/.vite
cp -R ../../js/dist node_modules/inertia-rsc/js/dist
cp ../../package.json node_modules/inertia-rsc/package.json
npx tsc --noEmit
node ../../js/dist/props/cli.js props
[ -f .env ] || cp .env.example .env
cargo build --quiet -p gallery
grep -q '^APP_KEY=.' .env || $BIN key:generate

trap 'kill $SSR $APP 2>/dev/null' EXIT
if [ "$MODE" = development ]; then
  # macOS can report changes late, or not at all, when much else writes files. Vite then compares them.
  [ "$(uname)" = Darwin ] && export CHOKIDAR_USEPOLLING=1
  node_modules/.bin/vite & SSR=$!
else
  rm -f public/hot
  npx vite build --logLevel warn
  npx vite build --ssr --logLevel warn
  NODE_ENV=production node bootstrap/ssr/app.js & SSR=$!
fi
$BIN serve & APP=$!
for port in 8000 $([ "$MODE" = development ] && echo 5173 || echo 13714); do
  until nc -z localhost $port 2>/dev/null; do sleep 0.2; done
done

if [ "$1" = serve ]; then wait; else
  STATUS=0
  for suite in ${SUITES:-parts pictures stored gallery instant cdn}; do node e2e/$suite.mjs || STATUS=1; done
  exit $STATUS
fi
