# shellcheck shell=sh
# For run.sh: `wait_for 8000 "$APP"` waits until the port answers, and stops when a process it depends on has ended.
wait_for() {
  port=$1; shift
  tries=0
  until nc -z localhost "$port" 2>/dev/null; do
    for process in "$@"; do
      kill -0 "$process" 2>/dev/null || { echo "FAIL  a server ended before port $port answered"; exit 1; }
    done
    tries=$((tries + 1))
    [ $tries -lt 1500 ] || { echo "FAIL  nothing answers on port $port after five minutes"; exit 1; }
    sleep 0.2
  done
}
