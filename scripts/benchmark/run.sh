#!/usr/bin/env bash
# The release benchmark: builds kaeso-bench from two release tags on this machine and runs them in turn,
# A B B A A B, each run on fresh databases, then writes benchmark.json and benchmark.md into the out directory.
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

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
report="$here/../benchmark.mjs"
mkdir -p "$out" "$work"
out="$(cd "$out" && pwd)"
rm -rf "$out/runs" "$out/plan.json" "$out/machine.json" "$out/benchmark.json" "$out/benchmark.md" "$out/run.log"
work="$(cd "$work" && pwd)"
exec > >(tee -a "$out/run.log") 2>&1
say() { echo "run.sh: $*"; }

export PATH="$HOME/.cargo/bin:$PATH" DEBIAN_FRONTEND=noninteractive
declare -A packages=([git]=git [curl]=curl [jq]=jq [cc]=build-essential [cmake]=cmake [pkg-config]=pkg-config
  [docker]=docker.io [rustup]=rustup [node]=nodejs [lscpu]=util-linux)
missing=()
for tool in "${!packages[@]}"; do command -v "$tool" >/dev/null || missing+=("${packages[$tool]}"); done
docker compose version >/dev/null 2>&1 || missing+=(docker-compose-v2)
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
declare -A commit=()
for side in version baseline; do
  if [[ "$side" == version ]]; then v="$version"; else v="$baseline"; fi
  # Two commits deep: release.json names the tag's parent when the tag is the "Release X.Y.Z" commit.
  git clone --quiet --depth 2 --branch "v$v" --single-branch "$repository.git" "$src/$side"
  curl -fsSL --retry 3 -o "$work/release-$side.json" "$repository/releases/download/v$v/release.json"
  commit[$side]="$(node "$report" source --version "$v" --dir "$src/$side" --manifest "$work/release-$side.json")"
  say "v$v is ${commit[$side]}"
done
order_json="$(node "$report" order --rounds "$rounds")"
mapfile -t order < <(jq -r '.[]' <<<"$order_json")
jq -n --arg version "$version" --arg vc "${commit[version]}" --arg baseline "$baseline" --arg bc "${commit[baseline]}" --argjson rounds "$rounds" \
  --argjson order "$order_json" \
  '{version: $version, versionCommit: $vc, baseline: $baseline, baselineCommit: $bc, rounds: $rounds, order: $order}' >"$out/plan.json"

compose=(docker compose --project-name kaeso-bench -f "$src/version/deploy/compose.dev.yaml")
services=(postgres clickhouse valkey)
"${compose[@]}" pull --quiet "${services[@]}"

export CARGO_TARGET_DIR="$work/target" CARGO_INCREMENTAL=0 CARGO_TERM_COLOR=never SQLX_OFFLINE=true
if [[ "$mode" == full ]]; then
  profile=release bench=()
else
  export CARGO_PROFILE_DEV_DEBUG=0
  profile=debug bench=(--smoke)
fi
mkdir -p "$work/bin"
for side in baseline version; do
  say "building $side"
  "$here/build.sh" "$src/$side" "$profile" "$work/bin/$side"
done

# The first request after a pause varies by milliseconds from one request to the next, and the median
# of 5 swung by half between runs of one build, so every release that measures it sends 15.
declare -A paused=()
for side in baseline version; do
  paused[$side]=""
  help="$("$work/bin/$side" --help)"
  if [[ "$mode" == full && "$help" == *--agent-paused-requests* ]]; then paused[$side]=15; fi
done

ulimit -n 65536 2>/dev/null || ulimit -n "$(ulimit -Hn)"
declare -A ran=([version]=0 [baseline]=0)
for side in "${order[@]}"; do
  round=$((++ran[$side]))
  run="$out/runs/$side-$round"
  mkdir -p "$run"
  say "round $round, $side"
  "${compose[@]}" down --volumes --remove-orphans
  "${compose[@]}" up --detach --wait "${services[@]}"
  args=("${bench[@]}")
  if [[ -n "${paused[$side]}" ]]; then args+=(--agent-paused-requests "${paused[$side]}"); fi
  # Both releases run from one path and one folder, freshly copied, so only the build tells them apart.
  cp "$work/bin/$side" "$work/bin/kaeso-bench.next" && mv -f "$work/bin/kaeso-bench.next" "$work/bin/kaeso-bench"
  set +e
  (cd "$work" && "$work/bin/kaeso-bench" "${args[@]}" --out "$run") >"$run/stdout.log" 2>&1
  echo "$?" >"$run/exit"
  set -e
  for log in "$run/gateway.log" "$run/stdout.log"; do
    if [[ -f "$log" ]]; then tail -c 4194304 "$log" >"$log.tail" && mv "$log.tail" "$log"; fi
  done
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
