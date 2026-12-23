#!/usr/bin/env bash
# The release benchmark: measures the published gateway images of two releases on this machine with one kaeso-bench,
# built from this checkout, in turn, A B B A A B, each run on fresh databases, then writes benchmark.json and
# benchmark.md into the out directory.
# It needs no GitHub token; it reads the public repository and its releases' release.json.
set -euo pipefail

usage() {
  cat >&2 <<'EOF'
usage: run.sh --version X.Y.Z --out DIR [--baseline X.Y.Z] [--rounds N] [--smoke] [--work DIR]
              [--repository URL] [--size SLUG] [--region SLUG] [--image SLUG]
EOF
  exit 2
}

version="" baseline="" out="" rounds=3 mode=full work=/var/tmp/kaeso-bench
repository=https://github.com/logicplanes/kaeso size=unknown region=unknown image=unknown
while [[ $# -gt 0 ]]; do
  case "$1" in
    --version) version="${2:-}"; shift 2 ;;
    --baseline) baseline="${2:-}"; shift 2 ;;
    --out) out="${2:-}"; shift 2 ;;
    --rounds) rounds="${2:-}"; shift 2 ;;
    --smoke) mode=smoke; shift ;;
    --work) work="${2:-}"; shift 2 ;;
    --repository) repository="${2:-}"; shift 2 ;;
    --size) size="${2:-}"; shift 2 ;;
    --region) region="${2:-}"; shift 2 ;;
    --image) image="${2:-}"; shift 2 ;;
    *) usage ;;
  esac
