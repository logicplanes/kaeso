#!/usr/bin/env bash
set -euo pipefail

if [ "$#" -ne 1 ]; then
  echo "Usage: starts.sh <command of the app>" >&2
  exit 2
fi

home="$(mktemp -d)"
log="$home/app.log"
XDG_DATA_HOME="$home/data" XDG_CONFIG_HOME="$home/config" XDG_CACHE_HOME="$home/cache" "$1" > "$log" 2>&1 &
app=$!
trap 'kill "$app" 2>/dev/null || true; rm -rf "$home"' EXIT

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
