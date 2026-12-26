#!/usr/bin/env bash
# fresh.sh VERSION: Kaeso on systems that have just been set up, each in a container of its own with systemd and its own Docker, and
# what the installer and the updater say when something is missing. FROM is the release the updater cases start from.
. "$(dirname "$0")/common.sh"
to=$1 from=${2:-0.11.2}; only=${ONLY:-.}
exec > >(tee "$OUT/fresh.txt") 2>&1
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

if run_ systems; then
  for i in debian:13 debian:12 ubuntu:24.04 ubuntu:26.04 ubuntu:22.04; do
    n="s-${i//[:.]/-}"; say "$i, nothing on it, as root: --install-docker"; box "$n" "$i" || continue
    s=$(date +%s); in_ "$n" "$installs --install-docker --version $to" 2>&1 | clean; echo "-> ended with ${PIPESTATUS[0]} after $(( $(date +%s) - s )) s"
    in_ "$n" 'curl -sk -o /dev/null -w "page %{http_code}\n" https://localhost/; docker --version; cd kaeso && docker compose ps --format "{{.Service}} {{.Status}}"; stat -c "%a %U %n" .env master-keys'
    if [ "$i" = debian:13 ]; then
      say "$i: the same command again"; in_ "$n" "$installs --install-docker" 2>&1 | clean; echo "-> ${PIPESTATUS[0]}"
      say "$i: someone who isn't root and isn't in the docker group"; in_ "$n" "useradd -m ada; su ada -c 'cd; $installs'"; ends
    fi
    drop "$n"
  done
fi

ready() { box "$1" debian:13 "${@:2}" && in_ "$1" 'curl -fsSL https://get.docker.com | sh >/dev/null 2>&1; docker version --format "{{.Server.Version}}"'; }

if run_ nodocker; then
  say "no Docker and no terminal to ask"; box mm debian:13; in_ mm "$installs"; ends
  say "no Docker, and get.docker.com can't be reached"; in_ mm 'echo 127.0.0.1 get.docker.com >> /etc/hosts'; in_ mm "$installs --install-docker"; ends; drop mm
fi

if run_ network; then
  ready mm
  say "no way to GitHub"; in_ mm "curl -fsSLo i.sh $R/download/v$to/install.sh; cp /etc/hosts h; echo 127.0.0.1 github.com >> /etc/hosts; sh i.sh </dev/null; echo \"-> \$?\"; ls -la kaeso; cat h > /etc/hosts"
  say "GitHub answers, ghcr.io doesn't"; in_ mm "echo 127.0.0.1 ghcr.io >> /etc/hosts; sh i.sh </dev/null; echo \"-> \$?\"; echo '=== with the new installer'; sh /b27/install-new.sh </dev/null; echo \"-> \$?\"; cat h > /etc/hosts"
  say "a version that doesn't exist"; in_ mm "rm -rf kaeso; sh i.sh --version 0.99.0 </dev/null; echo \"-> \$?\"; rm -rf kaeso"
  say "ports 80 and 443 taken, a domain that points here"; in_ mm "(python3 -m http.server 80 >/dev/null 2>&1 & echo \$! > p80); sleep 1; sh i.sh --domain 127-0-0-1.sslip.io </dev/null; echo \"-> \$?\"; ls -la kaeso; rm -rf kaeso"
  say "port 443 taken only where the installer doesn't look: on the public address"; in_ mm "kill \$(cat p80); a=\$(hostname -i | cut -d' ' -f1); (cd /tmp && python3 -m http.server 443 --bind \$a >/dev/null 2>&1 & echo \$! > /root/p443); sleep 1; sh i.sh --domain localhost </dev/null 2>&1 | sed -E 's/#token=.*/#token=…/'; echo \"-> \${PIPESTATUS[0]}\"; kill \$(cat p443); cd kaeso && docker compose down -v >/dev/null 2>&1; cd; rm -rf kaeso"
  say "port 80 taken, localhost"; in_ mm "(cd /tmp && python3 -m http.server 80 >/dev/null 2>&1 & echo \$! > p80); sleep 1; sh i.sh </dev/null 2>&1 | sed -E 's/#token=.*/#token=…/'; echo \"-> \${PIPESTATUS[0]}\"; cat kaeso/compose.override.yaml; kill \$(cat p80); cd kaeso && docker compose down -v >/dev/null 2>&1; cd; rm -rf kaeso"
  say "a domain without DNS"; in_ mm "sh i.sh --domain kaeso.nowhere.example.com </dev/null 2>&1 | sed -E 's/#token=.*/#token=…/'; echo \"-> \${PIPESTATUS[0]}\"; cd kaeso && docker compose down -v >/dev/null 2>&1; cd; rm -rf kaeso"
  drop mm
