#!/bin/sh
set -eu
for name in KAESO_GATEWAY_UPSTREAM KAESO_CONSOLE_UPSTREAM; do
  eval "value=\${$name:-}"
  if [ -z "$value" ]; then
    echo "kaeso-edge: set $name to the host and port the edge forwards to, such as kaeso-gateway:8080" >&2
    exit 1
  fi
done
# The model API's hostname, without the scheme, a port and a final slash or dot. The gateway checks the
# address itself and says what is wrong with it.
host() {
  printf %s "${1:-}" | tr -d '[:space:]' | tr '[:upper:]' '[:lower:]' | sed -E 's#^[a-z]+://##; s#/$##; s#:[0-9]*$##; s#\.$##'
}
if [ -n "${KAESO_API_URL:-}" ] && [ -z "${KAESO_PUBLIC_URL:-}" ]; then
  echo "kaeso-edge: set KAESO_PUBLIC_URL beside KAESO_API_URL, as for the gateway" >&2
  exit 1
fi
KAESO_EDGE_API_HOST="$(host "${KAESO_API_URL:-}")"
KAESO_EDGE_API_HOST_SITE=none
case "$KAESO_EDGE_API_HOST" in
  '' | "$(host "${KAESO_PUBLIC_URL:-}")") ;;
  *[!a-z0-9._-]*)
    echo "kaeso-edge: KAESO_API_URL must be an address such as https://llm.example.com, other letters in their xn-- form, not \"$KAESO_API_URL\"" >&2
    exit 1
    ;;
  *) KAESO_EDGE_API_HOST_SITE=own ;;
esac
export KAESO_EDGE_API_HOST KAESO_EDGE_API_HOST_SITE
exec caddy run --config /etc/caddy/edge.Caddyfile --adapter caddyfile
