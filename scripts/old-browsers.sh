#!/bin/sh
# Installs an old browser in target/old-browsers, with the older Playwright that brings it. Then the checks of an app in it:
#
#   scripts/old-browsers.sh chromium && OLDEST=true examples/gallery/run.sh
#   scripts/old-browsers.sh firefox && OLDEST=true BROWSER=firefox examples/docs/run.sh
#
# Playwright has no Firefox 114, the oldest that the README names: it went from 113 to 115.
set -e
cd "$(dirname "$0")/.."
case $1 in
  chromium) PLAYWRIGHT=1.32.3 ;; # Chromium 112
  firefox) PLAYWRIGHT=1.35.1 ;;  # Firefox 113
  *) echo "usage: scripts/old-browsers.sh chromium|firefox" >&2; exit 2 ;;
esac
HERE=$PWD/target/old-browsers/$1
mkdir -p "$HERE"
cd "$HERE"
rm -f program.txt
[ -f package.json ] || npm init -y > /dev/null
npm install --no-audit --no-fund --save-exact "playwright-core@$PLAYWRIGHT"
PLAYWRIGHT_BROWSERS_PATH="$HERE/browsers" node node_modules/playwright-core/cli.js install "$1"
PROGRAM=$(find "$HERE/browsers" -type f \( -path '*MacOS/Chromium' -o -path '*chrome-linux/chrome' -o -path '*MacOS/firefox' -o -path '*/firefox/firefox' \))
[ -x "$PROGRAM" ] || { echo "no $1 in $HERE/browsers" >&2; exit 1; }
echo "$PROGRAM" > program.txt
"$PROGRAM" --version
