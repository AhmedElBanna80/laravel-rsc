#!/bin/sh
# Runs the app and its Node process in one container. The container lives as long as the app.
# Without Node pages still come, only without HTML before the scripts run. So when Node ends, it is started again.
(
  trap 'kill "$NODE" 2>/dev/null; exit 0' TERM
  while :; do
    node bootstrap/ssr/app.js & NODE=$!
    wait "$NODE"
    echo "start.sh: Node ended with status $?, and is started again" >&2
    sleep 1 # A broken bundle would otherwise keep the computer busy.
  done
) & NODES=$!

# Before the app starts: the first process of a container does not hear a signal that it has no `trap` for.
STOP="" APP=""
trap 'STOP=1; [ -z "$APP" ] || kill -TERM "$APP"' TERM INT
./app & APP=$!
[ -z "$STOP" ] || kill -TERM "$APP"
wait "$APP"; STATUS=$?
# The signal ends `wait`, while the app still answers the requests that it has. They may need Node.
while kill -0 "$APP" 2>/dev/null; do wait "$APP"; STATUS=$?; done
kill "$NODES" 2>/dev/null
exit "$STATUS"
