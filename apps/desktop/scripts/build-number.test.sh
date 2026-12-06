#!/usr/bin/env bash
set -euo pipefail

number="$(dirname "${BASH_SOURCE[0]}")/build-number.sh"
failed=0

expect() {
  local got
  got="$("$number" "$1" 2>/dev/null)" || got="refused"
  if [[ "$got" != "$2" ]]; then
    echo "build-number.sh $1: expected $2, got $got" >&2
    failed=1
  fi
}

expect 0.7.8 70899
expect 0.7.8-rc.1 70801
expect 0.7.8-rc.98 70898
expect 1.0.0 1000099
expect 12.34.56 12345699
expect 0.7.8-rc.99 refused
expect 0.7.100 refused
expect 0.100.0 refused
expect 0.7.8-beta.1 refused
expect 0.7.8-rc.0 refused
expect 0.7 refused
expect "" refused

previous=0
for version in 0.7.5-rc.9 0.7.5-rc.10 0.7.5 0.7.6-rc.1 0.7.6 0.7.10 0.8.0-rc.1 0.8.0 0.99.99 1.0.0-rc.1 1.0.0; do
  build="$("$number" "$version")"
  if ((build <= previous)); then
    echo "build-number.sh $version gives $build, not more than the release before ($previous)" >&2
    failed=1
  fi
  previous="$build"
done

exit "$failed"
