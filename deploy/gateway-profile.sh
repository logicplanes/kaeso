#!/usr/bin/env bash
# Builds the gateway with a recorded profile, for gateway.Dockerfile. PGO says how:
#   empty or none  a plain build, as every build but a release's is
#   record         a gateway that records a profile as it runs
#   a SHA-256      the profile in /profile with this checksum, recorded for this source
# rustc only warns when a profile doesn't fit, so everything that could leave it unused stops the build here.
set -euo pipefail

self="$(realpath "${BASH_SOURCE[0]}")"
mode="${PGO:-none}"
profile="${KAESO_PROFILE_DIR:-/profile}"
matched="${KAESO_PROFILE_MATCHED:-/var/tmp/gateway-profile-matched}"
# Of the functions the recording ran, the share the build has to find again, in percent. The source, compiler and
# flags are the same, so it finds all of them.
least=95

die() {
  echo "gateway-profile: $*" >&2
  exit 1
}

target() { rustc -vV | sed -n 's/^host: //p'; }

tool() { echo "$(rustc --print target-libdir)/../bin/llvm-profdata"; }

# What a profile is recorded for: it fits no other source, compiler, architecture or Cargo profile.
identity() {
  local source
  source="$(cd "$1" && find Cargo.toml Cargo.lock .sqlx crates -type f -print0 | LC_ALL=C sort -z | xargs -0 sha256sum | sha256sum | cut -d' ' -f1)"
  echo "source=$source"
  echo "compiler=$(rustc -vV | sed -n 's/^\(rustc \|LLVM version: \)/\1/p' | paste -sd ' ' -)"
  echo "target=$(target)"
  echo "profile=${PROFILE:-release}"
}

# The names of the functions a profile saw run, one a line, without the file a local function's name starts with.
executed() {
  "$(tool)" merge --text -o - "$1" | awk '
    /^# Func Hash:$/ { name = last }
    /^#/ { counters = /^# Counter Values:$/; next }
    /^$/ { counters = 0; next }
    counters && $0 != "0" { print name; counters = 0 }
    { last = $0 }' | sed 's/^[^;]*;//' | LC_ALL=C sort -u
}

verify() {
  case "$mode" in
    none)
      if [[ "${PROFILE:-}" == dist && -z "${PGO:-}" ]]; then
        die "PROFILE=dist builds a release's gateway, which needs a recorded profile: pass PGO and the profile, or PGO=none to do without"
      fi
      ;;
    record) ;;
    *)
      [[ "$mode" =~ ^[0-9a-f]{64}$ ]] || die "PGO is none, record or a profile's SHA-256, not $mode"
      [[ -s "$profile/gateway.profdata" ]] || die "there is no recorded profile in $profile"
      [[ "$(sha256sum < "$profile/gateway.profdata")" == "$mode  -" ]] || die "gateway.profdata isn't the profile with the SHA-256 $mode"
      grep -qxF "sha256=$mode" "$profile/gateway-profile.txt" || die "gateway-profile.txt describes another profile"
      local now
      now="$(identity "$1")"
      if ! diff <(echo "$now") <(grep -E '^(source|compiler|target|profile)=' "$profile/gateway-profile.txt") >&2; then
        die "the profile was recorded for something else than this build (above, < this build, > the profile)"
      fi
      ;;
  esac
}

# A call on arm64 reaches 128 MB. For one that goes further the linker writes a stub, and it puts the stubs behind
# each 127 MB of code, so with many of them the last lie out of reach: "relocation truncated to fit:
# R_AARCH64_CALL26". The gateway that records counts every branch it takes, which makes it about twice as large as the
# one a release ships, and it passed that limit first. In groups of 64 MB every call reaches its stub, however large
# the program gets. If a build without a recording ever stops with the same error, it needs the same option; `check`
# writes how large each build's code is.
arm64_stubs=-Clink-arg=-Wl,--stub-group-size=67108864

run() {
  case "$mode" in
    none) exec "$@" ;;
    record)
      flags=-Cprofile-generate=/nonexistent
      if [[ "$(target)" == aarch64-* ]]; then flags+=" $arm64_stubs"; fi
      ;;
    *)
      flags="-Cprofile-use=$profile/gateway.profdata -Cllvm-args=-pgo-view-counts=text"
      mkdir -p "$matched"
      export RUSTC_WRAPPER="$self"
      ;;
  esac
  # With a target named, the flags stay away from build scripts and macros, which run while the gateway builds.
  CARGO_BUILD_TARGET="$(target)"
  export CARGO_BUILD_TARGET RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }$flags"
  "$@"
  if [[ -d "target/$CARGO_BUILD_TARGET/$PROFILE" ]]; then
    mkdir -p "target/$PROFILE"
    find "target/$CARGO_BUILD_TARGET/$PROFILE" -maxdepth 1 -type f -executable -exec cp -t "target/$PROFILE" {} +
  fi
}

