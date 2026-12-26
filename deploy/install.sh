#!/bin/sh
# Installs Kaeso with Docker Compose into a new folder and starts it:
#
#   curl -fsSL https://kaeso.app/install.sh | sh
#
# Run it with --help for the options. Running it again in the same place keeps the settings and the master key.
set -eu

# Wrapped in a function so that a download cut off halfway runs nothing.
main() {
  domain="${KAESO_DOMAIN:-}"
  public_url="${KAESO_PUBLIC_URL:-}"
  dir="${KAESO_INSTALL_DIR:-}"
  version="${KAESO_VERSION:-latest}"
  install_docker="${KAESO_INSTALL_DOCKER:-}"
  open_browser=yes
  [ "${KAESO_NO_OPEN:-}" != yes ] || open_browser=no
  setup_link=yes
  [ "${KAESO_NO_SETUP_LINK:-}" != yes ] || setup_link=no
  # Empty is what an earlier run chose, or on.
  case "${KAESO_NO_UPDATER:-}" in yes) updater=no ;; no) updater=yes ;; *) updater= ;; esac
  update="${KAESO_UPDATE:-}"
  held=
  going_on=
  updated=
  while [ $# -gt 0 ]; do
    case "$1" in
      --domain) domain="${2:?--domain needs a value}"; shift 2 ;;
      --public-url) public_url="${2:?--public-url needs a value}"; shift 2 ;;
      --dir) dir="${2:?--dir needs a value}"; shift 2 ;;
      --version) version="${2:?--version needs a value}"; shift 2 ;;
      --install-docker) install_docker=yes; shift ;;
      --no-open) open_browser=no; shift ;;
      --no-setup-link) setup_link=no; shift ;;
      --no-updater) updater=no; shift ;;
      --updater) updater=yes; shift ;;
      --update) update=yes; shift ;;
      -h | --help) usage; return 0 ;;
      *) fail "Unknown option $1. Run with --help to see the options." ;;
    esac
  done

  if [ -z "$dir" ]; then
    dir=kaeso
    ! is_install . || dir=.
  fi

  command -v curl >/dev/null 2>&1 || command -v wget >/dev/null 2>&1 || fail "The installer needs curl or wget."
  docker_ready
  if [ -n "$domain" ]; then
    cleaned="$(clean_domain "$domain")" || fail "\"$domain\" is not a domain. Give one such as kaeso.example.com, or localhost."
    domain="$cleaned"
  fi
  if [ -n "$public_url" ]; then
    cleaned="$(clean_public_url "$public_url")" || fail "\"$public_url\" is not an address. Give one such as https://kaeso.example.com, with no path."
    public_url="$cleaned"
  fi

  umask 077
  created=
  [ -d "$dir" ] || created=yes
  mkdir -p "$dir"
  cd "$dir"
  here="$(pwd -P)"
  find_project
  only_install "$project" "$here" || {
    status=$?
    cd - >/dev/null
    [ -z "$created" ] || rmdir "$here" 2>/dev/null || true
    exit "$status"
  }

  fresh=
  if [ -f .env ]; then
    current="$(sed -n 's/^KAESO_DOMAIN=//p' .env | head -n 1)"
    if [ -n "$domain" ] && [ "$domain" != "$current" ]; then
      note "This install keeps its domain $current. To change it, set KAESO_DOMAIN in .env and run docker compose up -d."
    fi
    domain="$current"
    hold_updater
    [ "$update" = yes ] || go_on
    if [ "$update" = yes ]; then
      update_compose
    else
      stays="$(running_version)"
      [ "$version" = latest ] || [ -z "$stays" ] || [ "${version#v}" = "$stays" ] ||
        note "This install stays on $stays. To update it, add --update to --version ${version#v}."
      unfinished_update || say "Kaeso is installed in $here; starting it"
    fi
  else
    fresh=yes
    [ -n "$domain" ] || domain="$(choose_domain)"
    check_dns "$domain"
    say "Installing Kaeso in $here"
  fi

  if [ ! -f compose.yaml ]; then
    if [ "$version" = latest ]; then
      url="https://github.com/logicplanes/kaeso/releases/latest/download/compose.yaml"
    else
      url="https://github.com/logicplanes/kaeso/releases/download/v${version#v}/compose.yaml"
    fi
    url="${KAESO_COMPOSE_URL:-$url}"
    download "$url" compose.yaml.part || {
      rm -f compose.yaml.part
      fail "Couldn't download $url. Check the version and the connection, and run the installer again."
    }
    mv compose.yaml.part compose.yaml
  fi

  if [ ! -f .env ]; then
    {
      echo "KAESO_DOMAIN=$domain"
      echo "POSTGRES_PASSWORD=$(secret)"
      echo "POSTGRES_SUPERUSER_PASSWORD=$(secret)"
      echo "CLICKHOUSE_PASSWORD=$(secret)"
      echo "VALKEY_PASSWORD=$(secret)"
      echo "KAESO_MAIL_TRANSPORT=log"
      echo "KAESO_SEARCH_ENGINES=false"
    } >.env.part
    mv .env.part .env
  fi
  keep_project
  public_address

  pin_subnet "$project"
  choose_updater

  if [ ! -f compose.override.yaml ] && [ -z "$(docker compose ps -q --status running caddy </dev/null 2>/dev/null)" ]; then
    free_ports
  fi

  images="$(docker compose config --images </dev/null)"
  gateway="$(printf '%s\n' "$images" | grep -m1 'kaeso-gateway')"
  console="$(printf '%s\n' "$images" | grep -m1 'kaeso-console')"

  missing=
  for image in $images; do
    docker image inspect "$image" >/dev/null 2>&1 </dev/null || missing=yes
  done
  if [ -n "$missing" ]; then
    if [ -n "$fresh" ]; then
      say "Downloading Kaeso's images, about 2 GB; this takes a minute or two"
    else
      say "Downloading the images this install is missing"
    fi
    quiet=--quiet
    [ ! -t 2 ] || quiet=
    docker compose pull $quiet </dev/null || download_again
  fi

  # Docker Desktop, Colima and OrbStack share only some folders, such as your home folder, with their Linux machine.
  docker run --rm --user 0:0 -v "$here:/kaeso:ro" --entrypoint test "$console" -f /kaeso/compose.yaml </dev/null 2>/dev/null ||
    fail "Docker can't see $here, so it can't start Kaeso from there. Install Kaeso in your home folder, or share this folder with Docker in its settings."

  [ -s master-keys ] || create_master_key "$gateway" "$console"

  check_settings

  [ -n "$fresh" ] || clear_away
  say "Starting Kaeso"
  log="$(mktemp)"
  if ! start_services </dev/null >"$log" 2>&1; then
    explain_failure "$log"
  fi
  rm -f "$log"

  unreached=
  reached=0
  answers || reached=$?
  [ "$reached" != 1 ] || fail "Kaeso's services run, but Kaeso doesn't answer. docker compose logs caddy gateway in $here shows why."
  if [ "$reached" = 2 ]; then
    unreached=yes
    explain_unreached
  elif [ -n "$untrusted" ]; then
    note "This machine doesn't trust the certificate Caddy has for $domain. Browsers that don't trust it either warn before they open Kaeso."
  elif browsers_come_here && ! resolves "$domain"; then
    note "This machine finds no DNS record for $domain. If https://$domain doesn't open in your browser either, point an A or AAAA record at this server's public address."
  fi
  [ -n "$unreached" ] || check_api_address

  if [ "$setup_link" = yes ]; then
    print_setup_link
  else
    say_setup_command
  fi
  say_no_email
  echo

  if [ "$domain" = localhost ]; then
    echo "Your browser asks you once to accept the certificate Caddy signed for localhost."
    over_ssh_hint
  fi
  if [ -n "$fresh" ]; then
    if updater_on; then
      echo "New releases install by themselves, daily at 03:00. To choose another time or to install them yourself, open Instance > Updates"
      echo "in the console. To leave the updater out, run the installer again with --no-updater."
      echo
    fi
    echo "Emails are only written to the gateway's log. To send them, add your SMTP server to .env:"
    echo "https://docs.kaeso.app/self-hosting/email"
    echo
    echo "Keep a copy of $here/master-keys apart from your backups: without it, stored provider keys can't be decrypted."
    echo
    echo "Next, add a provider key and create an API key in the console:"
    echo "https://docs.kaeso.app/get-started/quick-start#add-a-provider-key"
  fi
}

usage() {
  cat <<'EOF'
Installs Kaeso with Docker Compose into a new folder and starts it.

Usage: curl -fsSL https://kaeso.app/install.sh | sh -s -- [options]

  --domain DOMAIN    the domain Kaeso answers on (default: localhost), or a port such as :80 for plain HTTP behind
                     another proxy
  --public-url URL   the address people open Kaeso at, when it isn't https:// and the domain, such as the address of
                     the proxy in front of a port (default for a port: http://localhost and the port)
  --dir DIR          the folder to install into (default: this folder when it holds an install, otherwise ./kaeso)
  --version VERSION  the release to install (default: the newest stable release)
  --install-docker   on Linux, install Docker Engine first if it's missing, without asking
  --no-open          don't open the setup link in the browser
  --no-setup-link    don't print the setup link, so it stays out of logs that keep the installer's output, such as a
                     cloud server's boot log; print it later with the command the installer names
  --no-updater       leave the updater off, or turn it off, so Kaeso updates only by hand; later runs keep it off
  --updater          turn the updater on again after --no-updater
  --update           in an install, update it to the newest stable release, or to the one --version names

The environment variables KAESO_DOMAIN, KAESO_PUBLIC_URL, KAESO_INSTALL_DIR, KAESO_VERSION, KAESO_INSTALL_DOCKER=yes,
KAESO_NO_OPEN=yes, KAESO_NO_SETUP_LINK=yes, KAESO_NO_UPDATER=yes (no for --updater) and KAESO_UPDATE=yes set the same
options.
Running it again in the same folder keeps the settings and the master key, turns on the updater unless --no-updater was
chosen, and starts Kaeso if it's stopped, once the gateway has checked the settings.
When Docker Desktop, OrbStack or Colima is installed but stopped, the installer starts it.
EOF
}

DEFAULT_SUBNET=172.30.83.0/24

say() { printf '\n==> %s\n' "$1"; }

note() { printf 'kaeso install: %s\n' "$1" >&2; }

fail() {
  note "$1"
  exit 1
}

can_ask() { (: </dev/tty) 2>/dev/null; }

ask() {
  printf '%s' "$1" >/dev/tty
  read -r answer </dev/tty || answer=
}

# A download that starts on https never leaves it, also not when a server redirects it. Other addresses, such as the
# file:// folder of releases the tests use, never redirect to a file.
download() {
  case "$1" in
    https://*) proto='=https' redirect='=https' ;;
    *) proto='=https,http,file' redirect='=https,http' ;;
  esac
  if command -v curl >/dev/null 2>&1; then
    curl -fsSL --proto "$proto" --proto-redir "$redirect" --retry 3 -o "$2" "$1"
  else
    # wget's --https-only doesn't cover redirects, so a file that came through a plain http hop is thrown away.
    wget -q -S -O "$2" "$1" 2>"$2.headers" && { [ "$proto" != '=https' ] || ! grep -qi '^ *location: *http:' "$2.headers"; }
    kept=$?
    rm -f "$2.headers"
    [ "$kept" -eq 0 ] || { rm -f "$2"; return 1; }
  fi
}

