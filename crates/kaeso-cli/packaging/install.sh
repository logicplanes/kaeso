#!/bin/sh
# Installs kaeso, the command for every Kaeso instance you use, on macOS and Linux:
#
#   curl -fsSL https://github.com/logicplanes/kaeso/releases/latest/download/install-cli.sh | sh
#
# Run it with --help for the options. Running it again installs the newest release over the old one.
set -eu

releases="https://github.com/logicplanes/kaeso/releases"
# The oldest glibc the gnu builds run on: the one of the system the Release workflow builds them on.
glibc_major=2
glibc_minor=35

# Wrapped in a function so that a download cut off halfway runs nothing.
main() {
  version="${KAESO_CLI_VERSION:-latest}"
  dir="${KAESO_CLI_DIR:-}"
  base="${KAESO_DOWNLOAD_URL:-$releases}"
  static="${KAESO_CLI_STATIC:-}"
  while [ $# -gt 0 ]; do
    case "$1" in
      --version) version="${2:?--version needs a value}"; shift 2 ;;
      --dir) dir="${2:?--dir needs a value}"; shift 2 ;;
      --static) static=1; shift ;;
      -h | --help) usage; return 0 ;;
      *) fail "Unknown option $1. Run with --help to see the options." ;;
    esac
  done
  base="${base%/}"
  version="${version#v}"
  case "$base" in
    https://* | http://127.0.0.1[:/]* | http://localhost[:/]*) ;;
    *) fail "KAESO_DOWNLOAD_URL is \"$base\", which is no https address." ;;
  esac

  command -v curl >/dev/null 2>&1 || command -v wget >/dev/null 2>&1 || fail "The installer needs curl or wget."
  command -v tar >/dev/null 2>&1 || fail "The installer needs tar."
  target="$(target)"
  if [ -z "$dir" ]; then
    [ -n "${HOME:-}" ] || fail "HOME is not set. Name the folder to install into with --dir."
    dir="$HOME/.local/bin"
  fi

  work="$(mktemp -d)"
  trap 'rm -rf "$work"' EXIT
  trap 'exit 130' INT
  trap 'exit 143' TERM

  if [ "$version" = latest ]; then
    from="$base/latest/download"
  else
    from="$base/download/v$version"
  fi
  download "$from/kaeso-checksums.txt" "$work/checksums" || {
    [ "$version" = latest ] || fail "There is no kaeso $version to download. $releases lists every release."
    fail "The download from $base failed. Check the connection and try again."
  }
  line="$(grep -E "^[0-9a-f]{64} [ *]kaeso-.+-$target\.tar\.gz\$" "$work/checksums" | head -n 1)" || true
  [ -n "$line" ] || fail "This release has no kaeso for $target. $releases lists the downloads of every release."
  sum="${line%% *}"
  archive="${line##*[ *]}"
  found="${archive#kaeso-}"
  found="${found%"-$target.tar.gz"}"

  say "Downloading kaeso $found for $target"
  download "$base/download/v$found/$archive" "$work/$archive" || fail "The download of $archive failed. Check the connection and try again."
  [ "$(sha256 "$work/$archive")" = "$sum" ] || fail "$archive is not the archive the release lists, so nothing was installed. Try again; a download can break on the way."
  tar -xzf "$work/$archive" -C "$work"
  binary="$work/kaeso-$found-$target/kaeso"
  [ -f "$binary" ] || fail "$archive holds no kaeso, so nothing was installed."
  chmod 755 "$binary"
  "$binary" --version >/dev/null 2>&1 || fail "kaeso $found for $target doesn't start on this machine, so nothing was installed. Report it at https://github.com/logicplanes/kaeso/issues."

  mkdir -p "$dir" 2>/dev/null || fail "You may not create $dir. Name another folder with --dir, or run the installer with sudo."
  # Written beside the old binary and renamed over it, so a kaeso that runs keeps running and none is ever half there.
  cp "$binary" "$dir/.kaeso-install" 2>/dev/null || fail "You may not write to $dir. Name another folder with --dir, or run the installer with sudo."
  mv -f "$dir/.kaeso-install" "$dir/kaeso"

  say "kaeso $found is installed at $dir/kaeso"
  case ":$PATH:" in
    *":$dir:"*) ;;
    *)
      printf '\n%s is not on your PATH. Add it for this and every new shell:\n\n' "$dir"
      # shellcheck disable=SC2016
      printf '  export PATH="%s:$PATH"\n' "$dir"
      ;;
  esac
  other="$(command -v kaeso 2>/dev/null || true)"
  if [ -n "$other" ] && [ "$other" != "$dir/kaeso" ]; then
    printf '\nAnother kaeso at %s comes first on your PATH. Remove it, or put %s before it.\n' "$other" "$dir"
  fi
  printf '\nStart with: kaeso login kaeso.example.com\nUpdate with: kaeso upgrade\n'
}

