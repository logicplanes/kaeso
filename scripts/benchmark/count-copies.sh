#!/usr/bin/env bash
# Fails when a gateway copies something of more than 16 KiB for each request. Its requests' futures take up to 30 KB, and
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
[ "\$1" = serve ] && export LD_PRELOAD="$work/copies.so" COPIES_FROM=16385 COPIES_OUT="$work/copies"
exec "$gateway" "\$@"
EOF
chmod +x "$work/gateway"

# More than 16 KiB, since a new connection's future takes 8.5 KB and some streams open one, and TLS reads up to 16 KiB.
# With request logs on and again without: each gateway starts, sets up and answers all the requests.
copied() {
  rm -f "$work/copies"
  kaeso-bench record --gateway "$work/gateway" --kinds "$1" --requests "$2" --out "$work/out" 2> "$work/said" || { cat "$work/said" >&2; exit 1; }
  # Every start makes some, so none at all means that the gateway's copies aren't seen.
  [[ -s "$work/copies" ]] || { echo "::error::The counter sees no copies of this gateway" >&2; exit 1; }
  mv "$work/copies" "$3"
}

failed=0
for kind in chat messages-stream responses-stream; do
  copied "$kind" 500 "$work/few"
  copied "$kind" 2500 "$work/many"
  # A future always has the same size, while buffers that grow are copied at many. What a start copies is in both runs,
  # so a size with at least 1,000 more copies for 2 × 2,000 more requests belongs to the requests, those with request
  # logs, those without or both.
  found="$(awk 'NR == FNR { count[$1] -= $2; next } { count[$1] += $2 } END { for (size in count) if (count[size] >= 1000) print "  " count[size] " × " size " bytes" }' \
    "$work/few" "$work/many")"
  if [[ -n "$found" ]]; then
    printf '%s: copied by 4000 requests\n%s\n' "$kind" "$found"
    failed=1
  else
    echo "$kind: nothing of more than 16 KiB is copied for each request"
  fi
done
if ((failed)); then
  echo "::error::A gateway copies the sizes above for each request, most likely futures on their way into their boxes: see in_box in crates/kaeso-server/src/model_api/mod.rs"
  exit 1
fi
