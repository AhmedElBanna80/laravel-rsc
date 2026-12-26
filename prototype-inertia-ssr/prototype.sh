#!/bin/sh
# PROTOTYPE runner. Builds everything, starts Inertia's Node SSR process and the
# Rust server, then runs the browser checks.
#
#   ./prototype.sh                    build, run the checks, stop
#   ./prototype.sh serve              build and keep serving http://localhost:8000
#   MODE=development ./prototype.sh   same checks against the Vite dev server (React's development build)
set -e
cd "$(dirname "$0")"
MODE=${MODE:-production}

[ -d node_modules ] || npm install --no-audit --no-fund
[ -f .env ] || printf 'APP_URL=http://localhost:8000\nINERTIA_SSR=true\n' > .env
cargo build
grep -q '^APP_KEY=' .env || ./target/debug/prototype-inertia-ssr key:generate

if [ "$MODE" = development ]; then
  # The everyday workflow: Vite's dev server serves the scripts (React's
  # development build) and renders the first HTML at /__inertia_ssr.
  # React's development build needs the development form of Rust's output.
  export RSC_DEV=1 SKIP_NODE_DOWN=1
  npx vite &
  SSR=$!
  sleep 3
else
  # Built before the server starts: outside debug mode Laravel reads the Vite
  # manifest and looks for the SSR bundle once, at startup.
  rm -f public/hot
  npx vite build
  npx vite build --ssr
  # Without this, Node loads React's development build and logs warnings.
  NODE_ENV=production node bootstrap/ssr/app.js &
  SSR=$!
fi
./target/debug/prototype-inertia-ssr serve &
APP=$!
trap 'kill $SSR $APP 2>/dev/null' EXIT
sleep 3

if [ "$1" = serve ]; then
  echo "Open http://localhost:8000 and http://localhost:8000/slow (Ctrl+C to stop)"
  wait
else
  # slow.mjs first: verify.mjs stops the Node process partway through.
  STATUS=0
  node e2e/slow.mjs || STATUS=1
  node e2e/verify.mjs || STATUS=1
  exit $STATUS
fi
