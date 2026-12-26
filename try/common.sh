# Shared by the scripts beside it. Every result goes to $OUT, one folder per case.
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"; OUT="${OUT:-$PWD/out}"; mkdir -p "$OUT"
R=https://github.com/logicplanes/kaeso/releases
say() { printf '\n##### %s  %s\n' "$(date +%T)" "$*"; }
person() { python3 "$HERE/person.py" "$@"; }
ends() { local s=$?; echo "-> ended with $s"; return $s; }
installer() { curl -fsSL "$R/download/v$1/install.sh" -o "install-$1.sh"; }
link() { grep -oE 'https?://[^ ]*/setup#token=[^ ]+' "$1" | head -n1; }
gone() { docker ps -aq | xargs -r docker rm -f >/dev/null 2>&1; docker volume ls -q | xargs -r docker volume rm -f >/dev/null 2>&1; docker network prune -f >/dev/null 2>&1; rm -rf ./kaeso; }
