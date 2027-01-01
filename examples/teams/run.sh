#!/bin/sh
# Builds the team app and runs its browser checks.
#
#   ./run.sh                    built scripts, Inertia's Node process
#   MODE=development ./run.sh   Vite's dev server
#   ./run.sh serve              only start the servers, on http://localhost:8000
#
# `serve` keeps its data in storage/app/teams.sqlite. The checks use a database of
# their own.
set -e
cd "$(dirname "$0")"
MODE=${MODE:-production}
[ "$MODE" = development ] || export INERTIA_RSC_QUICK=false # The markup is compiled as for a release.
BIN=../../target/debug/teams

[ -d ../../node_modules ] || npm --prefix ../.. install --no-audit --no-fund
npm --prefix ../.. run --silent build
node ../../scripts/example-packages.mjs # The checks use the browser tools of examples/venues.
[ -d node_modules ] || npm install --no-audit --no-fund
# The installed package is a copy; bring it up to date.
rm -rf node_modules/inertia-rsc/js/dist node_modules/.vite
cp -R ../../js/dist node_modules/inertia-rsc/js/dist
chmod +x node_modules/inertia-rsc/js/dist/props/cli.js # As `npm install` does.
cp ../../package.json node_modules/inertia-rsc/package.json
npx tsc --noEmit
node ../../js/dist/props/cli.js props
[ -f .env ] || cp .env.example .env
cargo build --quiet -p teams
if ! grep -q '^REVERB_APP_KEY=' .env; then # A copy from before live pages. The first value of a name counts.
  { grep -v '^BROADCAST_CONNECTION=' .env; sed -n '/^BROADCAST_CONNECTION=/,$p' .env.example; } > .env.new
  cat .env.new > .env && rm .env.new # It keeps its permissions.
fi
LIVE_PORT=$(sed -n 's/^REVERB_SERVER_PORT=//p' .env | head -1)
grep -q '^APP_KEY=.' .env || $BIN key:generate

if [ "$1" != serve ]; then
  WORK=$(mktemp -d)
  mkdir -p storage/logs
  rm -f storage/logs/laravel.*.log # A link in an old email can still work.
  export LOG_CHANNEL=stderr,daily # Emails are written there: see e2e/mail.mjs.
  export DATABASE_URL="sqlite://$WORK/teams.sqlite?mode=rwc&journal_mode=wal"
fi
trap 'kill $SSR $APP $LIVE 2>/dev/null || true; [ -z "$WORK" ] || rm -rf "$WORK"' EXIT
$BIN migrate --force
$BIN db:seed --force
$BIN reverb:start & LIVE=$!

if [ "$MODE" = development ]; then
  export LARAVEL_BYPASS_ENV_CHECK=1 # Laravel's plugin does not start this server in CI.
  # A busy Mac reports changes of files late or not at all. Then Vite compares them itself.
  if [ "$(uname)" = Darwin ]; then export CHOKIDAR_USEPOLLING=1; fi
  node_modules/.bin/vite & SSR=$!
else
  rm -f public/hot
  npx vite build --logLevel warn
  npx vite build --ssr --logLevel warn
  NODE_ENV=production node bootstrap/ssr/app.js & SSR=$!
fi
[ "$MODE" = development ] || { $BIN serve & APP=$!; } # Vite starts it, and again after a change.
# shellcheck disable=SC1091
. ../wait.sh
for port in 8000 ${LIVE_PORT:-8080} $([ "$MODE" = development ] && echo 5173 || echo 13714); do
  wait_for $port $SSR $APP $LIVE
done

if [ "$1" = serve ]; then wait; elif [ "$MODE" = development ]; then
  node e2e/teams.mjs
  node e2e/live.mjs
else
  node e2e/teams.mjs
  node e2e/live.mjs
  node ../venues/e2e/accessible.mjs / /sign-up
fi