secret() { od -An -N24 -tx1 /dev/urandom | tr -d ' \n'; }

at_least() {
  major="${1%%.*}"
  rest="${1#*.}"
  minor="${rest%%.*}"
  [ "$major" -gt "$2" ] 2>/dev/null || { [ "$major" -eq "$2" ] 2>/dev/null && [ "$minor" -ge "$3" ] 2>/dev/null; }
}

docker_ready() {
  if ! command -v docker >/dev/null 2>&1; then
    [ "$(uname -s)" = Linux ] || fail "Docker isn't installed. Install Docker Desktop, OrbStack or Colima, start it and run the installer again: https://docs.docker.com/get-started/get-docker/"
    if [ "$install_docker" != yes ]; then
      can_ask || fail "Docker isn't installed. Install Docker Engine (https://docs.docker.com/engine/install/), or run the installer with --install-docker to install it first."
      ask "Docker isn't installed. Install Docker Engine now with Docker's script from get.docker.com? [Y/n] "
      case "$answer" in
        "" | y | Y | yes | Yes) ;;
        *) fail "Install Docker Engine (https://docs.docker.com/engine/install/), then run the installer again." ;;
      esac
    fi
    get_docker
  fi

  if ! info="$(docker info 2>&1 </dev/null)"; then
    case "$info" in
      *"permission denied"*)
        fail "$(id -un) can't use Docker. Add it to the docker group with sudo usermod -aG docker $(id -un), log in again and run the installer again." ;;
      *)
        if ! start_docker; then
          if [ "$(uname -s)" = Linux ] && command -v systemctl >/dev/null 2>&1; then
            fail "Docker isn't running. Start it with sudo systemctl start docker and run the installer again."
          fi
          fail "Docker isn't running. Start it and run the installer again."
        fi ;;
    esac
  fi

  compose_version="$(docker compose version --short 2>/dev/null </dev/null | sed 's/^v//')" || compose_version=
  [ -n "$compose_version" ] ||
    fail "Docker Compose isn't installed. Kaeso needs Compose 2.24 or newer: https://docs.docker.com/compose/install/"
  at_least "$compose_version" 2 24 || fail "Kaeso needs Docker Compose 2.24 or newer; this is $compose_version."

  arch="$(docker info --format '{{.Architecture}}' </dev/null)"
  case "$arch" in
    x86_64 | amd64 | aarch64 | arm64) ;;
    *) fail "Kaeso's images run on x86_64 and arm64, and this Docker runs on $arch." ;;
  esac

  # The documented minimum is 4 GB; Docker reports a little less than the machine has.
  memory="$(docker info --format '{{.MemTotal}}' </dev/null)"
  if [ "$memory" -gt 0 ] 2>/dev/null && [ "$memory" -lt 3500000000 ]; then
    more="give Docker more"
    case "$(docker context show 2>/dev/null </dev/null)" in
      colima*) more="give Colima more with colima stop and colima start --memory 4" ;;
    esac
    note "Docker has $((memory / 1000000)) MB of memory, and Kaeso needs 4 GB. ClickHouse may run out of memory: $more, or turn request logs off (https://docs.kaeso.app/self-hosting/installation#turn-request-logs-off)."
  fi
}

# Docker Desktop, OrbStack and Colima don't always start with the computer. The Docker context names the one in use.
start_docker() {
  case "$(uname -s)" in
    Darwin)
      context="$(docker context show 2>/dev/null </dev/null)" || context=
      profile=
      case "$context" in
        orbstack) engine=orbstack ;;
        colima) engine=colima ;;
        colima-*) engine=colima profile="${context#colima-}" ;;
        desktop-linux) engine=desktop ;;
        *)
          if command -v orb >/dev/null 2>&1; then
            engine=orbstack
          elif command -v colima >/dev/null 2>&1; then
            engine=colima
          elif [ -d /Applications/Docker.app ] || [ -d "$HOME/Applications/Docker.app" ]; then
            engine=desktop
          else
            return 1
          fi ;;
      esac
      case "$engine" in
        orbstack)
          command -v orb >/dev/null 2>&1 || return 1
          say "Starting OrbStack"
          orb start </dev/null >/dev/null 2>&1 || return 1 ;;
        colima)
          command -v colima >/dev/null 2>&1 || return 1
          say "Starting Colima; this takes a minute"
          colima start ${profile:+--profile "$profile"} </dev/null >/dev/null 2>&1 || return 1 ;;
        desktop)
          say "Starting Docker Desktop; this takes a minute"
          open -a Docker </dev/null >/dev/null 2>&1 || return 1 ;;
      esac ;;
    Linux)
      [ "$(id -u)" -eq 0 ] && command -v systemctl >/dev/null 2>&1 || return 1
      say "Starting Docker"
      systemctl start docker </dev/null >/dev/null 2>&1 || return 1 ;;
    *) return 1 ;;
  esac
  tries=0
  until info="$(docker info 2>&1 </dev/null)"; do
    tries=$((tries + 1))
    [ "$tries" -lt 90 ] || return 1
    sleep 2
  done
}

get_docker() {
  sudo=
  if [ "$(id -u)" -ne 0 ]; then
    command -v sudo >/dev/null 2>&1 || fail "Installing Docker needs root. Run the installer as root, or install Docker Engine first: https://docs.docker.com/engine/install/"
    sudo=sudo
  fi
  say "Installing Docker Engine with Docker's script from get.docker.com; this takes a minute"
  script="$(mktemp)"
  log="$(mktemp)"
  download https://get.docker.com "$script" || fail "Couldn't download Docker's script from https://get.docker.com. Check the connection and run the installer again, or install Docker Engine by hand: https://docs.docker.com/engine/install/"
  if ! $sudo sh "$script" </dev/null >"$log" 2>&1; then
    tail -n 20 "$log" >&2
    rm -f "$script" "$log"
    fail "Docker's script couldn't install Docker on this system. Install Docker Engine by hand: https://docs.docker.com/engine/install/"
  fi
  rm -f "$script" "$log"
  if [ -n "$sudo" ]; then
    $sudo usermod -aG docker "$(id -un)"
    fail "Docker is installed, and $(id -un) is now in the docker group. Log out and in again, then run the installer again."
  fi
}

# Compose reads the project's name from .env, too, so one that was only in the first run's environment is kept there.
find_project() {
  project="${COMPOSE_PROJECT_NAME:-}"
  [ -n "$project" ] || [ ! -f .env ] || project="$(setting COMPOSE_PROJECT_NAME)"
  [ -n "$project" ] || project=kaeso
}

keep_project() {
  [ -n "${COMPOSE_PROJECT_NAME:-}" ] && ! grep -q '^COMPOSE_PROJECT_NAME=' .env || return 0
  # In an install that ran already, the variable may as well belong to something else.
  [ -n "$fresh" ] || [ -n "$(docker ps -aq --filter "label=com.docker.compose.project=$COMPOSE_PROJECT_NAME" </dev/null)" ] || return 0
  add_setting "COMPOSE_PROJECT_NAME=$COMPOSE_PROJECT_NAME"
}

# A value in .env, without quotes around it.
setting() { sed -n "s/^$1=//p" .env | head -n 1 | sed -e 's/^"\(.*\)"$/\1/' -e "s/^'\(.*\)'\$/\1/"; }

# The last line of a file somebody edited may lack its end.
add_setting() {
  [ -z "$(tail -c 1 .env)" ] || echo >>.env
  printf '%s\n' "$1" >>.env
}

# One Kaeso per Docker host: its Compose project has a fixed name, so a second install would take over the first one.
only_install() {
  elsewhere="$(docker ps -a --filter "label=com.docker.compose.project=$1" --format '{{.Label "com.docker.compose.project.working_dir"}}' </dev/null | head -n 1)"
  if [ -n "$elsewhere" ] && [ "$(cd "$elsewhere" 2>/dev/null && pwd -P)" != "$2" ]; then
    if [ -d "$elsewhere" ]; then
      note "Kaeso is already installed on this machine, in $elsewhere. Run the installer there, or remove that install first: https://docs.kaeso.app/self-hosting/installation#remove-kaeso"
    else
      note "Kaeso is already installed on this machine, from $elsewhere, which $(id -un) can't open. Run the installer there as that folder's owner. Only if that folder is gone, remove the old install with docker compose -p $1 down -v, which deletes its data."
    fi
    return 1
  fi
  if [ ! -f .env ] && docker volume ls -q --filter "label=com.docker.compose.project=$1" </dev/null | grep -q .; then
    note "The data of an earlier Kaeso install is still in Docker, without the .env whose passwords open it. Run the installer in that install's folder, or delete the data with docker compose -p $1 down -v and run it again."
    return 1
  fi
}

