#!/usr/bin/env bash
# Builds kaeso-bench from one tag's checkout with the Rust toolchain that tag pins, and copies it out.
set -euo pipefail

[[ $# -eq 3 && ("$2" == release || "$2" == debug) ]] || { echo "usage: build.sh SOURCE_DIR release|debug COPY_TO" >&2; exit 2; }
src="$1" profile="$2" to="$3"
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# By name: Ubuntu's rustup 1.26 installs a toolchain file's channel only on `rustup show`, which fails
# without a default once two toolchains are installed, and a default could change what another tag builds with.
toolchain="$(node "$here/../benchmark.mjs" toolchain --dir "$src")"
rustup toolchain install "$toolchain" --profile minimal
build=()
[[ "$profile" == release ]] && build=(--release)
(cd "$src" && cargo "+$toolchain" build --locked "${build[@]}" -p kaeso-bench)
cp "${CARGO_TARGET_DIR:-$src/target}/$profile/kaeso-bench" "$to"
