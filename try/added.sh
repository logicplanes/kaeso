#!/usr/bin/env bash
# added.sh NAME: EDGE_SUBNET changes, without and with a service of somebody's own in the edge network, with the new installer.
. "$(dirname "$0")/common.sh"
new="$HERE/install-new.sh"; case_="$OUT/added-$1"; mkdir -p "$case_"; exec > >(tee "$case_/run.txt") 2>&1; export KAESO_NO_OPEN=yes
page() { curl -sk -o /dev/null -w 'page %{http_code}\n' https://localhost/; docker network inspect kaeso_edge --format '{{range .IPAM.Config}}{{.Subnet}}{{end}}'; }
run() { sh "$new" --version 0.11.7 "$@" </dev/null 2>&1 | sed -E 's/#token=.*/#token=…/' | tail -n 6; echo "-> ${PIPESTATUS[0]}"; }
gone; say "install 0.11.7, Compose $(docker compose version --short)"; run --domain localhost; page
say "EDGE_SUBNET changes"; echo EDGE_SUBNET=10.83.31.0/24 >> kaeso/.env; run; page
say "a service of somebody's own"; printf 'services:\n  tunnel:\n    image: alpine:3.22\n    command: [sleep, infinity]\n    init: true\n    volumes: [/keep]\n    networks: [edge]\n' > kaeso/compose.override.yaml; run; (cd kaeso; docker compose exec -T tunnel sh -c 'echo kept > /keep/mark'); page
say "EDGE_SUBNET changes again"; sed -i 's/^EDGE_SUBNET=.*/EDGE_SUBNET=10.83.32.0\/24/' kaeso/.env; run; page
say "the same once more"; run
say "tunnel is out of that network"; sed -i 's/networks: .edge./networks: [egress]/' kaeso/compose.override.yaml; run; page; (cd kaeso; echo "in its anonymous volume: $(docker compose exec -T tunnel cat /keep/mark)"; docker compose ps -a --format '{{.Name}} {{.Status}}')
say "back in it"; sed -i 's/networks: .egress./networks: [edge]/' kaeso/compose.override.yaml; run; (cd kaeso; echo "in its anonymous volume: $(docker compose exec -T tunnel cat /keep/mark)"); page
gone