# The edge network needs a range no other Docker network overlaps, such as one of Docker's own /16 pools.
free_subnet() {
  used="$(docker network ls -q </dev/null | xargs docker network inspect --format '{{range .IPAM.Config}}{{.Subnet}} {{end}}' 2>/dev/null)" || used=
  for candidate in "$DEFAULT_SUBNET" 172.31.83.0/24 10.83.30.0/24 10.183.30.0/24 192.168.183.0/24; do
    if echo "$used" | tr ' ' '\n' | awk -v c="$candidate" '
      function ip(s, a) { split(s, a, "."); return ((a[1] * 256 + a[2]) * 256 + a[3]) * 256 + a[4] }
      function lo(n, p) { split(n, p, "/"); return ip(p[1]) - ip(p[1]) % 2 ^ (32 - p[2]) }
      function hi(n, p) { split(n, p, "/"); return lo(n) + 2 ^ (32 - p[2]) - 1 }
      /^[0-9.]+\/[0-9]+$/ { if (lo($0) <= hi(c) && lo(c) <= hi($0)) clash = 1 }
      END { exit clash }'; then
      echo "$candidate"
      return 0
    fi
  done
  return 1
}

# Until the edge network exists, nothing depends on its range, so an install that never started can still move it.
pin_subnet() {
  grep -q '^EDGE_SUBNET=' .env && return 0
  docker network inspect "$1_edge" >/dev/null 2>&1 </dev/null && return 0
  subnet="$(free_subnet)" || return 0
  [ "$subnet" = "$DEFAULT_SUBNET" ] || add_setting "EDGE_SUBNET=$subnet"
}

clean_domain() {
  d="$(printf '%s' "$1" | tr '[:upper:]' '[:lower:]' | sed -e 's/^[[:space:]]*//' -e 's/[[:space:]]*$//' -e 's#^[a-z][a-z0-9+.-]*://##' -e 's#/.*$##')"
  case "$d" in
    # A bare port is Caddy's site address for plain HTTP behind another proxy.
    :[0-9]*) case "${d#:}" in *[!0-9]*) return 1 ;; esac ;;
    "" | *[!a-z0-9.-]* | .* | *. | -* | *..*) return 1 ;;
  esac
  printf '%s\n' "$d"
}

# The gateway takes a bare origin: http or https, a host and a port, no path.
clean_public_url() {
  u="$(printf '%s' "$1" | sed -e 's/^[[:space:]]*//' -e 's/[[:space:]]*$//' -e 's#/$##')"
  case "$u" in
    http://* | https://*) ;;
    *) return 1 ;;
  esac
  rest="${u#*://}"
  host="${rest%%:*}"
  case "$rest" in
    *:*) port="${rest#*:}" ;;
    *) port= ;;
  esac
  case "$host" in
    "" | *[!A-Za-z0-9.-]* | .* | *. | -* | *..*) return 1 ;;
  esac
  case "$port" in
    *[!0-9]*) return 1 ;;
  esac
  printf '%s://%s%s\n' "${u%%://*}" "$(printf '%s' "$host" | tr '[:upper:]' '[:lower:]')" "${port:+:$port}"
}

# A port as the domain has no host for the gateway's address or the emails' sender, which
# compose.yaml builds from it; without them the gateway doesn't start.
public_address() {
  current="$(sed -n 's/^KAESO_DOMAIN=//p' .env | head -n 1)"
  kept="$(setting KAESO_PUBLIC_URL)"
  if [ -n "$kept" ]; then
    [ -z "$public_url" ] || [ "$public_url" = "$kept" ] ||
      note "This install keeps its address $kept. To change it, set KAESO_PUBLIC_URL in .env and run docker compose up -d."
    return 0
  fi
  if [ -z "$public_url" ]; then
    case "$current" in
      :80) public_url=http://localhost ;;
      :[0-9]*) public_url="http://localhost$current" ;;
      *) return 0 ;;
    esac
  fi
  rewrite_env '!/^KAESO_PUBLIC_URL=/'
  add_setting "KAESO_PUBLIC_URL=$public_url"
  case "$current" in
    :*)
      grep -q '^KAESO_SMTP_FROM=' .env || {
        host="${public_url#*://}"
        add_setting "KAESO_SMTP_FROM=\"Kaeso <kaeso@${host%%:*}>\""
      }
      ;;
  esac
}

choose_domain() {
  can_ask || {
    echo localhost
    return 0
  }
  while :; do
    ask "Domain Kaeso answers on [localhost]: "
    [ -n "$answer" ] || answer=localhost
    clean_domain "$answer" && return 0
    printf '"%s" is not a domain. Give one such as kaeso.example.com, or localhost.\n' "$answer" >/dev/tty
  done
}

sha256() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | cut -d' ' -f1
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | cut -d' ' -f1
  else
    openssl dgst -sha256 -r "$1" | cut -d' ' -f1
  fi
}

# Semantic versioning: a release is newer than its own pre-releases, so 1.0.0 is newer than 1.0.0-rc.2.
newer() {
  awk -v a="$1" -v b="$2" '
    function cmp(x, y,   xc, yc, xp, yp, xa, ya, nx, ny, i) {
      xc = x; sub(/-.*/, "", xc); yc = y; sub(/-.*/, "", yc)
      split(xc, xa, "."); split(yc, ya, ".")
      for (i = 1; i <= 3; i++) if (xa[i] + 0 != ya[i] + 0) return xa[i] + 0 > ya[i] + 0 ? 1 : -1
      xp = index(x, "-") ? substr(x, index(x, "-") + 1) : ""
      yp = index(y, "-") ? substr(y, index(y, "-") + 1) : ""
      if (xp == yp) return 0
      if (xp == "") return 1
      if (yp == "") return -1
      nx = split(xp, xa, "."); ny = split(yp, ya, ".")
      for (i = 1; i <= nx || i <= ny; i++) {
        if (xa[i] == ya[i]) continue
        if (i > nx) return -1
        if (i > ny) return 1
        if (xa[i] ~ /^[0-9]+$/ && ya[i] ~ /^[0-9]+$/) return xa[i] + 0 > ya[i] + 0 ? 1 : -1
        return xa[i] > ya[i] ? 1 : -1
      }
      return 0
    }
    BEGIN { exit cmp(a, b) == 1 ? 0 : 1 }'
}

gateway_version() {
  sed -n 's#.*ghcr\.io/logicplanes/kaeso-gateway:\([0-9A-Za-z.+-]*\).*#\1#p' | head -n 1
}

running_version() {
  gateway_version <compose.yaml
}

# The updater and this script would replace the same containers, so the script waits until the updater installs nothing,
# then stops it until everything is up again. The updater's own record says what it does, also while the gateway,
# PostgreSQL or the updater itself is down.
hold_updater() {
  waited=
  revived=
  dropped=
  created_for=0
  removals=0
  record=
  while find_updater; do
    # The updater was replaced since it was listed.
    read_record || { sleep 1; continue; }
    find_runners
    if [ -n "$runners" ] || { [ "$job_state" = running ] && [ -n "$updater_up" ]; }; then
      wait_for_update || set_aside
    elif [ "$job_state" = running ] && [ "$revived" != "$job_id" ]; then
      revived="$job_id"
      revive_updater
    elif [ "$job_state" = running ]; then
      set_aside
    elif [ -n "$created" ] && [ -z "$updater_up" ] && [ "$removals" -lt 3 ]; then
      # Nothing starts it any more once the updater is gone.
      [ "$removals" = 0 ] || sleep 2
      removals=$((removals + 1))
      for runner in $created; do docker rm "$runner" </dev/null >/dev/null 2>&1 || true; done
    elif [ -n "$created" ] && [ "$created_for" -lt 15 ]; then
      created_for=$((created_for + 1))
      sleep 2
    elif [ -n "$updater_up" ]; then
      stop_updater
    else
      break
    fi
  done
  # What it said before its update was set aside.
  [ -n "$dropped" ] || last_record="$record"
  # Nothing else would take down the flag of an update that ended.
  if [ -n "$updater_id" ] && docker cp "$updater_id:/maintenance/active" - </dev/null >/dev/null 2>&1; then
    forget_update
  fi
  # Its containers may have been removed in the middle of an update.
  if [ -z "$updater_id" ] && docker volume ls -q --filter "name=${project}_updater" </dev/null | grep -qx "${project}_updater"; then
    forget_update
    last_record="$forgotten"
  fi
  if [ -n "$waited" ] && [ "$waited" != "$dropped" ] && { [ "$job_id" != "$waited" ] || [ "$job_state" != succeeded ]; }; then
    note "The updater's update to Kaeso $waited_to didn't end well; Instance > Updates in the console says why."
  fi
}

# A container that an update left behind may stand beside the one that runs.
find_updater() {
  updater_id=
  updater_up=
  updater_well=
  listed="$(docker ps -a --filter "label=com.docker.compose.project=$project" --filter label=com.docker.compose.service=updater --format '{{.ID}} {{.State}} {{.Status}}' </dev/null)" ||
    fail "Docker didn't answer. Run the installer again."
  while read -r id state status; do
    case "$state" in
      "") ;;
      exited | created | dead) [ -n "$updater_id" ] || updater_id="$id" ;;
      *)
        updater_id="$id"
        updater_up=yes
        # Without a health check, that it runs has to do.
        case "$state $status" in *"(unhealthy)"* | *"(health: "*) ;; "running "*) updater_well=yes ;; esac
        break ;;
    esac
  done <<EOF
$listed
EOF
  [ -n "$updater_id" ]
}

# Fails when the updater's container is gone.
read_record() {
  job_id='' job_to='' job_state='' job_step=''
  problem="$(mktemp)"
  record="$(docker cp "$updater_id:/state/job.json" - </dev/null 2>"$problem" | LC_ALL=C tr -d '\000 \t\r\n')"
  if [ -z "$record" ] && ! grep -qiE 'could not find the file|no such (file|container)' "$problem"; then
    tail -n 1 "$problem" >&2
    rm -f "$problem"
    fail "Docker couldn't say whether the updater is installing a release, so nothing was changed. Run the installer again."
  fi
  gone=
  ! grep -qi 'no such container' "$problem" || gone=yes
  rm -f "$problem"
  [ -z "$gone" ] || return 1
  job_id="$(recorded id)"
  job_to="$(recorded to)"
  job_state="$(recorded state)"
  job_step="$(recorded step)"
  [ -z "$job_id" ] || [ "$job_id" != "$dropped" ] || job_state=dropped
}

