#!/bin/sh
# Builds the container of the gallery and runs its browser checks against it. Needs Docker and about 10 GB of free disk.
#
#   deploy/check.sh
set -e
cd "$(dirname "$0")/.."
NAME=inertia-rsc-check
fail() { echo "FAIL  $1" >&2; exit 1; }

# The browser checks run here, and use the packages of two examples.
node scripts/example-packages.mjs
mkdir -p target
[ -d examples/gallery/node_modules ] || (cd examples/gallery && npm ci --no-audit --no-fund)

docker build -f deploy/Dockerfile --build-arg APP=examples/gallery --build-arg BIN=gallery -t "$NAME" .
docker image inspect -f 'The image has {{.Size}} bytes.' "$NAME"

# shellcheck disable=SC2016
docker run --rm "$NAME" sh -c '
  ! command -v cargo && ! command -v rustc && ! command -v cc && [ "$(id -u)" != 0 ] && [ -z "$(find /app \( -name "*.rs" -o -name "*.rsx" -o -name "*.tsx" -o -name .env -o -name node_modules \) -print)" ]
' || fail 'the image has a compiler, source files, a .env or node_modules, or runs as root'
echo 'ok    the image has only what a server needs'

KEY=$(docker run --rm "$NAME" ./app key:generate --show | grep -o 'base64:.*')
trap 'docker logs "$NAME" 2>&1 | tail -n 60; docker rm -f "$NAME" "$NAME-nginx" > /dev/null 2>&1' EXIT # First: a start that fails leaves a container too.
docker run -d --name "$NAME" -p 8000:8000 -e APP_KEY="$KEY" -e APP_URL=http://localhost:8000 "$NAME" > /dev/null
healthy() {
  tries=0
  until [ "$(docker inspect -f '{{.State.Health.Status}}' "$NAME")" = healthy ]; do
    tries=$((tries + 1)); [ "$tries" -lt 60 ] || fail 'the app does not answer at /up'
    sleep 1
  done
}
healthy
echo 'ok    the app answers at /up'

# Every process whose first word is `node`. What the checks see after this comes from new ones.
docker exec "$NAME" sh -c 'for at in /proc/[0-9]*; do case $(tr "\0" " " < "$at/cmdline" 2> /dev/null) in "node bootstrap"*) kill -9 "${at#/proc/}";; esac; done; true'
sleep 5
docker logs "$NAME" 2>&1 | grep -q 'is started again' || fail 'Node was not started again'
echo 'ok    Node is started again'
# As docs/deploying.md says it.
[ "$(docker exec "$NAME" node -e "fetch('http://127.0.0.1:13714/health').then(({ status }) => console.log(status))")" = 200 ] || fail 'Node does not answer in the container'
echo 'ok    Node can be asked from outside'

STATUS=0
for suite in ${SUITES:-parts outside pictures stored gallery instant cdn}; do node "examples/gallery/e2e/$suite.mjs" || STATUS=1; done

# The server for HTTPS, without HTTPS. With the host in the address and not that of `proxy_pass`, or the app answers 400.
sed -e 's/listen 80;/listen 8080;/' -e 's/example\.com/localhost/' deploy/nginx.conf > target/nginx.conf
docker run -d --name "$NAME-nginx" --network host -v "$PWD/target/nginx.conf:/etc/nginx/conf.d/default.conf:ro" nginx:stable-alpine > /dev/null
sleep 3
node deploy/proxied.mjs || { docker logs "$NAME-nginx" 2>&1 | tail -n 20; STATUS=1; }

docker stop -t 30 "$NAME" > /dev/null
[ "$(docker inspect -f '{{.State.ExitCode}}' "$NAME")" = 0 ] || fail 'the container did not end by itself when it was asked to'
echo 'ok    it ends when it is asked to'
exit "$STATUS"
