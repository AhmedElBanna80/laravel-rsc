#!/bin/sh
# Builds the example and runs its browser checks.
#
#   ./run.sh                    built scripts, Inertia's Node process
#   MODE=development ./run.sh   Vite's dev server
#   ./run.sh serve              only start the servers, on http://localhost:8000
#   ./run.sh measure            compare with an ordinary Inertia page, optimized build
#   tests/compare/run.sh        compare with Next.js: runs this with `compare`
set -e
cd "$(dirname "$0")"
MODE=${MODE:-production}
BIN=../../target/debug/venues
PROFILE=
case "$1" in measure | compare) BIN=../../target/release/venues PROFILE=--release ;; esac

[ -d ../../node_modules ] || npm --prefix ../.. install --no-audit --no-fund
npm --prefix ../.. run --silent build
[ -d node_modules ] || npm install --no-audit --no-fund
# The installed package is a copy; bring it up to date.
rm -rf node_modules/inertia-rsc/js/dist node_modules/.vite
cp -R ../../js/dist node_modules/inertia-rsc/js/dist
chmod +x node_modules/inertia-rsc/js/dist/props/cli.js # As `npm install` does.
cp ../../package.json node_modules/inertia-rsc/package.json
npx tsc --noEmit
node ../../js/dist/props/cli.js props # The dev server does this too. Rust needs it first.
[ -f .env ] || cp .env.example .env
cargo build --quiet $PROFILE -p venues
grep -q '^APP_KEY=.' .env || $BIN key:generate

if [ "$MODE" = development ]; then
  export SKIP_NODE_DOWN=1
  export LARAVEL_BYPASS_ENV_CHECK=1 # Laravel's plugin does not start this server in CI.
  node_modules/.bin/vite & SSR=$! # Not with npx: stopping that leaves Vite running.
else
  rm -f public/hot
  npx vite build --logLevel warn
  npx vite build --ssr --logLevel warn
  NODE_ENV=production node bootstrap/ssr/app.js & SSR=$!
fi
trap 'kill $SSR $APP 2>/dev/null || true' EXIT
$BIN serve & APP=$!
# shellcheck disable=SC1091
. ../wait.sh
for port in 8000 $([ "$MODE" = development ] && echo 5173 || echo 13714); do
  wait_for $port $SSR $APP
done

if [ "$1" = serve ]; then
  wait
elif [ "$1" = measure ]; then
  node e2e/measure.mjs
elif [ "$1" = compare ]; then
  node ../../tests/compare/measure.mjs "$APP,$SSR" "$NEXT" "$BUN"
else
  LOGS=$(mktemp -d)
  STATUS=0
  # Vite compiles each file at its first visit, which takes seconds. The checks are about the pages, not about that.
  # `streaming` measures time, and these pages have hundreds of scripts, so there it is alone.
  [ "$MODE" != development ] || { node e2e/warm.mjs; node e2e/streaming.mjs || STATUS=1; }
  # At the same time, except that in production `hydration` stops the Node process.
  node e2e/content.mjs > "$LOGS/content" 2>&1 & CONTENT=$!
  node e2e/actions.mjs > "$LOGS/actions" 2>&1 & ACTIONS=$!
  node e2e/html.mjs > "$LOGS/html" 2>&1 & HTML=$!
  node e2e/link.mjs > "$LOGS/link" 2>&1 & LINK=$!
  node e2e/errors.mjs > "$LOGS/errors" 2>&1 & ERRORS=$!
  node e2e/steady.test.mjs > "$LOGS/steady" 2>&1 & STEADY=$!
  # In development `plugin` makes every open page load again, so it runs alone.
  if [ "$MODE" = development ]; then
    node e2e/hydration.mjs > "$LOGS/hydration" 2>&1 & OTHER=$!
  else
    node e2e/plugin.mjs > "$LOGS/plugin" 2>&1 & OTHER=$!
  fi
  [ "$MODE" = development ] || node e2e/streaming.mjs || STATUS=1
  # After `streaming`: both measure time, and starting a browser takes much of it.
  node e2e/promises.mjs > "$LOGS/promises" 2>&1 & PROMISES=$!
  node e2e/navigation.mjs > "$LOGS/navigation" 2>&1 & NAVIGATION=$!
  wait $CONTENT || STATUS=1
  wait $ACTIONS || STATUS=1
  wait $HTML || STATUS=1
  wait $LINK || STATUS=1
  wait $ERRORS || STATUS=1
  wait $PROMISES || STATUS=1
  wait $NAVIGATION || STATUS=1
  wait $STEADY || STATUS=1
  wait $OTHER || STATUS=1
  if [ "$MODE" = development ]; then
    MODE=development node e2e/plugin.mjs || STATUS=1
  else
    node e2e/hydration.mjs || STATUS=1
  fi
  cat "$LOGS"/*
  exit $STATUS
fi
