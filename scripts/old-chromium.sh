#!/bin/sh
# Installs the oldest Chromium that the README names, which an older Playwright brings, and prints where it is. To run
# the checks of an app in it:
#
#   OLDEST=true CHROME_PATH="$(scripts/old-chromium.sh)" examples/gallery/run.sh
set -e
cd "$(dirname "$0")/.."
HERE=$PWD/target/old-chromium
mkdir -p "$HERE"
cd "$HERE"
[ -f package.json ] || npm init -y > /dev/null
npm install --no-audit --no-fund --save-exact playwright-core@1.32.3 >&2 # Chromium 112
PLAYWRIGHT_BROWSERS_PATH="$HERE/browsers" node node_modules/playwright-core/cli.js install chromium >&2
find "$HERE/browsers" -type f \( -path '*MacOS/Chromium' -o -path '*chrome-linux/chrome' \)
