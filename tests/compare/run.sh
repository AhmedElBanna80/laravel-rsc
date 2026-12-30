#!/bin/sh
# The table of examples/venues here and in Next.js, on Node and on Bun: how long an answer takes, how
# many a second, and how much memory the server has. Prints tables for docs/measurements.md.
# Needs the network, and free ports 8000, 13714, 3001 and 3002. Bun is left out if it is not there.
#
#   PREPARED=folder tests/compare/run.sh    use a Next.js app that was built there before
set -e
cd "$(dirname "$0")"
WORK=${PREPARED:-$(mktemp -d)}
trap 'kill $NEXT $BUN 2>/dev/null || true; [ -n "$PREPARED" ] || rm -rf "$WORK"' EXIT
export NEXT_TELEMETRY_DISABLED=1
for port in 8000 13714 3001 3002; do if nc -z localhost $port 2>/dev/null; then echo "Port $port is in use."; exit 1; fi; done

if [ ! -d "$WORK/.next/standalone" ]; then
  cp -R next/. "$WORK"
  (cd "$WORK" && npm install --silent --no-audit --no-fund && npx next build > build.log 2>&1) || { cat "$WORK/build.log"; exit 1; }
fi
PORT=3001 HOSTNAME=127.0.0.1 node "$WORK/.next/standalone/server.js" > /dev/null 2>&1 & NEXT=$!
if command -v bun > /dev/null; then PORT=3002 HOSTNAME=127.0.0.1 bun --bun "$WORK/.next/standalone/server.js" > /dev/null 2>&1 & BUN=$!; fi
AUTOCANNON="$WORK/node_modules/autocannon/autocannon.js" NEXT=$NEXT BUN=$BUN ../../examples/venues/run.sh compare