# The containers that run Docker Compose for the updater. The last one replaces the updater after its record says that
# the update ended, and is there for a moment before the updater starts it.
find_runners() {
  runners=
  created=
  [ -n "$job_id" ] || return 0
  listed="$(docker ps -a --filter "label=app.kaeso.updater.runner=$job_id" --format '{{.ID}} {{.State}}' </dev/null)" ||
    fail "Docker didn't answer. Run the installer again."
  while read -r id state; do
    case "$state" in
      created) created="$created $id" ;;
      running | restarting | paused) runners="$runners $id" ;;
    esac
  done <<EOF
$listed
EOF
}

recorded() { printf '%s' "$record" | LC_ALL=C sed -n "s/^[^{]*{\"job\":{[^}]*\"$1\":\"\([^\"]*\)\".*/\1/p"; }

# Fails once a step takes longer than the updater's own limits, or while the updater only keeps restarting: it answers its
# health check through a whole update.
wait_for_update() {
  now="$(date +%s)"
  step="$job_step"
  [ "$job_state" = running ] || step=replacing
  if [ "$waited" != "$job_id" ]; then
    waited="$job_id"
    waited_to="$job_to"
    waited_step=
    well_at="$now"
    say "The updater is installing Kaeso $job_to right now; waiting until it is done"
  fi
  if [ "$waited_step" != "$step" ]; then
    waited_step="$step"
    step_at="$now"
    told_at="$now"
    case "$step" in
      verifying) doing="checking the release" ;;
      downloading) doing="downloading the images" ;;
      switching) doing="switching to the new version" ;;
      migrating) doing="updating the database" ;;
      replacing) doing="replacing itself" ;;
      *) doing=finishing ;;
    esac
    echo "Updater: $doing"
  elif [ $((now - told_at)) -ge 60 ]; then
    told_at="$now"
    echo "Updater: $doing; waiting for $(((now - step_at) / 60)) min now"
  fi
  if [ -n "$updater_well" ] || [ "$step" = replacing ]; then well_at="$now"; fi
  [ $((now - step_at)) -lt 5400 ] && [ $((now - well_at)) -lt 120 ] || return 1
  sleep 2
}

# An updater that stopped in an update, or that this script stopped right after one began, ends it by itself.
revive_updater() {
  if [ -n "$held" ]; then
    start_updater
    return
  fi
  note "The updater stopped while it installed Kaeso $job_to; starting it again, so it finishes or undoes that."
  # It may have ended by the next look, and how it did is said either way.
  waited="$job_id"
  waited_to="$job_to"
  waited_step=
  docker compose up -d --no-recreate updater </dev/null >/dev/null 2>&1 || docker start "$updater_id" </dev/null >/dev/null 2>&1 || true
  well_at="$(date +%s)"
}

# One that is gone is as good as stopped.
stop_container() {
  answer="$(docker stop "$1" </dev/null 2>&1)" && return 0
  case "$answer" in *[Nn]"o such container"*) return 0 ;; esac
  printf '%s\n' "$answer" | tail -n 1 >&2
  return 1
}

stop_updater() {
  held="$updater_id"
  # A terminal that closes sends SIGHUP twice, so nothing cuts short what the first one started.
  trap 'trap "" HUP INT TERM; start_updater' EXIT
  trap 'trap "" HUP INT TERM; exit 129' HUP
  trap 'trap "" HUP INT TERM; exit 130' INT
  trap 'trap "" HUP INT TERM; exit 143' TERM
  stop_container "$updater_id" || fail "The updater couldn't be stopped, so nothing was changed. Run the installer again."
}

start_updater() {
  [ -n "$held" ] || return 0
  # Docker finishes a stop that Ctrl+C cut short here, and a start before that does nothing.
  docker stop "$held" </dev/null >/dev/null 2>&1 || true
  docker start "$held" </dev/null >/dev/null 2>&1 || docker compose start updater </dev/null >/dev/null 2>&1 ||
    note "The updater couldn't be started again. Run the installer again in $here to start it."
  held=
}

set_aside() {
  note "The updater never finished installing Kaeso $job_to, so its update is set aside."
  [ -z "$updater_up" ] || stop_updater
  for runner in $runners; do
    stop_container "$runner" || fail "The updater's update couldn't be stopped, so nothing was changed. Run the installer again."
  done
  aside="$job_id"
  last_record="$record"
  forget_update
  read_record || true
  [ "$job_state" != running ] || fail "The updater's unfinished update couldn't be set aside, so nothing was changed. Run the installer again."
  dropped="$aside"
}

# Marks the update as failed that an updater would go on with at its next start. The mark says that its gateway may still
# have run. Until its new services start, a compose.yaml the update wrote goes back too, or the next start would install
# the release it names. No update runs here, so the flag that has
# Caddy answer that Kaeso is being updated goes in any case. Leaves the record in forgotten.
forget_update() {
  forgotten="$(in_updater_files 'rm -f /maintenance/active
cd /state && cat job.json 2>/dev/null || exit 0
grep -q "\"state\": *\"running\"" job.json || exit 0
if grep -qE "\"applying\": *\"(written|stopping)\"" job.json; then cat compose.yaml.previous >/kaeso/compose.yaml || exit 1; fi
sed -e "s/\"state\": *\"running\"/\"state\": \"failed\"/" -e "s/\"reason\": *null/\"reason\": \"interrupted\"/" -e "s/\"finished_at\": *null/\"set_aside\": true, \"finished_at\": null/" job.json >set-aside.json && mv set-aside.json job.json' | LC_ALL=C tr -d '\000 \t\r\n')" || true
}

# In a container of the install's own that has the updater's files and a shell, as the user who owns them.
in_updater_files() { docker compose run --rm --no-deps -T --user 65532:65532 updater-init sh -c "$1" </dev/null 2>/dev/null; }

# Starting goes on with the release this install went on to, when compose.yaml still names the one before. A person who put
# an older compose.yaml back beside a newer gateway gets that release, as long as it can run on the data.
go_on() {
  named="$(running_version)"
  [ -n "$named" ] || return 0
  beyond "$named"
  [ -n "$later" ] || return 0
  past=0
  if [ -n "$later_runs" ]; then
    migrated_past "$named" "$later" || past=$?
    # It may be migrating right now, ClickHouse also once it is healthy, or have its databases elsewhere.
    if [ "$past" = 1 ] && { [ "$pg" -gt "$known_pg" ] || [ "$ch" -gt "$known_ch" ]; }; then past=2; fi
  fi
  if [ "$past" = 0 ]; then
    note "Kaeso went on to $later already, and $named can't take over its data any more, so it goes on with $later."
  elif never_written "$later"; then
    note "The update to Kaeso $later runs here but didn't get into compose.yaml, which still names $named, so it goes on with $later."
  elif [ "$past" = 1 ]; then
    note "Kaeso $later runs here, but compose.yaml names $named. Its data still fits $named, so it goes back to $named. To return to $later, run the installer with --update --version $later."
    return 0
  else
    note "Kaeso $later runs here, but compose.yaml names $named. It isn't certain that $named can still use its data, so it goes on with $later."
  fi
  update=yes
  version="$later"
  going_on="$named"
}

# Whether the updater's last update installed $1 and didn't get to write compose.yaml, which it does last. One that applied
# a new file wrote it first, so a person put the older one back since.
never_written() {
  record="$last_record"
  [ "$(recorded to)" = "$1" ] || return 1
  case "$record" in *'"applying":"'*) return 1 ;; *'"set_aside":true'*) return 0 ;; esac
  case "$(recorded state)" in
    succeeded) [ -n "$(recorded reason)" ] ;;
    needs_attention)
      [ "$(recorded step)" = online ] || return 0
      case "$record" in *compose.yaml*) return 0 ;; *) return 1 ;; esac ;;
    running | rollback_failed) return 0 ;;
    *) return 1 ;;
  esac
}

# Leaves in later the release this install went on to after $1: the one a gateway runs, also when $1 could still run on its
# data. One that ended, or an update that broke off, may have been undone with a backup since, so the databases decide.
beyond() {
  later=
  later_runs=
  candidate=
  listed="$(docker ps -a --filter "label=com.docker.compose.project=$project" --filter label=com.docker.compose.service=gateway --format '{{.State}}|{{.Image}}|{{.Label "org.opencontainers.image.version"}}|{{.Status}}' </dev/null)" ||
    fail "Docker didn't answer. Run the installer again."
  serves=
  runs=
  while IFS='|' read -r state image label status; do
    # The updater's gateway names its image by digest alone.
    ran="$(printf '%s\n' "$image" | gateway_version)"
    [ -n "$ran" ] || ran="$label"
    case "$ran" in [0-9]*.[0-9]*.[0-9]*) ;; *) ran= ;; esac
    case "$state $status" in "running "*"(healthy)"*) serves=yes ;; esac
    [ "$state" != running ] || runs="$ran"
    if [ "$state" = created ] || [ -z "$ran" ] || ! newer "$ran" "$1"; then continue; fi
    if [ "$state" = running ]; then later="$ran" later_runs=yes; fi
    if [ -z "$candidate" ] || newer "$ran" "$candidate"; then candidate="$ran"; fi
  done <<EOF
