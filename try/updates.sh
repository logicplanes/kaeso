#!/usr/bin/env bash
# updates.sh FROM TO [updater|installer] [back]: an install of FROM with data in it, updated to TO, on a machine nobody uses.
. "$(dirname "$0")/common.sh"
from=$1 to=$2 how=${3:-updater} back=${4:-}
case_="$OUT/$from-to-$to-$how${NEW:+-new}"; mkdir -p "$case_"; exec > >(tee "$case_/run.txt") 2>&1
export KAESO_NO_OPEN=yes
gone; installer "$from"; installer "$to"
say "install $from"; s=$(date +%s); sh "install-$from.sh" --version "$from" --domain localhost </dev/null >"$case_/install.txt" 2>&1; ends; echo "took $(( $(date +%s) - s )) s"; tail -n 30 "$case_/install.txt" | sed 's/#token=.*/#token=…/'
url=https://localhost; grep -h '^KAESO_PUBLIC_URL=' kaeso/.env && url="$(sed -n 's/^KAESO_PUBLIC_URL=//p' kaeso/.env)"
say "a person fills it"; person setup "$url" "$(link "$case_/install.txt")" "$case_/state.json"
cd kaeso; docker compose exec -T postgres pg_dump -U kaeso -Fc kaeso > ../before.dump; echo "backup by the docs: $? $(stat -c %s ../before.dump) bytes"; cp compose.yaml ../compose-before.yaml; cd ..
person counts kaeso > "$case_/counts-before.json"
person watch "$url" "$case_/state.json" "$case_/watch.txt" 1500 & w=$!
sleep 3; say "update by the $how"; s=$(date +%s)
if [ "$how" = updater ]; then person update "$url" "$case_/state.json"; ends; else sh "${NEW:-install-$to.sh}" --update --version "$to" </dev/null; ends; fi
echo "took $(( $(date +%s) - s )) s"; sleep 45; kill $w; wait $w 2>/dev/null
say "what page, API and model API answered meanwhile"; cat "$case_/watch.txt"
say "afterwards"; person still "$url" "$case_/state.json"; person counts kaeso > "$case_/counts-after.json"
python3 - "$case_" <<'P'
import json,sys
a,b=(json.load(open(f"{sys.argv[1]}/counts-{n}.json")) for n in("before","after"))
for db in("pg","ch"):
    print(db,"tables",len(a[db]),"->",len(b[db]),"| rows",sum(v for v in a[db].values() if isinstance(v,int)),"->",sum(v for v in b[db].values() if isinstance(v,int)))
    for t in sorted(set(a[db])|set(b[db])):
        x,y=a[db].get(t),b[db].get(t)
        if x!=y and (x or y): print("  ",t,x,"->",y)
P
(cd kaeso; docker compose ps -a --format 'table {{.Name}}\t{{.Image}}\t{{.Status}}'; ls -la; grep -oE 'kaeso-(gateway|console|updater):[0-9.]+' compose.yaml | sort | uniq -c)
if [ "$back" = installer ]; then
  say "back by hand: the older compose.yaml, then the older installer"; cp compose-before.yaml kaeso/compose.yaml; sh "install-$to.sh" </dev/null; ends; person still "$url" "$case_/state.json"; (cd kaeso; docker compose ps gateway --format '{{.Image}} {{.Status}}')
elif [ "$back" = backup ]; then
  say "back with the backup, word for word from the docs"; cd kaeso; set -x
  docker compose stop gateway
  docker compose exec -T postgres createdb -U postgres -O kaeso kaeso_restored && docker compose exec -T postgres pg_restore -U kaeso -d kaeso_restored --exit-on-error < ../before.dump && docker compose exec -T postgres psql -U postgres -v ON_ERROR_STOP=1 -c 'ALTER DATABASE kaeso RENAME TO kaeso_before' -c 'ALTER DATABASE kaeso_restored RENAME TO kaeso' && docker compose exec -T valkey valkey-cli flushall
  echo "restore ended with $?"
  docker compose exec -T clickhouse clickhouse-client -q 'RENAME DATABASE kaeso TO kaeso_before; CREATE DATABASE kaeso'; echo "clickhouse ended with $?"
  curl -fsSLo compose.yaml "$R/download/v$from/compose.yaml"; docker compose up -d --wait; echo "up ended with $?"
  set +x; cd ..; person still "$url" "$case_/state.json"; (cd kaeso; docker compose ps gateway --format '{{.Image}} {{.Status}}'; docker compose logs --no-log-prefix --tail 8 gateway)
fi
if [ -n "${NET:-}" ]; then
  say "EDGE_SUBNET changed in .env, then the new installer again (Compose $(docker compose version --short))"
  echo EDGE_SUBNET=10.83.31.0/24 >> kaeso/.env; sh "$NET" </dev/null 2>&1 | sed -E 's/#token=.*/#token=…/' | tail -n 6; echo "-> ${PIPESTATUS[0]}"
  docker network inspect kaeso_edge --format '{{range .IPAM.Config}}{{.Subnet}}{{end}}'; person still "$url" "$case_/state.json"; (cd kaeso; docker compose ps -a --format '{{.Name}} {{.Status}}')
fi
(cd kaeso; docker compose logs --no-color > "$case_/logs.txt" 2>&1; docker logs kaeso-updater-1 > "$case_/updater.txt" 2>&1)
sed -i 's/ks-[A-Za-z0-9_-]*/ks-…/g; s/#token=[^ "]*/#token=…/g' "$case_"/*.txt; rm -f "$case_/state.json"
gone