fi

small() { # MB name: a disk of its own for Docker
  umount /mnt/small 2>/dev/null; sudo umount /mnt/small 2>/dev/null; sudo mkdir -p /mnt/small; rm -f small.img; truncate -s "$1M" small.img; mkfs.ext4 -q -F small.img; sudo mount -o loop small.img /mnt/small; sudo mkdir -p /mnt/small/docker /mnt/small/containerd
}
disk=(-v /mnt/small/docker:/var/lib/docker -v /mnt/small/containerd:/var/lib/containerd)
if run_ disk; then
  say "a disk of 1.5 GB: the images don't fit"; small 1500; ready mm "${disk[@]}"; in_ mm "curl -fsSLo i.sh $R/download/v$to/install.sh; sh i.sh </dev/null; echo \"-> \$?\"; df -h /var/lib/docker | tail -n1; ls -la kaeso; echo '=== with the new installer'; sh /b27/install-new.sh </dev/null; echo \"-> \$?\""; drop mm
  say "the images fit, and then the disk is full before anything starts"; small 6000; ready mm "${disk[@]}"
  in_ mm "curl -fsSLo i.sh $R/download/v$to/install.sh; curl -fsSLo c.yaml $R/download/v$to/compose.yaml; grep -oE 'image: .*' c.yaml | sed 's/image: //' | grep -v '\\$' | sort -u | xargs -n1 -P4 docker pull -q >/dev/null; a=\$(df -m --output=avail /var/lib/docker | tail -n1); fallocate -l \$((a-20))M /var/lib/docker/fill; df -m /var/lib/docker | tail -n1; sh i.sh </dev/null 2>&1 | sed -E 's/#token=.*/#token=…/'; echo \"-> \${PIPESTATUS[0]}\"; rm /var/lib/docker/fill; echo 'space again, the same command:'; sh i.sh </dev/null 2>&1 | sed -E 's/#token=.*/#token=…/' | tail -n 12; echo \"-> \${PIPESTATUS[0]}\""; drop mm
fi

if run_ updater; then
  small 9000; ready mm "${disk[@]}"; say "an install of $from for the updater"
  in_ mm "curl -fsSLo o.sh $R/download/v$from/install.sh; curl -fsSLo i.sh $R/download/v$to/install.sh; sh o.sh --version $from </dev/null > install.txt 2>&1; echo \"-> \$?\"; python3 /b27/person.py setup https://localhost \"\$(grep -oE 'https?://[^ ]*/setup#token=[^ ]+' install.txt | head -n1)\" state.json"
  say "updater: containers can't open connections to the internet"; in_ mm "iptables -I DOCKER-USER -p tcp --dport 443 -j REJECT; python3 /b27/person.py update https://localhost state.json; iptables -D DOCKER-USER 1; curl -sk https://localhost/healthz; echo"
  say "updater: ghcr.io can't be reached by Docker"; in_ mm "cp /etc/hosts h; echo 127.0.0.1 ghcr.io >> /etc/hosts; python3 /b27/person.py update https://localhost state.json; cat h > /etc/hosts"
  say "updater: the disk is full"; in_ mm "a=\$(df -m --output=avail /var/lib/docker | tail -n1); fallocate -l \$((a-150))M /var/lib/docker/fill; df -m /var/lib/docker | tail -n1; python3 /b27/person.py update https://localhost state.json; docker logs --tail 5 kaeso-updater-1"
  say "installer --update: the disk is full"; in_ mm "sh i.sh --update --version $to </dev/null 2>&1 | tail -n 12; echo \"-> \${PIPESTATUS[0]}\"; grep -oE 'kaeso-gateway:[0-9.]+' kaeso/compose.yaml; curl -sk -o /dev/null -w 'page %{http_code}\n' https://localhost/; echo '=== with the new installer'; sh /b27/install-new.sh --update --version $to </dev/null 2>&1 | tail -n 6; curl -sk -o /dev/null -w 'page %{http_code}\n' https://localhost/"
  say "space again: the updater, then"; in_ mm "rm /var/lib/docker/fill; python3 /b27/person.py update https://localhost state.json; python3 /b27/person.py still https://localhost state.json"
  drop mm
fi
