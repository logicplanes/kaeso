#!/usr/bin/env bash
# fresh.sh VERSION: Kaeso on systems that have just been set up, each in a container of its own with systemd and its own Docker, and
# what the installer and the updater say when something is missing. FROM is the release the updater cases start from.
. "$(dirname "$0")/common.sh"
to=$1 from=${2:-0.11.2}; only=${ONLY:-.}
exec > >(tee "$OUT/again.txt") 2>&1
box() { # name image [docker run options]
  local n=$1 i=$2; shift 2
  docker image inspect "box-$i" >/dev/null 2>&1 || printf 'FROM %s\nRUN apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -y -qq systemd systemd-sysv dbus curl ca-certificates python3 iptables iproute2 >/dev/null\nCMD ["/sbin/init"]\n' "$i" | docker build -q -t "box-$i" - >/dev/null
  docker rm -fv "$n" >/dev/null 2>&1
  docker run -d --name "$n" --hostname "$n" --privileged --cgroupns=private --tmpfs /run --tmpfs /run/lock --tmpfs /tmp:exec -v "$HERE:/b27:ro" $([[ "$*" == *var/lib* ]] || echo "-v /var/lib/docker -v /var/lib/containerd") "$@" "box-$i" >/dev/null || return 1
  sleep 4
}
in_() { local n=$1; shift; docker exec -e KAESO_NO_OPEN=yes -w /root "$n" bash -c "$*"; }
drop() { docker rm -fv "$1" >/dev/null 2>&1; }
run_() { [[ $1 =~ $only ]]; }
installs='curl -fsSL '$R'/download/v'$to'/install.sh | sh -s --'
clean() { sed -E 's/#token=.*/#token=…/'; }

ready() { box "$1" debian:13 "${@:2}" && in_ "$1" 'curl -fsSL https://get.docker.com | sh >/dev/null 2>&1; docker version --format "{{.Server.Version}}"'; }
small() { # MB name: a disk of its own for Docker
  umount /mnt/small 2>/dev/null; sudo umount /mnt/small 2>/dev/null; sudo mkdir -p /mnt/small; rm -f small.img; truncate -s "$1M" small.img; mkfs.ext4 -q -F small.img; sudo mount -o loop small.img /mnt/small; sudo mkdir -p /mnt/small/docker /mnt/small/containerd
}
disk=(-v /mnt/small/docker:/var/lib/docker -v /mnt/small/containerd:/var/lib/containerd)

say "a domain without DNS"; ready mm; in_ mm "curl -fsSLo i.sh $R/download/v$to/install.sh; sh i.sh --domain kaeso.nowhere.example.com </dev/null 2>&1 | sed -E 's/#token=.*/#token=…/'; echo \"-> \${PIPESTATUS[0]}\""; drop mm
say "the images fit, then the disk is full before anything starts: the new installer"; small 6000; ready mm "${disk[@]}"
in_ mm "curl -fsSLo c.yaml $R/download/v$to/compose.yaml; grep -oE 'image: .*' c.yaml | sed 's/image: //' | grep -v '\\$' | sort -u | xargs -n1 -P4 docker pull -q >/dev/null; a=\$(df -m --output=avail /var/lib/docker | tail -n1); fallocate -l \$((a-20))M /var/lib/docker/fill; sh /b27/install-new.sh --version $to </dev/null 2>&1 | tail -n 4; echo \"-> \${PIPESTATUS[0]}\""; drop mm
small 9000; ready mm "${disk[@]}"; say "an install of $from for the updater"
in_ mm "curl -fsSLo o.sh $R/download/v$from/install.sh; sh o.sh --version $from </dev/null > install.txt 2>&1; echo \"-> \$?\"; python3 /b27/person.py setup https://localhost \"\$(grep -oE 'https?://[^ ]*/setup#token=[^ ]+' install.txt | head -n1)\" state.json"
say "updater: the disk is full"; in_ mm "a=\$(df -m --output=avail /var/lib/docker | tail -n1); fallocate -l \$((a-60))M /var/lib/docker/fill; df -m /var/lib/docker | tail -n1; python3 /b27/person.py update https://localhost state.json; rm /var/lib/docker/fill"
say "updater: containers can't open connections to the internet"; in_ mm "iptables -I DOCKER-USER -p tcp --dport 443 -j REJECT; python3 /b27/person.py update https://localhost state.json; iptables -D DOCKER-USER 1"
say "both gone again"; in_ mm "python3 /b27/person.py update https://localhost state.json"
drop mm
