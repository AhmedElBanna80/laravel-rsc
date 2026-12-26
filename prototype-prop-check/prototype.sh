#!/bin/sh
# PROTOTYPE runner.
#
#   ./prototype.sh             read the .tsx props, build the correct page, try every wrong one
#   ./prototype.sh --verbose   also print each full error message
set -e
cd "$(dirname "$0")"

[ -d node_modules ] || npm install --no-audit --no-fund

echo "1. Read every client component's props from its .tsx file"
node tools/extract-props.mjs --print

echo
echo "2. The correct page (example/app/pages.rsx) must build and produce the expected output"
cargo test -p prop-check-example --quiet 2>&1 | grep -E "^test |test result|error" || true

echo
echo "3. Wrong pages (example/cases/*/pages.rsx)"
node tools/run-cases.mjs "$@"
