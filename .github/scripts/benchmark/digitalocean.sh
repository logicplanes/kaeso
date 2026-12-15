# shellcheck shell=bash
# Sourced by the Benchmark workflow. The token goes to curl on standard input, never on a command line, into the
# environment of a child process or into a file.
export -n DIGITALOCEAN_TOKEN

# digitalocean METHOD PATH OUT [BODY]: writes the answer to OUT and fails on any status but 2xx.
digitalocean() {
  set +x
  local method="$1" path="$2" out="$3" body="${4:-}" status
  local args=(--silent --show-error --max-time 60 --request "$method" --header @- --header "Content-Type: application/json" --output "$out" --write-out "%{http_code}")
  [[ -n "$body" ]] && args+=(--data-binary "@$body")
  # Only reads and deletes are retried: a repeated create would make a second droplet.
  [[ "$method" == GET || "$method" == DELETE ]] && args+=(--retry 4 --retry-delay 5 --retry-all-errors)
  status="$(printf 'Authorization: Bearer %s\n' "$DIGITALOCEAN_TOKEN" | curl "${args[@]}" "https://api.digitalocean.com/v2/$path")" || status=000
  if [[ ! "$status" =~ ^2[0-9][0-9]$ ]]; then
    local message
    message="$(jq -r '.message // empty' "$out" 2>/dev/null | tr -cd 'A-Za-z0-9 .,:;()/_-' | head -c 300)"
    echo "::error::DigitalOcean answered $method /v2/${path%%\?*} with $status${message:+: $message}"
    return 1
  fi
}
