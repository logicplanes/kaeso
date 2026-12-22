#!/usr/bin/env bash
# Records the profile a release's gateway is built with, for this checkout on this machine's architecture: builds the
# gateway so that it counts what it runs, puts it in front of the mock provider and sends it every kind of request
# (crates/kaeso-bench/src/workload.rs). Needs Docker with Compose; two optimized builds take most of the time.
set -euo pipefail

if [[ $# -lt 1 || "$1" == -* ]]; then
  echo "usage: record-gateway-profile.sh OUT [--requests N]" >&2
  exit 2
fi
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
mkdir -p "$1"
out="$(cd "$1" && pwd)"
shift

image=kaeso-gateway-recorder
docker build -f "$root/deploy/gateway.Dockerfile" --target recorder --build-arg PROFILE=dist --build-arg PGO=record -t "$image" "$root"

compose=(docker compose -f "$root/deploy/compose.dev.yaml")
stores=(postgres clickhouse valkey)
"${compose[@]}" up --detach --wait "${stores[@]}"
# A network of its own without a way out: the recording talks to the three stores and to itself.
network="kaeso-recording-$$"
docker network create --internal "$network" >/dev/null
connected=()
leave() {
  for container in "${connected[@]}"; do docker network disconnect --force "$network" "$container" || true; done
  docker network rm "$network" >/dev/null || true
}
trap leave EXIT
for store in "${stores[@]}"; do
  container="$("${compose[@]}" ps --quiet "$store")"
  docker network connect --alias "$store" "$network" "$container"
  connected+=("$container")
done
docker run --rm --network "$network" --user "$(id -u):$(id -g)" --cap-drop ALL --security-opt no-new-privileges \
  --env KAESO_TEST_POSTGRES_URL=postgres://kaeso:kaeso@postgres:5432/kaeso \
  --env KAESO_TEST_CLICKHOUSE_URL=http://kaeso:kaeso@clickhouse:8123 \
  --env KAESO_TEST_VALKEY_URL=redis://valkey:6379 \
  --volume "$out:/out" "$image" /out "$@"
echo "Recorded $out/profile/gateway.profdata. A gateway is built with it by:"
echo "  docker build -f deploy/gateway.Dockerfile --build-arg PROFILE=dist --build-arg PGO=$(sed -n 's/^sha256=//p' "$out/profile/gateway-profile.txt") --build-context profile=$out/profile ."