$listed
EOF
  [ -z "$later" ] && [ -z "$serves" ] || return 0
  record="$last_record"
  recorded_to="$(recorded to)"
  # Its new gateway may have run: that is the step it starts in. One the updater rolled back never did.
  recorded_state="$(recorded state)"
  case "$record" in *'"set_aside":true'*) recorded_state=set_aside ;; esac
  may_be="$recorded_to"
  case "$(recorded step) $recorded_state" in
    *" failed" | *" rolled_back") recorded_to= ;;
    "migrating "* | "online "*) ;;
    *) recorded_to= ;;
  esac
  case "$record" in *'"migrates":false'*) recorded_to= ;; esac
  # One that succeeded wrote compose.yaml, too, unless it gives a reason: a person put an older one back since.
  [ "$recorded_state" != succeeded ] || [ -n "$(recorded reason)" ] || recorded_to=
  # An update that something cut short may have ended at a step before its gateway ran, while the gateway that is left
  # says that it did.
  case "$(recorded step)" in
    switching | migrating | online) if [ -z "$recorded_to" ] && [ -n "$listed" ] && refuses_its_data; then recorded_to="$may_be"; fi ;;
  esac
  if [ -n "$recorded_to" ] && newer "$recorded_to" "$1" && { [ -z "$candidate" ] || newer "$recorded_to" "$candidate"; }; then
    candidate="$recorded_to"
  fi
  [ -n "$candidate" ] || return 0
  past=0
  migrated_past "$1" "$candidate" || past=$?
  [ "$past" != 2 ] || unsure "$1"
  if [ "$past" = 0 ]; then
    later="$candidate"
  elif [ "$recorded_state" = set_aside ] || [ "$recorded_state" = running ]; then
    # Marked by this run or an earlier one. The databases said that the update changed nothing, so the next start needn't ask them again.
    in_updater_files 'cd /state && sed "s/\"set_aside\": true, //" job.json >set-aside.json && mv set-aside.json job.json' >/dev/null || true
  fi
}

refuses_its_data() { docker compose logs --no-log-prefix --tail 15 gateway </dev/null 2>&1 | grep -q 'migrated by a newer version of Kaeso'; }

# Whether $2, a later release than $1, changed the databases: the last migration they ran, and the last one $1 knows.
# PostgreSQL decides, since a gateway doesn't start on newer data there. On newer data in ClickHouse it runs without
# request logs, as after a backup of PostgreSQL alone was put back, so that counts only for a later release that changed
# nothing else. Fails with 1 when it didn't, and with 2 when that couldn't be found out.
migrated_past() {
  migrations_of "$1" || return 2
  known_pg="$pg" known_ch="$ch"
  last_migration postgres psql -U postgres -d kaeso -tAc 'SELECT max(version) FROM _sqlx_migrations' || return 2
  [ "${last:-0}" -le "$known_pg" ] || return 0
  migrations_of "$2" || return 2
  if [ "$pg" -gt "$known_pg" ] || [ "$ch" -le "$known_ch" ]; then return 1; fi
  docker compose config --services </dev/null 2>/dev/null | grep -qx clickhouse || return 1
  # shellcheck disable=SC2016
  last_migration clickhouse sh -c 'clickhouse-client --user "$CLICKHOUSE_USER" --password "$CLICKHOUSE_PASSWORD" --database "$CLICKHOUSE_DB" --query "SELECT max(version) FROM kaeso_migrations"' || return 2
  [ "${last:-0}" -gt "$known_ch" ]
}

# Leaves the numbers of the last migrations a release knows in pg and ch.
migrations_of() {
  releases="${KAESO_RELEASES_URL:-https://github.com/logicplanes/kaeso/releases}"
  download "$releases/download/v$1/release.json" known.part || {
    rm -f known.part
    return 1
  }
  known="$(tr -d ' \t\r\n' <known.part)"
  rm -f known.part
  pg="$(printf '%s' "$known" | sed -n 's/.*"migrations":{[^}]*"postgres":"0*\([0-9][0-9]*\)_.*/\1/p')"
  ch="$(printf '%s' "$known" | sed -n 's/.*"migrations":{[^}]*"clickhouse":"0*\([0-9][0-9]*\)_.*/\1/p')"
  [ -n "$pg" ] && [ -n "$ch" ]
}

# Leaves the number in last, which is empty before a gateway ever ran.
last_migration() {
  service="$1"
  shift
  docker compose up -d --no-recreate --wait --wait-timeout 300 "$service" </dev/null >/dev/null 2>&1 || return 1
  problem="$(mktemp)"
  if ! last="$(docker compose exec -T "$service" "$@" </dev/null 2>"$problem")"; then
    last=
    grep -qE 'does not exist|UNKNOWN_TABLE' "$problem" || last=unknown
  fi
  rm -f "$problem"
  case "$last" in *[!0-9]*) return 1 ;; esac
}

unsure() {
  [ "$update" != yes ] ||
    fail "Kaeso may have gone on to a newer release than $1 here, and that couldn't be checked, so nothing was changed. Check the connection and docker compose logs postgres in $here, then run the installer again."
  fail "compose.yaml names $1, but Kaeso may have gone on to a newer release, so the installer started and changed none. Run it again with --update, which brings Kaeso to the newest one."
}

# Compose takes a container an update left behind for the service itself, and then fails on it: it never became healthy, or
# has the name the next one needs. Compose calls one that takes over from another `<its id>_<name>` until the other is
# gone, and the updater keeps the one it replaced as `<name>-previous`. One that is the service's only container may hold
# data in a volume without a name, so it gets its name back; the others go.
clear_away() {
  listed="$(docker ps -a --filter "label=com.docker.compose.project=$project" --format '{{.State}} {{.ID}} {{.Names}} {{.Label "com.docker.compose.service"}}' </dev/null)" ||
    fail "Docker didn't answer. Run the installer again."
  # The ones that run come first, so one of them gets the name.
  left="$(printf '%s\n' "$listed" | awk '
    { there[$3] = 1; name = "" }
    substr($3, 13, 1) == "_" && length($3) > 13 && substr($3, 1, 12) !~ /[^0-9a-f]/ { name = substr($3, 14) }
    name == "" && ($4 == "gateway" || $4 == "console") && $3 ~ /-previous$/ { name = substr($3, 1, length($3) - 9) }
    name != "" { line = $2 " " $3 " " name; if ($1 == "running") first[++f] = line; else then[++t] = line }
    END {
      for (i = 1; i <= f + t; i++) {
        split(i <= f ? first[i] : then[i - f], part, " ")
        print (there[part[3]]++ ? "remove" : "rename"), part[1], part[2], part[3]
      }
    }')"
  while read -r what id old name; do
    case "$what" in
      rename)
        note "Renaming $old to $name, which an update that broke off didn't get to."
        docker rename "$id" "$name" </dev/null >/dev/null ||
          fail "The container $old couldn't be renamed to $name. Run the installer again." ;;
      remove)
        note "Removing $old, which an update that broke off left behind."
        { docker stop "$id" && docker rm "$id"; } </dev/null >/dev/null ||
          fail "The container $old couldn't be removed. Remove it with docker rm -f $old and run the installer again." ;;
    esac
  done <<EOF
$left
EOF
}

# docker-proxy turns unhealthy while docker-filter is away, and Compose gives up on a service that is unhealthy already.
# One that starts anew waits for docker-filter first.
refresh_proxy() {
  proxy="$(docker ps --filter "label=com.docker.compose.project=$project" --filter label=com.docker.compose.service=docker-proxy --format '{{.ID}} {{.Status}}' | head -n 1)"
  filter="$(docker ps -q --filter "label=com.docker.compose.project=$project" --filter label=com.docker.compose.service=docker-filter)"
  case "$proxy" in
    "") ;;
    *"(unhealthy)"*) docker stop "${proxy%% *}" ;;
    *) [ -n "$filter" ] || [ -z "$has_filter" ] || docker stop "${proxy%% *}" ;;
  esac
}

# Compose removes every container it replaces before it starts the first new one, and starts Caddy after the gateway. So
# Caddy comes after the others: until then, the one that runs answers that Kaeso isn't back yet, however long the gateway
# takes to update the database. The updater starts once everything else is up: one that starts beside it could install a
# release into containers Compose is still replacing.
start_services() {
  others=
  caddy=
  apart=
  left_out=
  has_updater=
  has_filter=
  for service in $(docker compose config --services 2>/dev/null); do
    case "$service" in
      updater) has_updater=yes ;;
      docker-filter) has_filter=yes ;;
      updater-init | docker-proxy) ;;
      caddy | caddy-init) caddy="$caddy $service" ;;
      gateway | console) others="$others $service" apart="$apart $service" ;;
      *) others="$others $service" ;;
    esac
  done
  failed=
  # shellcheck disable=SC2086
  docker compose up -d --wait --wait-timeout 900 $others || failed=yes
  # A network that changed, such as by EDGE_SUBNET, is only replaced together with Caddy: Compose fails on it, or since
  # 5.7 keeps it and only says so. It takes the others out of it on the way, fails when it does so again, and since 5.2
  # puts them back without the names they are found by. So Kaeso's own containers there start anew. A service from
  # compose.override.yaml keeps its container: a new one would start without the old one's anonymous volumes.
  if grep -qE 'has active endpoints|is not connected to the network|config has changed but it is still used by' "$log"; then
    # shellcheck disable=SC2086
    docker compose rm --stop --force $apart $caddy || return
    # shellcheck disable=SC2086
    if ! docker compose up -d --wait --wait-timeout 900 $others $caddy; then
      left_out="$(tail -n 3 "$log" | grep -oE 'container [^ ]+ is not connected to the network [^ ]+' | tail -n 1)"
      return 1
    fi
  elif [ -n "$failed" ]; then
    return 1
  elif [ -n "$caddy" ]; then
    # shellcheck disable=SC2086
    docker compose up -d --no-deps --wait --wait-timeout 900 $caddy || return
  fi
  [ -n "$has_updater" ] || return 0
  refresh_proxy && docker compose up -d --wait --wait-timeout 900 updater && held=
}

