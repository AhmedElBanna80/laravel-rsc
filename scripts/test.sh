#!/bin/sh
# Runs the tests on this computer, one browser run at a time: they share port 8000.
#
#   scripts/test.sh               before you push: about 10 minutes
#   scripts/test.sh full          also development mode, WebKit, Firefox and the packages in new apps: about 30 minutes
#   scripts/test.sh [full] post   also records the result on GitHub, for the commit that was tested
#
# `full` needs the browsers once: node examples/venues/node_modules/playwright-core/cli.js install webkit firefox
# The extension for Zed needs this once: rustup target add wasm32-wasip2
# Without a screen, the test of the VS Code extension needs a virtual one: xvfb-run -a scripts/test.sh
# The output of each test is in target/tests. It stops when the disk is almost full.
cd "$(git rev-parse --show-toplevel)" || exit 1
unset MODE BROWSER SLOW_PARTS OLDEST # Each run below names its own.
SET=quick POST= ASKED=0
for word; do
  case $word in
    full) SET=full ;;
    post) POST=1 ;;
    *) echo "unknown: $word"; exit 2 ;;
  esac
done
COMMIT=$(git rev-parse HEAD)
LOGS=target/tests
RESULTS=$LOGS/results.txt
mkdir -p target
mkdir target/tests.lock 2>/dev/null || { echo "Another run is going here. If not: rmdir target/tests.lock"; exit 2; }
# A process and all below it. The list comes first: when npm stops, what its shell has started has no parent any more.
tree() { echo "$1"; for child in $(pgrep -P "$1"); do tree "$child"; done; }
# When they have ended, their number can be that of another program, which this shell has not started.
end() { [ "$(ps -o ppid= -p "$1" | tr -d ' ')" != $$ ] || kill $(tree "$1") 2>/dev/null; }
BESIDE=
trap '[ -z "$BESIDE" ] || end "$BESIDE"; rmdir target/tests.lock' EXIT
trap 'exit 130' INT TERM
rm -rf $LOGS
mkdir -p $LOGS
: > $RESULTS
STARTED=$(date +%s)

# Is what lies here the commit, and does GitHub have it?
moves() { git reflog | wc -l; } # Also to another commit and back.
MOVES=$(moves)
unchanged() { [ "$(git rev-parse HEAD)" = "$COMMIT" ] && [ "$(moves)" = "$MOVES" ] && changes=$(git status --porcelain) && [ -z "$changes" ]; }
if [ "$POST" ]; then
  unchanged || { echo "Commit your changes first: the result is for a commit."; exit 2; }
  gh api "repos/{owner}/{repo}/commits/$COMMIT" --silent 2>/dev/null || { echo "Push $COMMIT first."; exit 2; }
fi

stop() { echo "stopped: $1" | tee -a $RESULTS; }
# Not a test's fault, so nothing is recorded: less than 8 GB free, or somebody else's server on our ports,
# or other files than the commit's.
ready() {
  [ -s $LOGS/stopped ] && return 1
  if [ "$(df -Pk . | awk 'NR == 2 { print int($4 / 1048576) }')" -lt 8 ]; then
    stop "the disk is almost full" | tee $LOGS/stopped
    return 1
  fi
  if [ "$POST" ] && ! unchanged; then
    stop "the files are not those of $COMMIT any more" | tee $LOGS/stopped
    return 1
  fi
}
run() { # name, command
  ASKED=$((ASKED + 1))
  result_of "$@"
}
result_of() {
  ready || return
  name=$1 from=$(date +%s)
  shift
  if "$@" > "$LOGS/$name.log" 2>&1; then result=passed; else result=FAILED; fi
  echo "$result $name $(($(date +%s) - from))s" | tee -a $RESULTS
  # Also what needed another try, though it passed: it can be the computer, or a fault that comes only sometimes.
  grep -aE 'PASS .*asked [0-9]+ times' "$LOGS/$name.log" | cut -c1-300
  [ $result = passed ] || grep -aE '^(FAIL|error|✖)' "$LOGS/$name.log" | cut -c1-300 | head -20
}
page() { # The same, when the servers of the last one are gone.
  ASKED=$((ASKED + 1))
  [ -s $LOGS/stopped ] && return
  tries=0
  while for port in 8000 5173 8085 13714; do nc -z localhost $port 2>/dev/null && break; done; do
    tries=$((tries + 1))
    if [ $tries -gt 100 ]; then stop "something else listens on port $port" | tee $LOGS/stopped; return; fi
    sleep .3
  done
  result_of "$@"
}

