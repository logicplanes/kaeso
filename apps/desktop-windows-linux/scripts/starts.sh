#!/usr/bin/env bash
set -euo pipefail

if [ "$#" -ne 1 ]; then
  echo "Usage: starts.sh <command of the app>" >&2
  exit 2
fi

home="$(mktemp -d)"
log="$home/app.log"
# A session of its own, so the cleanup reaches the app's web and GPU processes too: they keep
# writing the shader cache under $home for a moment after the app itself is gone.
XDG_DATA_HOME="$home/data" XDG_CONFIG_HOME="$home/config" XDG_CACHE_HOME="$home/cache" setsid "$1" > "$log" 2>&1 &
app=$!

running() {
  ps -o stat= -s "$app" 2>/dev/null | grep -q '^[^Z]'
}

stop() {
  pkill -TERM -s "$app" 2>/dev/null || true
  for _ in $(seq 1 50); do
    running || break
    sleep 0.1
  done
  pkill -KILL -s "$app" 2>/dev/null || true
  for _ in $(seq 1 20); do
    running || break
    sleep 0.1
  done
  # The check's outcome is already decided; leftovers in a temporary directory don't change it.
  rm -rf "$home" 2>/dev/null || echo "warning: $home could not be removed" >&2
}
trap stop EXIT

for _ in $(seq 1 60); do
  if ! kill -0 "$app" 2>/dev/null; then
    echo "error: $1 stopped before it showed a window:" >&2
    cat "$log" >&2
    exit 1
  fi
  if xwininfo -root -tree 2>/dev/null | grep -q '"Kaeso"'; then
    echo "$1 shows its window"
    exit 0
  fi
  sleep 0.5
done

echo "error: $1 showed no window within 30 seconds:" >&2
cat "$log" >&2
exit 1