# The new compose.yaml only replaces the install's once its hash matches the release's manifest. It is written in place,
# so the file keeps the owner and mode the updater relies on.
update_compose() {
  releases="${KAESO_RELEASES_URL:-https://github.com/logicplanes/kaeso/releases}"
  if [ "$version" = latest ]; then
    from="$releases/latest/download"
  else
    from="$releases/download/v${version#v}"
  fi
  for file in release.json compose.yaml; do
    download "$from/$file" "$file.part" || {
      rm -f release.json.part compose.yaml.part
      fail "Couldn't download $from/$file. Check the version and the connection, and run the installer again."
    }
  done
  manifest="$(tr -d ' \t\r\n' <release.json.part)"
  want="$(printf '%s' "$manifest" | sed -n 's/.*"compose":{[^}]*"sha256":"\([0-9a-f]\{64\}\)".*/\1/p')"
  target="$(printf '%s' "$manifest" | sed -n 's/^{.*"version":"\([^"]*\)".*/\1/p')"
  if [ -z "$want" ] || [ "$(sha256 compose.yaml.part)" != "$want" ]; then
    rm -f release.json.part compose.yaml.part
    fail "The downloaded compose.yaml doesn't match its release's manifest, so the install stays as it is. Run the installer again."
  fi
  rm -f release.json.part
  since="$(printf '%s' "$manifest" | sed -n 's/^{.*"manual_since":"\([^"]*\)".*/\1/p')"
  if [ -n "$going_on" ] && [ -n "$since" ] && newer "$since" "$going_on"; then
    rm -f compose.yaml.part
    fail "Kaeso went on to $target, which asks for steps by hand, so nothing was changed. Read https://github.com/logicplanes/kaeso/releases/tag/v$target, do what it lists, then run the installer again with --update --version $target."
  fi
  if [ -z "$going_on" ]; then
    beyond "$target"
    if [ -n "$later" ]; then
      rm -f compose.yaml.part
      fail "Kaeso went on to $later here, which is newer than $target, and its data only moves forward. To install a particular release, give it with --version."
    fi
  fi
  running="$(running_version)"
  # After an update that stopped halfway, compose.yaml.previous is already the compose.yaml of the release that runs.
  halfway="$(left_running)" || halfway=
  [ -z "$halfway" ] || running="$halfway"
  if [ "$running" = "$target" ]; then
    if [ -n "$halfway" ]; then
      cat compose.yaml.part >compose.yaml
      rm -f compose.yaml.previous
    fi
    rm -f compose.yaml.part
    say "Kaeso $target is installed in $here already; starting it"
    return 0
  fi
  if [ -n "$running" ] && newer "$running" "$target"; then
    rm -f compose.yaml.part
    fail "Kaeso $running runs here, which is newer than $target. To install a particular release, give it with --version."
  fi
  # A refused update puts back the backup an earlier update left; the x keeps its trailing newlines.
  earlier=
  if [ -z "$halfway" ]; then
    [ ! -f compose.yaml.previous ] || earlier="$(cat compose.yaml.previous; echo x)"
    cp compose.yaml compose.yaml.previous
  fi
  cat compose.yaml.part >compose.yaml
  rm -f compose.yaml.part
  updated="${running:-the previous release}"
  say "Updating Kaeso in $here from ${running:-its release} to $target"
}

# A run that stopped after it wrote the new compose.yaml, such as on a failed image pull, left the gateway
# on the older release compose.yaml.previous names; this prints that release. The updater keeps a gateway
# it replaced as …-previous, with the same Compose labels.
left_running() {
  [ -f compose.yaml.previous ] || return 1
  container="$(docker compose ps -a --format '{{.Name}} {{.ID}}' gateway </dev/null 2>/dev/null | awk '$1 !~ /-previous$/ && $1 !~ /^[0-9a-f]+_/ { print $2; exit }')"
  [ -n "$container" ] || return 1
  started="$(docker inspect --format '{{.Config.Image}}' "$container" </dev/null 2>/dev/null | gateway_version)"
  written="$(running_version)"
  [ -n "$started" ] && [ -n "$written" ] && [ "$started" = "$(gateway_version <compose.yaml.previous)" ] && newer "$written" "$started" || return 1
  printf '%s\n' "$started"
}

# Starting now switches releases as the update that stopped halfway would have.
unfinished_update() {
  started="$(left_running)" || return 1
  target="$(running_version)"
  updated="$started"
  earlier=
  say "Updating Kaeso in $here from $started to $target"
}

# The gateway checks the install's settings before anything stops: once it has started on a release
# that migrates the databases, the previous release can't run on them, and a gateway that refuses
# them never starts. A gateway without the check answers with a usage error (2) and goes on as before.
check_settings() {
  [ -z "$fresh" ] || return 0
  status=0
  checked="$(docker compose run --rm --no-deps -T gateway config check </dev/null 2>&1)" || status=$?
  case $status in 0 | 2) return 0 ;; esac
  if [ -z "$updated" ]; then
    # Compose answers its own errors with 1 too; up and explain_failure explain those better.
    printf '%s\n' "$checked" | grep -q '^Error: configuration: ' || return 0
    printf '%s\n' "$checked" | tail -n 5 >&2
    fail "Kaeso refused this install's settings, so the installer doesn't start it. Correct them in .env, compose.override.yaml or the configuration file, then run the installer again."
  fi
  stays="this install keeps running $updated"
  if [ -n "${going_on:-}" ] || [ "${runs:-}" = "$target" ]; then stays="nothing was started or changed"; fi
  cat compose.yaml.previous >compose.yaml
  if [ -n "${earlier:-}" ]; then
    printf '%s' "${earlier%x}" >compose.yaml.previous
  else
    rm -f compose.yaml.previous
  fi
  printf '%s\n' "$checked" | tail -n 5 >&2
  fail "Kaeso $target refused this install's settings, so $stays. Correct them in .env, compose.override.yaml or the configuration file, then run the installer again; the release notes and https://docs.kaeso.app/self-hosting/upgrades say what changed."
}

# A download that failed may only have been cut off. What Docker says to the second one tells why it failed.
download_again() {
  said="$(docker compose pull --quiet </dev/null 2>&1)" && return 0
  printf '%s\n' "$said" | tail -n 1 >&2
  case "$said" in
    *[Nn]"o space left on device"*) fail "$(disk_is_full) and run the installer again. Kaeso's images take about 5 GB." ;;
    *oomanyrequests* | *"oo many requests"* | *"oo Many Requests"*)
      fail "The registry takes no more downloads from this address for now, so Kaeso's images are incomplete. Wait an hour, or sign in with docker login, and run the installer again." ;;
  esac
  fail "Couldn't download Kaeso's images. Check that this machine reaches ghcr.io and Docker Hub on port 443, and run the installer again."
}

# Nothing where Docker's disk isn't this machine's, as with Docker Desktop.
free_megabytes() {
  root="$(docker info --format '{{.DockerRootDir}}' </dev/null 2>/dev/null)" || root=
  [ ! -d "$root" ] || df -Pm "$root" 2>/dev/null | awk 'NR == 2 { print $4 }'
}

disk_is_full() {
  free="$(free_megabytes)"
  printf '%s' "Docker's disk is full${free:+ ($free MB free)}. Free some space, for example with docker image prune --all, which deletes the images no container uses,"
}

is_install() {
  [ -f "$1/compose.yaml" ] && [ -f "$1/.env" ] && grep -q '^KAESO_DOMAIN=' "$1/.env" 2>/dev/null
}

updater_on() { docker compose config --services </dev/null 2>/dev/null | grep -qx updater; }

token_in_a_file() { grep -qs 'KAESO_UPDATER_TOKEN_FILE' compose.override.yaml; }

has_token() { grep -q '^KAESO_UPDATER_TOKEN' .env || token_in_a_file; }

# What this run asks for counts, then what an earlier one chose. One that somebody turned on in .env since is on.
choose_updater() {
  if [ "$updater" = no ]; then
    if updater_on || [ -n "${updater_id:-}" ]; then turn_off_updater; fi
    grep -q '^KAESO_NO_UPDATER=yes$' .env || add_setting "KAESO_NO_UPDATER=yes"
  elif [ "$updater" = yes ] || updater_on || ! grep -q '^KAESO_NO_UPDATER=yes$' .env; then
    turn_on_updater
    return
  fi
  say "The updater is off, so Kaeso updates only by hand. To turn it on, run the installer with --updater."
}

turn_off_updater() {
  say "Turning off the updater"
  # Releases before 0.9.0 have no docker-filter, and Compose refuses a name it doesn't know. Without any name it would
  # remove every service.
  its_own="$(docker compose --profile updater config --services </dev/null 2>/dev/null | grep -xE 'updater|updater-init|docker-proxy|docker-filter')" || its_own=
  # shellcheck disable=SC2086
  if [ -z "$its_own" ] || ! docker compose --profile updater rm --stop --force $its_own </dev/null >/dev/null 2>&1; then
    fail "The updater couldn't be removed, so it stays on. docker compose config in $here shows whether Docker Compose can read this install's files."
  fi
  held=
  # shellcheck disable=SC2016
  rewrite_env '
    /^(KAESO_UPDATER_TOKEN|KAESO_DIR)=/ { next }
    /^COMPOSE_PROFILES=/ {
      n = split(plain(substr($0, 18)), on, ","); left = ""
      for (i = 1; i <= n; i++) if (on[i] != "updater" && on[i] != "") left = left (left == "" ? "" : ",") on[i]
      if (left == "") next
      $0 = "COMPOSE_PROFILES=" left
    }
    { print }'
  ! token_in_a_file ||
    note "The updater's token is in a file that compose.override.yaml names; take it out there, too, or the console says that the updater doesn't answer."
}

# Written in place, so the file keeps its owner and mode. plain() is a list as Compose reads it: without quotes, spaces
# and what follows a #.
rewrite_env() {
  # shellcheck disable=SC2016
  awk "$1"'
    function plain(value) { sub(/[ \t]#.*/, "", value); gsub(/["\047 \t]/, "", value); return value }' .env >.env.part && cat .env.part >.env
  rm -f .env.part
}

# The updater is what installs new releases, in the update window or with Update now. Its proxy speaks Docker API 1.44, which Docker Engine 25 brought.
turn_on_updater() {
  ! has_token || { [ "$updater" = yes ] && ! updater_on; } || return 0
  engine="$(docker version --format '{{.Server.Version}}' </dev/null 2>/dev/null)" || engine=
  if ! at_least "$engine" 25 0; then
    note "The updater needs Docker Engine 25 or newer, and this is ${engine:-an older one}, so Kaeso updates by hand here: https://docs.kaeso.app/self-hosting/upgrades#update-by-hand"
    return 0
  fi
  [ -n "$fresh" ] || say "Turning on the updater, so Kaeso can install new releases. To keep it off, run the installer with --no-updater."
  rewrite_env '!/^KAESO_NO_UPDATER=/'
  has_token || add_setting "KAESO_UPDATER_TOKEN=$(secret)$(secret)"
  grep -q '^KAESO_DIR=' .env || add_setting "KAESO_DIR=$here"
  if ! grep -q '^DOCKER_SOCKET=' .env && socket="$(rootless_socket)"; then add_setting "DOCKER_SOCKET=$socket"; fi
  if grep -q '^COMPOSE_PROFILES=' .env; then
    # shellcheck disable=SC2016
    rewrite_env '
    /^COMPOSE_PROFILES=/ && ("," plain(substr($0, 18)) ",") !~ /,updater,/ {
      on = plain(substr($0, 18)); $0 = "COMPOSE_PROFILES=" on (on == "" ? "" : ",") "updater"
    }
    { print }'
  else
    add_setting "COMPOSE_PROFILES=updater"
  fi
}

# Rootless Docker keeps its socket in the user's runtime folder instead of /var/run/docker.sock.
rootless_socket() {
  docker info --format '{{.SecurityOptions}}' </dev/null 2>/dev/null | grep -q rootless || return 1
  host="$(docker context inspect --format '{{.Endpoints.docker.Host}}' </dev/null 2>/dev/null)" || return 1
  case "$host" in
    unix://*) printf '%s\n' "${host#unix://}" ;;
    *) return 1 ;;
  esac
}

# Caddy signs these itself instead of asking a public certificate authority.
own_certificate() {
  case "$1" in
    localhost | *.localhost | *.local | *.internal | *.home.arpa | :*) return 0 ;;
    *[!0-9.]*) return 1 ;;
    *) return 0 ;;
  esac
}

