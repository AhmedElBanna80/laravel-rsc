#!/bin/sh
# Builds the example and runs its browser checks.
#
#   ./run.sh                    built scripts, Inertia's Node process
#   MODE=development ./run.sh   Vite's dev server
#   ./run.sh serve              only start the servers, on http://localhost:8000
#   SUITES=loads ./run.sh       load pages some thousand times, also while Node is killed
#   ./run.sh measure            compare with an ordinary Inertia page, optimized build
#   tests/compare/run.sh        compare with Next.js: runs this with `compare`
set -e
cd "$(dirname "$0")"
MODE=${MODE:-production}
[ "$MODE" = development ] || export INERTIA_RSC_QUICK=false # The markup is compiled as for a release.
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
  # A busy Mac reports changes of files late or not at all. Then Vite compares them itself.
  if [ "$(uname)" = Darwin ]; then export CHOKIDAR_USEPOLLING=1; fi
  node_modules/.bin/vite & SSR=$! # Not with npx: stopping that leaves Vite running.
else
  rm -f public/hot
  npx vite build --logLevel warn
  npx vite build --ssr --logLevel warn
  NODE_ENV=production node bootstrap/ssr/app.js & SSR=$!
fi
trap 'kill $SSR $APP 2>/dev/null || true' EXIT
$BIN serve & APP=$!
export APP_PID=$APP # `loads` looks at its memory.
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
elif [ -n "$SUITES" ]; then # Only these, one after another.
  STATUS=0
  for name in $SUITES; do node "e2e/$name.mjs" || STATUS=1; done
  exit $STATUS
else
  LOGS=$(mktemp -d)
  STATUS=0
  RUNNING=
  # Beside the others, and what it says comes at the end. On a slow computer one after another: many checks measure time.
  suite() {
    if [ -n "$SLOW_PARTS" ]; then
      node "e2e/$1.mjs" || STATUS=1
    else
      node "e2e/$1.mjs" > "$LOGS/$1" 2>&1 & RUNNING="$RUNNING $!"
    fi
  }
  # Vite compiles each file at its first visit, which takes seconds. The checks are about the pages, not about that.
  # `streaming` measures time, and these pages have hundreds of scripts, so there it is alone.
  [ "$MODE" != development ] || { node e2e/warm.mjs; node e2e/streaming.mjs || STATUS=1; }
  for name in content actions html link errors steady.test; do suite $name; done
  # In production `hydration` stops the Node process, and in development `plugin` makes every open page load again.
  # So each of them is alone there, at the end.
  if [ "$MODE" = development ]; then LAST=plugin; suite hydration; else LAST=hydration; suite plugin; fi
  [ "$MODE" = development ] || node e2e/streaming.mjs || STATUS=1
  # After `streaming`: both measure time, and starting a browser takes much of it.
  suite promises
  suite navigation
  for process in $RUNNING; do wait "$process" || STATUS=1; done
  [ "$MODE" = development ] || node e2e/accessible.mjs / /compare /guest-book '/forecast?city=Ghent' /deferred-content /failures /links /steps '/measure?to=/measure/rsc?rows=10' '/measure/rsc?rows=10' '/measure/inertia?rows=10' || STATUS=1
  node "e2e/$LAST.mjs" || STATUS=1
  [ -n "$SLOW_PARTS" ] || cat "$LOGS"/*
  exit $STATUS
fi