EXAMPLES="venues movies gallery docs teams"
# Those of `docs` in the folder `chapters` are made from the README.
RSX="examples/venues/resources/rsx examples/movies/resources/rsx examples/gallery/resources/rsx examples/teams/resources/rsx
  examples/docs/resources/rsx/site.rsx"

# As the lock files say, or the result is for something else than the commit.
for folder in . examples/*/; do
  [ $folder = . ] || [ -f "$folder/package-lock.json" ] || continue
  npm --prefix $folder ci --no-audit --no-fund >> $LOGS/install.log 2>&1 || { echo "npm ci failed in $folder: $LOGS/install.log"; exit 1; }
done
run fmt cargo fmt --check
# Beside the Rust tests: it needs little of the processor, and no port. It is counted here, since a shell of its own runs it.
ASKED=$((ASKED + 1))
result_of npm env CI=1 npm test & # `CI`: a missing rust-analyzer fails instead of being skipped.
BESIDE=$!
run clippy cargo clippy -q --workspace --all-targets -- -D warnings
run clippy-features cargo clippy -q --workspace --all-targets --all-features -- -D warnings
run rust cargo test -q --workspace
run features cargo test -q -p inertia-rsc --all-features
run release-markup env INERTIA_RSC_QUICK=false cargo test -q -p prop-cases
wait
BESIDE=
run rsx-fmt node js/dist/props/cli.js fmt --check $RSX
for editor in editors/*/; do
  [ -f "$editor/package.json" ] || continue
  extension=editor-$(basename "$editor")
  run "$extension-install" npm --prefix "$editor" ci --no-audit --no-fund
  run "$extension" npm --prefix "$editor" test
  [ -f "$editor/Cargo.toml" ] || continue # The one for Zed is written in Rust.
  run "$extension-fmt" cargo fmt --check --manifest-path "$editor/Cargo.toml"
  run "$extension-clippy" cargo clippy -q --release --locked --target wasm32-wasip2 --manifest-path "$editor/Cargo.toml" -- -D warnings
done
for app in $EXAMPLES; do page $app env MODE=production BROWSER=chromium examples/$app/run.sh; done
page starter tests/starter/run.sh
if [ $SET = full ]; then
  for app in fresh-app readme registry; do page $app tests/$app/run.sh; done
  for app in $EXAMPLES; do page $app-development env MODE=development BROWSER=chromium examples/$app/run.sh; done
  for browser in webkit firefox; do
    for app in $EXAMPLES; do page $app-$browser env MODE=production BROWSER=$browser examples/$app/run.sh; done
  done
fi

PASSED=$(grep -c '^passed' $RESULTS)
FAILED=$(grep -c '^FAILED' $RESULTS)
# A test without a result has not passed.
all_passed() { [ "$PASSED" -eq "$ASKED" ] && [ "$FAILED" -eq 0 ]; }
SUMMARY="$PASSED of $ASKED passed, in $((($(date +%s) - STARTED) / 60)) minutes on $(uname -sm)"
echo "$SET: $SUMMARY"
[ -s $LOGS/stopped ] && exit 1
if [ "$POST" ]; then
  unchanged || { echo "The files changed during the run: nothing is recorded."; exit 1; }
  STATE=failure
  ! all_passed || STATE=success
  gh api "repos/{owner}/{repo}/statuses/$COMMIT" --silent -f state=$STATE -f context="tests outside GitHub, $SET" -f description="$SUMMARY" || exit 1
fi
all_passed