resolves() {
  if command -v getent >/dev/null 2>&1; then
    getent hosts "$1" >/dev/null 2>&1
  elif command -v dscacheutil >/dev/null 2>&1; then
    dscacheutil -q host -a name "$1" 2>/dev/null | grep -q address
  elif command -v host >/dev/null 2>&1; then
    host "$1" >/dev/null 2>&1
  else
    return 0
  fi
}

check_dns() {
  own_certificate "$1" && return 0
  resolves "$1" && return 0
  if can_ask; then
    ask "$1 has no DNS record yet, so Caddy can't get its certificate. Install anyway? [y/N] "
    case "$answer" in
      y | Y | yes | Yes) return 0 ;;
      *) fail "Point an A or AAAA record for $1 at this server, wait until it resolves, and run the installer again. To try Kaeso first, use --domain localhost." ;;
    esac
  fi
  note "$1 has no DNS record yet, so Caddy can't get its certificate. Point an A or AAAA record at this server; Caddy keeps trying until it resolves."
}

# Whether people open Kaeso at the domain itself, with a certificate from a public authority.
browsers_come_here() {
  own_certificate "$domain" && return 1
  case "$(setting KAESO_PUBLIC_URL)" in "" | "https://$domain") return 0 ;; *) return 1 ;; esac
}

# Asked in Caddy's container, so nothing between here and Kaeso matters, such as a certificate or a firewall. An install
# with a proxy in Caddy's place, or without wget there, can't be asked, and that is no failure.
gateway_silent() {
  [ -n "$(docker compose ps -q --status running caddy </dev/null 2>/dev/null)" ] || return 1
  status=0
  docker compose exec -T caddy wget -q -T 5 -O /dev/null http://gateway:8080/platform/v1/auth/methods </dev/null >/dev/null 2>&1 || status=$?
  [ "$status" -gt 0 ] && [ "$status" -lt 126 ]
}

# Asks everywhere Docker publishes Caddy, whatever proxy stands before it and wherever the domain points. Leaves how curl
# ended in said, preferring an answer to a place that has none.
ask_caddy() {
  said=
  for place in $places; do
    case "$place" in
      0.0.0.0:* | '[::]:'*) hosts='127.0.0.1 [::1]' ;;
      *) hosts="${place%:*}" ;;
    esac
    for host in $hosts; do
      status=0
      curl "-gfsS${1:-}" -o /dev/null --max-time 5 --noproxy '*' --resolve "$name:${place##*:}:$host" "$scheme://$name:${place##*:}/platform/v1/auth/methods" </dev/null 2>/dev/null || status=$?
      [ "$status" != 0 ] || return 0
      case "$said" in "" | 7 | 28) said="$status" ;; esac
    done
  done
  return 1
}

# Containers can all be healthy while Caddy still sends everyone away. Fails with 1 when Kaeso doesn't answer, and with 2
# when it does, but Caddy has no certificate for its domain or can't be reached from here. Leaves in untrusted whether this
# machine doubts the certificate; browsers may know the authority that signed it.
answers() {
  name="$domain" inside=443 scheme=https insecure=k
  case "$domain" in
    :*) name=localhost inside="${domain#:}" scheme=http ;;
    *) ! browsers_come_here || insecure= ;;
  esac
  said=
  untrusted=
  places=
  # One line for each address it is published on, IPv6 in brackets except in earlier releases of Compose. 0 is a port
  # that isn't published.
  ! command -v curl >/dev/null 2>&1 ||
    places="$(docker compose port caddy "$inside" </dev/null 2>/dev/null | sed -n -e '/:0$/d' -e 's/^:::/[::]:/' -e '/^[^:].*:[0-9][0-9]*$/p')" || places=
  tries=0
  while :; do
    if [ -n "$places" ]; then
      ! ask_caddy "$insecure" || return 0
      case "$name$insecure" in
        localhostk) ;;
        *k)
          case "$said" in 7 | 22 | 28) ;; *) gateway_silent || return 0 ;; esac ;;
        *)
          case "$said" in 51 | 60) untrusted=yes; ! ask_caddy k || return 0; untrusted= ;; esac ;;
      esac
    else
      gateway_silent || return 0
    fi
    tries=$((tries + 1))
    [ "$tries" -lt 30 ] || break
    if [ "$tries" = 3 ] && [ -z "$insecure" ]; then
      case "$said" in 7 | 22 | 28) ;; *) say "Waiting for the certificate of $domain, up to a minute" ;; esac
    fi
    sleep 2
  done
  if [ -z "$places" ] || [ "$name" = localhost ] || [ "$said" = 22 ] || gateway_silent; then return 1; fi
  return 2
}

# The model API's own hostname, which .env may name: its DNS record and its certificate, since the domain's say nothing
# about them. Leaves the check to a proxy or a certificate of your own before Caddy.
check_api_address() {
  api="$(setting KAESO_API_URL)"
  api="${api%/}"
  [ -n "$api" ] && [ "$api" != "$(address)" ] && browsers_come_here || return 0
  name="$(clean_domain "$api")" || return 0
  name="${name%%:*}"
  own_certificate "$name" && return 0
  if ! resolves "$name"; then
    note "This machine finds no DNS record for $name, where apps reach the model API. Point an A or AAAA record at this server's public address, as for $domain."
    return 0
  fi
  [ -n "$places" ] || return 0
  tries=0
  while [ "$tries" -lt 15 ]; do
    # 22 is Kaeso's own 404: this name serves only the model API.
    if ask_caddy || [ "$said" = 22 ]; then return 0; fi
    tries=$((tries + 1))
    sleep 2
  done
  case "$said" in
    51 | 60) note "This machine doesn't trust the certificate Caddy has for $name, where apps reach the model API." ;;
    *) note "$api doesn't answer yet: Caddy has no certificate for it. docker compose logs caddy in $here shows how far it is." ;;
  esac
}

# What keeps the domain from reaching Kaeso, as far as it can be told from here and from what the certificate authority
# answered Caddy, which names the kind of problem: https://datatracker.ietf.org/doc/html/rfc8555#section-6.7
explain_unreached() {
  now="$(date +%s)"
  refusals="$(docker compose logs --no-log-prefix --tail 200 caddy </dev/null 2>/dev/null | grep 'could not get certificate' | sed -n -e "s/\\\\\"/'/g" -e 's/.*"ts":\([0-9]*\).*"error":"\([^"]*\)".*/\1 \2/p')"
  answer="$(printf '%s\n' "$refusals" | grep 'acme:error:' | tail -n 1)"
  [ -n "$answer" ] || answer="$(printf '%s\n' "$refusals" | tail -n 1)"
  ago=
  if [ -n "$answer" ]; then
    ago="$(((now - ${answer%% *}) / 60)) min ago"
    answer="${answer#* }"
  fi
  look="Point an A or AAAA record at this server's public address. nslookup $domain shows where it points."
  why="Caddy has no certificate for it."
  how="docker compose logs caddy in $here shows how far it is."
  case "$answer" in
    *:error:dns*NXDOMAIN* | *:error:dns*"o valid "*) why="it has no DNS record." how="$look" ;;
    *:error:dns*) why="the certificate authority couldn't look up its DNS record." how="nslookup $domain shows whether its name servers answer; whoever hosts its DNS can tell why they don't." ;;
    *:error:connection*)
      why="a firewall blocks port 80 or 443, or its DNS record points at another server."
      how="Open both ports on this machine and at your hosting provider. From another network, curl -I http://$domain has to answer, and nslookup $domain has to show this server's public address." ;;
    *:error:unauthorized* | *:error:tls*) why="another server answers there." how="$look" ;;
    *"performing request"*)
      why="Caddy can't connect to the certificate authority."
      how="Let this machine open connections to the internet on port 443." ;;
    "")
      case "$said" in
        7 | 28) why="port 443 doesn't answer on this machine." how="Check this machine's firewall. docker compose ps caddy in $here shows whether Caddy runs and on which ports." ;;
      esac ;;
  esac
  ! browsers_come_here || resolves "$domain" || why="this machine finds no DNS record for it." how="$look"
  note "$(address) doesn't reach Kaeso yet: $why $how"
  case "$answer" in
    "") ;;
    *acme:error:*) note "The certificate authority answered $ago: $answer" ;;
    *) note "Caddy said $ago: $answer" ;;
  esac
  [ "$said" = 7 ] || [ "$said" = 28 ] || note "Caddy keeps trying by itself. After you changed something, docker compose restart caddy in $here tries again at once."
}

