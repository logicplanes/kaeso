#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'USAGE'
Writes the kaeso command the app for Mac brings along, for both kinds of Mac in one file. A Release build of the app takes it
from KAESO_COMMAND.

  apps/desktop/scripts/command.sh [--this-mac] <version> <file>

--this-mac   Only for this Mac's processor when it is built from source, for an app that stays here
KAESO_CLI    The folder with this version's archives of the command, as a release holds them; built from source with cargo when
             unset
USAGE
}

fail() {
  echo "error: $*" >&2
  exit 1
}

here=false
if [[ "${1:-}" == "--this-mac" ]]; then here=true; shift; fi
if [[ $# -ne 2 || "$1" == -* ]]; then usage >&2; exit 2; fi
version="$1"
file="$2"
cli="${KAESO_CLI:-}"
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
targets=(aarch64-apple-darwin x86_64-apple-darwin)

if [[ -n "$cli" ]]; then
  for target in "${targets[@]}"; do
    [[ -f "$cli/kaeso-$version-$target.tar.gz" ]] || fail "KAESO_CLI lacks kaeso-$version-$target.tar.gz, the kaeso command for one kind of Mac."
  done
else
  command -v cargo >/dev/null || fail "The app brings the kaeso command along: install Rust to build it, or set KAESO_CLI to a folder with its archives."
  if [[ "$here" == true ]]; then targets=("$(cd "$root" && rustc -vV | sed -n 's/^host: //p')"); fi
  for target in "${targets[@]}"; do
    [[ -d "$(cd "$root" && rustc --print sysroot)/lib/rustlib/$target/lib" ]] || fail "Rust can't build for $target yet: run rustup target add $target in the repository."
  done
fi

work="$(mktemp -d)"
trap 'rm -rf "${work:?}"' EXIT
echo "Taking the kaeso command for ${targets[*]}"
slices=()
for target in "${targets[@]}"; do
  if [[ -n "$cli" ]]; then
    tar -xzf "$cli/kaeso-$version-$target.tar.gz" -C "$work" "kaeso-$version-$target/kaeso"
    slices+=("$work/kaeso-$version-$target/kaeso")
  else
    (cd "$root" && CARGO_PROFILE_DIST_STRIP=symbols cargo build --quiet --locked --profile dist -p kaeso-cli --target "$target")
    slices+=("$root/target/$target/dist/kaeso")
  fi
done
mkdir -p "$(dirname "$file")"
lipo -create -output "$work/kaeso" "${slices[@]}"
said="$("$work/kaeso" --version)" || fail "The kaeso command doesn't run on this Mac."
[[ "$here" == true && -z "$cli" || "$said" == "kaeso $version" ]] || fail "The command says it is $said, not $version."
install -m 755 "$work/kaeso" "$file"
