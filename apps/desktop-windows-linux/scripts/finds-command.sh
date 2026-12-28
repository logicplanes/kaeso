#!/usr/bin/env bash
# The packaged app asks the kaeso command its package carries: a wrapper in the command's place writes down that it was asked.
set -euo pipefail

if [ "$#" -ne 2 ]; then
  echo "Usage: finds-command.sh <the app> <its kaeso command>" >&2
  exit 2
fi

app="$1"
command="$2"
home="$(mktemp -d)"
asked="$home/asked"
as=()
[ -w "$(dirname "$command")" ] || as=(sudo)
printf '#!/bin/sh\necho "$*" >> "%s"\nexec "%s.own" "$@"\n' "$asked" "$command" > "$home/wrapper"
"${as[@]}" mv "$command" "$command.own"
"${as[@]}" install -m 755 "$home/wrapper" "$command"

XDG_DATA_HOME="$home/data" XDG_CONFIG_HOME="$home/config" XDG_CACHE_HOME="$home/cache" KAESO_CONFIG_DIR="$home/kaeso" \
  setsid "$app" > "$home/app.log" 2>&1 &
session=$!

stop() {
  pkill -KILL -s "$session" 2>/dev/null || true
  "${as[@]}" mv "$command.own" "$command"
}
trap stop EXIT

for _ in $(seq 1 60); do
  if grep -qs '^--json local check$' "$asked"; then
    echo "$app asks $command"
    exit 0
  fi
  sleep 0.5
done

echo "error: $app didn't ask $command within 30 seconds:" >&2
cat "$home/app.log" >&2
exit 1