# What the installer may say at the end.
running_at() {
  if [ -n "${unreached:-}" ]; then
    echo "Kaeso is running on this machine, but $(address) doesn't reach it yet"
  else
    echo "Kaeso is running at $(address)"
  fi
}

open_link() {
  [ "$open_browser" = yes ] && [ -t 1 ] && [ -z "${SSH_CONNECTION:-}" ] || return 0
  if [ "$(uname -s)" = Darwin ]; then
    opener=open
  elif { [ -n "${DISPLAY:-}" ] || [ -n "${WAYLAND_DISPLAY:-}" ]; } && command -v xdg-open >/dev/null 2>&1; then
    opener=xdg-open
  else
    return 0
  fi
  if "$opener" "$1" </dev/null >/dev/null 2>&1; then
    echo
    echo "It's open in your browser."
  fi
}

# Docker hands what a container prints to its logging driver, which may keep it, so the key comes out of a container
# that logs nothing, into a file only this user can read.
create_master_key() {
  say "Creating the master key"
  (umask 077 && docker run --rm --log-driver none "$1" master-key generate </dev/null >master-keys.part)
  mv master-keys.part master-keys
  # The gateway reads the key as user 65532. Docker Desktop, Colima and OrbStack read the folder as you instead.
  if [ "$(uname -s)" = Darwin ] || docker info --format '{{.OperatingSystem}}' </dev/null | grep -q 'Docker Desktop'; then
    chmod 0400 master-keys
  else
    docker run --rm --user 0:0 -v "$here:/kaeso" --entrypoint sh "$2" \
      -c "chown 65532:$(id -g) /kaeso/master-keys && chmod 0440 /kaeso/master-keys" </dev/null
  fi
}

say_setup_command() {
  binary=kaeso-instance
  status=0
  docker compose exec -T gateway "$binary" --version </dev/null >/dev/null 2>&1 || status=$?
  case $status in 126 | 127) binary=kaeso ;; esac
  say "$(running_at). If it has no users yet, print the one-time setup link in $here with: docker compose exec gateway $binary setup-link"
}

# Someone who invites a person has to know before that no email goes out.
say_no_email() {
  [ "$(setting KAESO_MAIL_TRANSPORT)" = log ] || return 0
  say "It sends no email yet, so invitations and sign-in links reach nobody. Add your SMTP server to $here/.env: https://docs.kaeso.app/self-hosting/email"
  # --version may have installed a release from before this command.
  docker compose exec -T gateway kaeso-instance user invite-link --help </dev/null >/dev/null 2>&1 || return 0
  say "Until then, print the link to someone's invitation in $here with: docker compose exec gateway kaeso-instance user invite-link <email>"
}

# exec, not a one-off container: what a container prints goes to Docker's logging driver, and the
# link signs up the first admin. Releases before kaeso-instance, which --version may install, call it kaeso.
print_setup_link() {
  log="$(mktemp)"
  binary=kaeso-instance
  status=0
  setup="$(docker compose exec -T gateway "$binary" setup-link </dev/null 2>"$log")" || status=$?
  if [ "$status" -eq 126 ] || [ "$status" -eq 127 ] || { [ "$status" -ne 0 ] && grep -q 'executable file not found' "$log"; }; then
    binary=kaeso
    status=0
    setup="$(docker compose exec -T gateway "$binary" setup-link </dev/null 2>"$log")" || status=$?
  fi
  link="$(printf '%s\n' "$setup" | grep -m1 -oE 'https?://[^[:space:]]*/setup#token=[^[:space:]]+' || true)"
  if [ -n "$link" ]; then
    if [ -n "${unreached:-}" ]; then
      say "$(running_at). Once it does, open this link to create the first user:"
    else
      say "Kaeso is running. Open this link to create the first user:"
    fi
    echo
    printf '%s\n' "$setup"
    [ -n "${unreached:-}" ] || open_link "$link"
  elif [ "$status" -ne 0 ]; then
    tail -n 5 "$log" >&2
    say "$(running_at). The installer couldn't print the setup link. Print it in $here with: docker compose exec gateway $binary setup-link"
  else
    say "$(running_at). Sign in there${unreached:+ once it does}."
  fi
  rm -f "$log"
}

address() {
  url="$(setting KAESO_PUBLIC_URL)"
  if [ -n "$url" ]; then
    echo "$url"
  else
    case "$domain" in
      :*) echo "http://localhost$domain" ;;
      *) echo "https://$domain" ;;
    esac
  fi
}

port_taken() {
  command -v curl >/dev/null 2>&1 || return 1
  curl -s -o /dev/null --connect-timeout 2 "http://127.0.0.1:$1/" </dev/null
  case $? in
    7 | 28) return 1 ;;
    *) return 0 ;;
  esac
}

# Ports 80 and 443 are often taken on a computer, so a localhost install moves to the first free pair; a real domain
# needs them for its certificate.
free_ports() {
  case "$domain" in :*) return 0 ;; esac
  port_taken 80 || port_taken 443 || return 0
  if [ "$domain" != localhost ]; then
    port=443
    ! port_taken 80 || port=80
    fail "Port $port on this machine is taken by another program, so Caddy can't serve Kaeso or get its certificate. Stop that program, or let it forward to Kaeso (https://docs.kaeso.app/self-hosting/domains-and-tls#use-your-own-reverse-proxy), and run the installer again."
  fi
  for https in 8443 9443 10443 11443; do
    http=$((https - 363))
    if ! port_taken "$https" && ! port_taken "$http"; then
      cat >compose.override.yaml <<EOF
# Ports 80 and 443 were taken when Kaeso was installed, so Caddy answers on these.
services:
  caddy:
    ports: !override
      - "$http:80"
      - "$https:443"
      - "$https:443/udp"
EOF
      grep -q '^KAESO_PUBLIC_URL=' .env || echo "KAESO_PUBLIC_URL=https://localhost:$https" >>.env
      note "Ports 80 and 443 are taken on this machine, so Kaeso answers on https://localhost:$https."
      return 0
    fi
  done
  fail "Ports 80 and 443 are taken on this machine, and so are 8443, 9443, 10443 and 11443. Free one of them and run the installer again."
}

over_ssh_hint() {
  [ -n "${SSH_CONNECTION:-}" ] || return 0
  echo "You're connected over SSH, and https://localhost only opens in a browser on this machine."
  echo "To use Kaeso from your computer, point a domain at this server, set KAESO_DOMAIN in .env to it and run docker compose up -d in $here."
  server="$(printf '%s\n' "$SSH_CONNECTION" | awk '{print $3}')"
  case "$server" in
    10.* | 127.* | 192.168.* | 172.1[6-9].* | 172.2[0-9].* | 172.3[01].* | *:*) ;;
    *.*.*.*) echo "Without a domain of your own, $(printf '%s' "$server" | tr . -).sslip.io points at this server." ;;
  esac
  echo
}

explain_failure() {
  if [ -n "${left_out:-}" ]; then
    container="${left_out#container }"
    container="${container%% *}"
    service="$(docker inspect --format '{{index .Config.Labels "com.docker.compose.service"}}' "$container" </dev/null 2>/dev/null)" || service="$container"
    rm -f "$1"
    fail "Kaeso didn't start: Docker's network ${left_out##* } changed, and the service $service, which isn't one of Kaeso's own, is still set to use it. Take $service out of that network in compose.override.yaml, or stop and remove it with docker compose rm --stop $service, and run the installer again."
  fi
  if grep -qE 'address already in use|port is already allocated' "$1"; then
    port="$(grep -oE '[0-9.]*:(80|443)[^0-9]' "$1" | grep -oE '(80|443)' | head -n 1)"
    rm -f "$1"
    docker compose down </dev/null >/dev/null 2>&1 || true
    fail "Port ${port:-80 or 443} on this machine is taken by another program, so Caddy can't serve Kaeso. Stop that program, or let it forward to Kaeso (https://docs.kaeso.app/self-hosting/domains-and-tls#use-your-own-reverse-proxy), and run the installer again."
  fi
  if grep -q 'Pool overlaps' "$1"; then
    rm -f "$1"
    fail "Another Docker network uses the range of Kaeso's edge network. Set EDGE_SUBNET in .env to a free range, such as 10.83.31.0/24, and run the installer again."
  fi
  tail -n 5 "$1" >&2
  rm -f "$1"
  for service in $(docker compose ps -a --format '{{.Service}}|{{.State}}|{{.Health}}|{{.ExitCode}}' </dev/null | awk -F'|' '($2 != "running" && $4 != "0") || $3 == "unhealthy" || $2 == "restarting" {print $1}' | sort -u); do
    printf '\n%s, the last lines of its log:\n' "$service" >&2
    docker compose logs --no-log-prefix --tail 15 "$service" </dev/null >&2 || true
  done
  # A database without room often can't even log that.
  free="$(free_megabytes)"
  if [ "${free:-1000}" -lt 100 ] 2>/dev/null; then
    fail "Kaeso didn't start. $(disk_is_full) and run the installer again."
  fi
  if refuses_its_data; then
    fail "Kaeso didn't start: a newer release changed its database already, and an older one can't run on it. Run the installer again with --update, which brings Kaeso to the newest release."
  fi
  [ -z "$updated" ] || note "The compose.yaml of $updated is in compose.yaml.previous. Going back to it needs the database backup from before the update: https://docs.kaeso.app/self-hosting/upgrades#downgrade"
  fail "Kaeso didn't start. Fix the cause above and run the installer again; docker compose logs in $here shows more."
}

main "$@"