done
semver='^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(-[0-9A-Za-z-]+(\.[0-9A-Za-z-]+)*)?$'
slug='^[a-z0-9][a-z0-9-]{0,62}$'
[[ "$version" =~ $semver && -n "$out" ]] || usage
[[ -z "$baseline" || "$baseline" =~ $semver ]] || usage
[[ "$rounds" =~ ^[1-9]$ ]] || usage
[[ "$repository" =~ ^https://github\.com/[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$ ]] || usage
[[ ("$size" == unknown || "$size" =~ $slug) && ("$region" == unknown || "$region" =~ $slug) && ("$image" == unknown || "$image" =~ $slug) ]] || usage

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
report="$root/scripts/benchmark.mjs"
mkdir -p "$out" "$work"
out="$(cd "$out" && pwd)"
rm -rf "$out/runs" "$out/try-version" "$out/try-baseline" "$out/plan.json" "$out/machine.json" "$out/benchmark.json" "$out/benchmark.md" "$out/run.log"
work="$(cd "$work" && pwd)"
exec > >(tee -a "$out/run.log") 2>&1
say() { echo "run.sh: $*"; }

export DEBIAN_FRONTEND=noninteractive
declare -A packages=([git]=git [curl]=curl [jq]=jq [docker]=docker.io [node]=nodejs [lscpu]=util-linux)
missing=()
for tool in "${!packages[@]}"; do command -v "$tool" >/dev/null || missing+=("${packages[$tool]}"); done
docker compose version >/dev/null 2>&1 || missing+=(docker-compose-v2)
docker buildx version >/dev/null 2>&1 || missing+=(docker-buildx)
if [[ ${#missing[@]} -gt 0 ]]; then
  if [[ "$(id -u)" != 0 ]]; then
    say "missing ${missing[*]}; install them or run as root on a fresh Ubuntu 24.04 machine"
    exit 1
  fi
  say "installing ${missing[*]}"
  apt-get -o DPkg::Lock::Timeout=600 update -q
  apt-get -o DPkg::Lock::Timeout=600 install -y -q --no-install-recommends "${missing[@]}"
fi
if ! docker info >/dev/null 2>&1 && [[ "$(id -u)" == 0 ]]; then systemctl start docker; fi

if [[ -z "$baseline" ]]; then
  git ls-remote --tags "$repository.git" 'refs/tags/v*' >"$work/tags"
  baseline="$(node "$report" previous --version "$version" --tags "$work/tags")"
fi
say "measuring $version against $baseline, $rounds rounds, $mode"

src="$work/src"
rm -rf "$src"
mkdir -p "$src"
declare -A commit=() published=()
for side in version baseline; do
  if [[ "$side" == version ]]; then v="$version"; else v="$baseline"; fi
  # Two commits deep: release.json names the tag's parent when the tag is the "Release X.Y.Z" commit.
  git clone --quiet --depth 2 --branch "v$v" --single-branch "$repository.git" "$src/$side"
  curl -fsSL --retry 3 -o "$work/release-$side.json" "$repository/releases/download/v$v/release.json"
  commit[$side]="$(node "$report" source --version "$v" --dir "$src/$side" --manifest "$work/release-$side.json")"
  published[$side]="$(node "$report" image --manifest "$work/release-$side.json")"
  say "v$v is ${commit[$side]}, ${published[$side]}"
done
order_json="$(node "$report" order --rounds "$rounds")"
mapfile -t order < <(jq -r '.[]' <<<"$order_json")
jq -n --arg version "$version" --arg vc "${commit[version]}" --arg baseline "$baseline" --arg bc "${commit[baseline]}" --argjson rounds "$rounds" \
  --argjson order "$order_json" --arg vi "${published[version]}" --arg bi "${published[baseline]}" \
  --arg driver "$(git -C "$root" rev-parse HEAD 2>/dev/null || echo unknown)" \
  '{version: $version, versionCommit: $vc, baseline: $baseline, baselineCommit: $bc, rounds: $rounds, order: $order,
    images: {version: $vi, baseline: $bi}, driver: $driver}' >"$out/plan.json"

compose=(docker compose --project-name kaeso-bench -f "$root/deploy/compose.dev.yaml")
services=(postgres clickhouse valkey)
"${compose[@]}" pull --quiet "${services[@]}"

mkdir -p "$work/gateways" "$work/gateway"
for side in baseline version; do
  docker pull --quiet "${published[$side]}"
  program="$(docker image inspect --format '{{index .Config.Entrypoint 0}}' "${published[$side]}")"
  container="$(docker create "${published[$side]}")"
  docker cp "$container:$program" "$work/gateways/$side"
  docker rm "$container" >/dev/null
done
say "building the load"
bench=kaeso-bench:release-benchmark
docker build --quiet -f "$root/deploy/gateway.Dockerfile" --target bench -t "$bench" "$root"

# The images' programs need a C library as new as the images' own, so they run in the bench image, on the host's network.
load=kaeso-bench-load
trap 'docker rm --force "$load" >/dev/null 2>&1 || true' EXIT
measure() {
  local side="$1" run="$2"
  shift 2
  docker rm --force "$load" >/dev/null 2>&1 || true
  rm -rf "$work/state"
  mkdir -p "$run" "$work/state"
  "${compose[@]}" down --volumes --remove-orphans
  "${compose[@]}" up --detach --wait "${services[@]}"
  # Both releases run from one path and one folder, freshly copied, so neither tells them apart.
  cp "$work/gateways/$side" "$work/gateway/kaeso-instance.next"
  mv -f "$work/gateway/kaeso-instance.next" "$work/gateway/kaeso-instance"
  set +e
  docker run --rm --init --name "$load" --network host --ulimit nofile=65536:65536 --user "$(id -u):$(id -g)" \
    --volume "$work/gateway:/gateway:ro" --volume "$run:/out" --volume "$work/state:/var/lib/kaeso" "$bench" \
    --gateway /gateway/kaeso-instance --gateway-commit "${commit[$side]}" --gateway-profile dist --out /out "$@" >"$run/stdout.log" 2>&1
  echo "$?" >"$run/exit"
  set -e
  for log in "$run/gateway.log" "$run/stdout.log"; do
    if [[ -f "$log" ]]; then tail -c 4194304 "$log" >"$log.tail" && mv "$log.tail" "$log"; fi
  done
}

options=()
if [[ "$mode" == smoke ]]; then options=(--smoke); fi
# At small sizes first: a release this load can't drive stops the run here, not hours later.
for side in baseline version; do
  if [[ "$side" == version ]]; then v="$version"; else v="$baseline"; fi
  say "trying $v"
  try="$out/try-$side"
  measure "$side" "$try" --smoke
  if ! jq -e --arg v "$v" '.kaeso.version == $v and all(.results[]; . != null) and all(.results.checks[]; .passed)' "$try/report.json" >/dev/null 2>&1; then
    for log in "$try/gateway.log" "$try/stdout.log"; do
      if [[ -f "$log" ]]; then echo "--- the end of $log" && tail -n 40 "$log"; fi
    done
    say "$v can't be measured; the end of its logs above says why"
    "${compose[@]}" down --volumes --remove-orphans
    exit 1
  fi
done

declare -A ran=([version]=0 [baseline]=0)
for side in "${order[@]}"; do
  round=$((++ran[$side]))
  say "round $round, $side"
  measure "$side" "$out/runs/$side-$round" "${options[@]}"
done
"${compose[@]}" down --volumes --remove-orphans

jq -n \
  --arg cpu "$(lscpu | sed -n 's/^Model name: *//p' | head -n 1)" \
  --arg kernel "$(uname -r)" \
  --arg docker "$(docker version --format '{{.Server.Version}}')" \
  --arg os "$(sed -n 's/^PRETTY_NAME=//p' /etc/os-release | tr -d '"')" \
  --argjson cores "$(nproc)" \
  --argjson memory "$(awk '/^MemTotal:/ { print $2 * 1024 }' /proc/meminfo)" \
  --arg size "$size" --arg region "$region" --arg image "$image" \
  '{cpu: $cpu, kernel: $kernel, docker: $docker, os: $os, cores: $cores, memory_bytes: $memory, size: $size, region: $region, image: $image}' >"$out/machine.json"

node "$report" report --plan "$out/plan.json" --machine "$out/machine.json" --runs "$out/runs" --out "$out"
say "wrote $out/benchmark.json and $out/benchmark.md"