usage() {
  cat <<'EOF'
Installs kaeso, the command for every Kaeso instance you use.

Usage: curl -fsSL https://github.com/logicplanes/kaeso/releases/latest/download/install-cli.sh | sh -s -- [options]

  --version VERSION  the release to install (default: the newest stable release)
  --dir DIR          the folder to install into (default: ~/.local/bin)
  --static           on Linux, install the static build, which needs no library of the system
  -h, --help         show this help

Environment:
  KAESO_CLI_VERSION   the same as --version
  KAESO_CLI_DIR       the same as --dir
  KAESO_CLI_STATIC    any value but an empty one is the same as --static
  KAESO_DOWNLOAD_URL  a copy of https://github.com/logicplanes/kaeso/releases to download from

Every download is checked against the SHA-256 the release lists in kaeso-checksums.txt before it is installed.
EOF
}

say() { printf '==> %s\n' "$1"; }

fail() {
  printf 'kaeso install: %s\n' "$1" >&2
  exit 1
}

# A download that starts on https never leaves it, also not when a server redirects it.
download() {
  case "$1" in
    https://*) proto='=https' ;;
    *) proto='=https,http' ;;
  esac
  if command -v curl >/dev/null 2>&1; then
    curl -fsL --proto "$proto" --proto-redir "$proto" --retry 3 -o "$2" "$1"
  else
    # wget's --https-only doesn't cover redirects, so a file that came through a plain http hop is thrown away.
    wget -q -S -O "$2" "$1" 2>"$2.headers" && { [ "$proto" != '=https' ] || ! grep -qi '^ *location: *http:' "$2.headers"; }
    kept=$?
    rm -f "$2.headers"
    [ "$kept" -eq 0 ] || { rm -f "$2"; return 1; }
  fi && [ -s "$2" ]
}

sha256() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | cut -d ' ' -f 1
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | cut -d ' ' -f 1
  elif command -v openssl >/dev/null 2>&1; then
    openssl dgst -sha256 -r "$1" | cut -d ' ' -f 1
  else
    fail "The installer needs sha256sum, shasum or openssl to check the download."
  fi
}

# The gnu build needs the system's glibc to be at least the one it was built with; the musl build
# is static and runs on every Linux, Alpine included.
libc() {
  if [ -n "$static" ]; then
    echo musl
    return
  fi
  found="$(getconf GNU_LIBC_VERSION 2>/dev/null | cut -d ' ' -f 2)" || true
  major="${found%%.*}"
  minor="${found#*.}"
  minor="${minor%%.*}"
  if [ "$major" -gt "$glibc_major" ] 2>/dev/null || { [ "$major" -eq "$glibc_major" ] 2>/dev/null && [ "$minor" -ge "$glibc_minor" ] 2>/dev/null; }; then
    echo gnu
  else
    echo musl
  fi
}

target() {
  machine="$(uname -m)"
  case "$machine" in
    x86_64 | amd64) arch=x86_64 ;;
    arm64 | aarch64) arch=aarch64 ;;
    *) fail "kaeso has no download for $machine processors. https://docs.kaeso.app/cli/install shows how to build it from source." ;;
  esac
  system="$(uname -s)"
  case "$system" in
    Darwin)
      # A shell under Rosetta reports x86_64 on an Apple silicon Mac.
      [ "$(sysctl -n hw.optional.arm64 2>/dev/null || true)" != 1 ] || arch=aarch64
      echo "$arch-apple-darwin"
      ;;
    Linux) echo "$arch-unknown-linux-$(libc)" ;;
    *) fail "This installer is for macOS and Linux, not $system. On Windows, use install-cli.ps1: https://docs.kaeso.app/cli/install" ;;
  esac
}

main "$@"
