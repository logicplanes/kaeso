#!/usr/bin/env bash
# Builds kaeso-bench from one tag's checkout with the Rust toolchain that tag pins, and copies it out.
set -euo pipefail

[[ $# -eq 3 && ("$2" == release || "$2" == debug) ]] || { echo "usage: build.sh SOURCE_DIR release|debug COPY_TO" >&2; exit 2; }
src="$1" profile="$2" to="$3"
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# By name: rustup 1.26's `rustup show` fails without a default once two toolchains are installed, 1.28.0
# no longer installs a toolchain file's channel by itself, and a default could change another tag's build.
# Ubuntu's rustup 1.26 lives outside ~/.cargo, and after an install it tries to update itself there and fails.
toolchain="$(node "$here/../benchmark.mjs" toolchain --dir "$src")"
rustup toolchain install "$toolchain" --profile minimal --no-self-update
build=()
[[ "$profile" == release ]] && build=(--release)
(cd "$src" && cargo "+$toolchain" build --locked "${build[@]}" -p kaeso-bench)
target="$(cd "$src" && cargo "+$toolchain" metadata --locked --format-version 1 --no-deps | jq -r .target_directory)"
cp "$target/$profile/kaeso-bench" "$to"
