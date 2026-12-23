#!/usr/bin/env bash
# Fails when a gateway copies something of 8 KiB or more for each request. Its requests' futures take up to 30 KB, and
# whether the compiler builds one in its box or copies it there depends on the whole program (#2079).
# Runs in the bench image of deploy/gateway.Dockerfile, beside the development stack.
set -euo pipefail

[[ $# -eq 1 && -x "$1" ]] || { echo "usage: count-copies.sh GATEWAY" >&2; exit 2; }
gateway="$(realpath "$1")"
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

cc -O2 -fno-builtin -shared -fPIC -o "$work/copies.so" "$here/copies.c"
cat > "$work/gateway" <<EOF
#!/bin/sh
[ "\$1" = serve ] && export LD_PRELOAD="$work/copies.so" COPIES_FROM=8192 COPIES_OUT="$work/copies"
exec "$gateway" "\$@"
EOF
chmod +x "$work/gateway"

# With request logs on and again without: each gateway starts, sets up and answers all the requests.
copied() {
  rm -f "$work/copies"
  kaeso-bench record --gateway "$work/gateway" --kinds "$1" --requests "$2" --out "$work/out" 2> "$work/said" || { cat "$work/said" >&2; exit 1; }
  [[ -s "$work/copies" ]] || { echo "::error::The gateway wrote no count of its copies" >&2; exit 1; }
  awk '{ sum += $1 } END { print sum }' "$work/copies"
}

failed=0
for kind in chat messages-stream responses-stream; do
  few="$(copied "$kind" 500)"
  many="$(copied "$kind" 2500)"
  # What a start copies is in both, so the difference is what 2 × 2,000 requests copy.
  echo "$kind: $((many - few)) copies of 8 KiB or more for 4000 requests"
  # Every start makes some, so none at all means that the gateway's copies aren't seen.
  if ((few == 0)); then
    echo "::error::The counter sees no copies of this gateway"
    exit 1
  fi
  if (((many - few) * 4 >= 4000)); then failed=1; fi
done
if ((failed)); then
  echo "::error::Something of 8 KiB or more is copied for each request, most likely a future on its way into its box: see in_box in crates/kaeso-server/src/model_api/mod.rs"
  exit 1
fi
