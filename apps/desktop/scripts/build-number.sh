#!/usr/bin/env bash
set -euo pipefail

# Sparkle offers an update when the feed's build number is higher than the app's. A number taken from the
# version grows with every release and needs no counter that could restart: major, minor and patch take
# two digits each above the last two, which hold a release candidate's number, or 99 for the release itself.
version="${1:-}"
if [[ ! "$version" =~ ^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(-rc\.([1-9][0-9]*))?$ ]]; then
  echo "error: $version is not a version like 1.4.0 or 1.4.0-rc.2." >&2
  exit 1
fi
major="${BASH_REMATCH[1]}"
minor="${BASH_REMATCH[2]}"
patch="${BASH_REMATCH[3]}"
rc="${BASH_REMATCH[5]:-}"
candidate="${rc:-99}"
if ((minor > 99 || patch > 99)) || [[ -n "$rc" && "$rc" -gt 98 ]]; then
  echo "error: $version doesn't fit the build number: minor and patch go up to 99, a release candidate up to 98." >&2
  exit 1
fi
echo $((major * 1000000 + minor * 10000 + patch * 100 + candidate))
