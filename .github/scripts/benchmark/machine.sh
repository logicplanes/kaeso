#!/usr/bin/env bash
# Runs on the benchmark machine: builds kaeso-bench from two release tags and runs them in turn, A B A B …,
# each on fresh databases. It holds no secret and talks to nothing but public package, crate and image hosts.
set -euo pipefail

usage() {
  echo "usage: machine.sh <repository URL> <version> <commit> <baseline> <baseline commit> <rounds> <full|smoke> <work dir>" >&2
  exit 2
}
[[ $# -eq 8 ]] || usage
repo="$1" version="$2" commit="$3" baseline="$4" baseline_commit="$5" rounds="$6" mode="$7" work="$8"
semver='^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(-[0-9A-Za-z-]+(\.[0-9A-Za-z-]+)*)?$'
[[ "$repo" =~ ^https://github\.com/[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$ ]] || usage
[[ "$version" =~ $semver && "$baseline" =~ $semver ]] || usage
[[ "$commit" =~ ^[0-9a-f]{40}$ && "$baseline_commit" =~ ^[0-9a-f]{40}$ ]] || usage
[[ "$rounds" =~ ^[1-9]$ ]] || usage
[[ "$mode" == full || "$mode" == smoke ]] || usage
[[ "$work" =~ ^[A-Za-z0-9_.-]+$ ]] || usage

mkdir -p "$work"
work="$(cd "$work" && pwd)"
exec >>"$work/machine.log" 2>&1
trap 'echo "$?" > "$work/machine.exit"' EXIT
export PATH="$HOME/.cargo/bin:$PATH"
for tool in git docker cargo rustup cc jq lscpu; do
  command -v "$tool" >/dev/null || { echo "machine.sh: $tool is missing"; exit 1; }
done
mkdir -p "$work/out/runs" "$work/bin"
cd "$work"

echo "machine.sh: checking out v$version and v$baseline"
[[ -d src ]] || git clone --quiet --filter=blob:none --no-checkout "$repo.git" src
for side in version baseline; do
  if [[ "$side" == version ]]; then v="$version" c="$commit"; else v="$baseline" c="$baseline_commit"; fi
  tagged="$(git -C src rev-parse "refs/tags/v$v^{commit}")"
  if [[ "$tagged" != "$c" ]]; then
    echo "machine.sh: v$v points at $tagged, not at $c, the commit its release names"
    exit 1
  fi
  [[ -d "$side" ]] || git -C src worktree add --quiet --detach "../$side" "$c"
done

compose=(docker compose --project-name kaeso-bench -f "$work/version/deploy/compose.dev.yaml")
services=(postgres clickhouse valkey)
"${compose[@]}" pull --quiet "${services[@]}"

export CARGO_TARGET_DIR="$work/target" CARGO_INCREMENTAL=0 CARGO_TERM_COLOR=never SQLX_OFFLINE=true
if [[ "$mode" == full ]]; then
  build=(--release) profile=release bench=()
else
  export CARGO_PROFILE_DEV_DEBUG=0
  build=() profile=debug bench=(--smoke)
fi
for side in baseline version; do
  echo "machine.sh: building $side"
  # rustup before 1.28 installs the toolchain file's channel on `rustup show`; later ones on `rustup toolchain install`.
  (cd "$side" && { rustup toolchain install 2>/dev/null || rustup show >/dev/null; } && cargo build --locked "${build[@]}" -p kaeso-bench)
  cp "$CARGO_TARGET_DIR/$profile/kaeso-bench" "bin/$side"
done

ulimit -n 65536 2>/dev/null || ulimit -n "$(ulimit -Hn)"
for round in $(seq 1 "$rounds"); do
  for side in version baseline; do
    out="$work/out/runs/$side-$round"
    mkdir -p "$out"
    echo "machine.sh: round $round, $side"
    "${compose[@]}" down --volumes --remove-orphans
    "${compose[@]}" up --detach --wait "${services[@]}"
    set +e
    (cd "$side" && "$work/bin/$side" "${bench[@]}" --out "$out") >"$out/stdout.log" 2>&1
    echo "$?" >"$out/exit"
    set -e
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
  '{cpu: $cpu, kernel: $kernel, docker: $docker, os: $os, cores: $cores, memory_bytes: $memory}' >"$work/out/machine.json"
echo "machine.sh: done"
