#!/bin/sh
# The licences of Go and of every module a Go binary is built from, taken from the module cache.
# usage: caddy-notices.sh <go binary> > THIRD-PARTY-NOTICES-caddy.txt
set -e
bin="$1"
echo "Caddy and the Go modules it is built from: third-party notices"
echo
echo "Caddy is built with Go and the modules below, each under its own licence, which follows its name."
echo
echo "=== Go $(go env GOVERSION)"
cat "$(go env GOROOT)/LICENSE"
go version -m "$bin" | awk '$1 == "dep" { if (m) print m; m = $2 "@" $3 } $1 == "=>" { m = $2 "@" $3 } END { if (m) print m }' | while read -r mod; do
  dir=$(go mod download -json "$mod" | sed -n 's/^[[:space:]]*"Dir": "\(.*\)",$/\1/p')
  echo
  echo "=== $mod"
  found=
  for f in "$dir"/*; do
    case "$(basename "$f" | tr 'A-Z' 'a-z')" in
      license* | licence* | copying* | notice* | unlicense*)
        if [ -f "$f" ]; then echo "--- $(basename "$f")"; cat "$f"; found=1; fi ;;
    esac
  done
  if [ -z "$found" ]; then echo "$mod publishes no licence file" >&2; exit 1; fi
done