# rustc, with the counts LLVM prints for every function it found in the profile kept as a list of names. Its other
# file descriptors stay as they are: cargo's jobserver is two of them.
compile() {
  local out filtered filter status=0
  out="$(mktemp "$matched/XXXXXXXX")"
  exec {filtered}> >(
    exec awk -v out="$out" '
      /^pgo-view-counts: / { print $2 > out; next }
      /^block-frequency-info: / || /^ - .*: float = / || /^$/ { next }
      { print; fflush() }' >&2
  )
  filter=$!
  "$@" 2>&"$filtered" {filtered}>&- || status=$?
  exec {filtered}>&-
  wait "$filter"
  return "$status"
}

# How much code a build has, of the 128 MB a call on arm64 reaches without a stub.
size_of_code() {
  local code gateway="target/$PROFILE/kaeso-instance"
  [[ -f "$gateway" ]] || return 0
  code="$(size -A -d "$gateway" | awk '$1 == ".text" { print $2 }')"
  echo "gateway-profile: the gateway's code (PGO=$mode) takes $((code / 1048576)) of the 128 MB a call on arm64 reaches"
}

# The model catalogue is the largest thing in the gateway besides its code, and a second copy of it goes unnoticed.
catalogue_once() {
  local copies gateway="target/$PROFILE/kaeso-instance" catalogue=crates/kaeso-core/data/kpmr.json
  [[ -f "$gateway" ]] || return 0
  copies="$({ grep -aoF -- "$(head -c 100 "$catalogue")" "$gateway" || true; } | wc -l)"
  ((copies == 1)) || die "the gateway holds the model catalogue $copies times instead of once: use kpmr::EMBEDDED, and keep it a static"
}

check() {
  size_of_code
  catalogue_once
  if [[ "$mode" == none || "$mode" == record ]]; then return; fi
  rustup component add llvm-tools
  local ran found share
  executed "$profile/gateway.profdata" > "$matched/executed"
  ran="$(wc -l < "$matched/executed")"
  find "$matched" -type f ! -name executed -exec cat {} + | LC_ALL=C sort -u > "$matched/found"
  found="$(LC_ALL=C comm -12 "$matched/executed" "$matched/found" | wc -l)"
  ((ran > 0)) || die "the profile saw no function run"
  share=$((found * 100 / ran))
  echo "gateway-profile: $found of the $ran functions the recording ran are built with their counts ($share%)"
  ((share >= least)) || die "less than $least% of the profile fits this build"
  rm -rf "$matched"
}

# Runs the gateway built with PGO=record through its recording and writes the profile into a folder.
record() {
  local out="$1" bin="${KAESO_RECORDED_GATEWAY:-/usr/local/bin/kaeso-instance}" ran
  shift
  mkdir -p "$out/profile" "$out/raw"
  LLVM_PROFILE_FILE="$(realpath "$out/raw")/%p-%m.profraw" kaeso-bench record --gateway "$bin" --out "$out/requests" "$@"
  "$(tool)" merge -o "$out/profile/gateway.profdata" "$out"/raw/*.profraw
  rm -rf "$out/raw"
  ran="$(executed "$out/profile/gateway.profdata" | wc -l)"
  ((ran >= 10000)) || die "the recording ran only $ran functions of the gateway"
  {
    cat "${KAESO_RECORDED_IDENTITY:-/usr/local/share/gateway-profile.txt}"
    echo "functions=$ran"
    echo "sha256=$(sha256sum < "$out/profile/gateway.profdata" | cut -d' ' -f1)"
  } > "$out/profile/gateway-profile.txt"
  cat "$out/profile/gateway-profile.txt"
}

case "${1:-}" in
  identity | verify | record) "$@" ;;
  check) check ;;
  cargo) run "$@" ;;
  *rustc) compile "$@" ;;
  *) die "usage: gateway-profile.sh identity|verify SOURCE | cargo … | check | record OUT" ;;
esac
