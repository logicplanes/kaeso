#!/usr/bin/env bash
# Drives the benchmark machine over SSH from the runner: waits for it, starts machine.sh, waits for it to end and
# fetches its results. The machine's output never reaches the runner's log unescaped, so it can't issue workflow commands.
# Environment: ADDRESS, PORT, SSH_USER, KEY (private key file), HOST_KEY (the machine's public host key file), PLAN (plan.json),
# MODE (full or smoke), GUARDS (true on a droplet: cloud-init, the firewall and the power-off timer must be in place),
# SSH_ATTEMPTS (one every 20 seconds at most), DEADLINE (Unix time by which machine.sh must have ended), OUT (local directory for the results), REPOSITORY_URL.
set -euo pipefail
set +x

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
work=kaeso-bench
known="$(mktemp)"
if [[ "$PORT" == 22 ]]; then host="$ADDRESS"; else host="[$ADDRESS]:$PORT"; fi
echo "$host $(cut -d ' ' -f 1,2 "$HOST_KEY")" >"$known"
opts=(
  -i "$KEY" -p "$PORT" -l "$SSH_USER"
  -o IdentitiesOnly=yes -o IdentityAgent=none -o BatchMode=yes
  -o StrictHostKeyChecking=yes -o UserKnownHostsFile="$known" -o GlobalKnownHostsFile=/dev/null -o HostKeyAlgorithms=ssh-ed25519
  -o PasswordAuthentication=no -o KbdInteractiveAuthentication=no -o ForwardAgent=no -o ForwardX11=no -o ClearAllForwardings=yes
  -o ConnectTimeout=10 -o ServerAliveInterval=30 -o ServerAliveCountMax=6 -o LogLevel=ERROR
)
# Remote commands are put together here from checked values and printf %q, so they expand on this side on purpose.
# shellcheck disable=SC2029
remote() { ssh "${opts[@]}" "$ADDRESS" "$@"; }

quoted() {
  local token
  token="$(openssl rand -hex 16)"
  echo "::stop-commands::$token"
  cat
  printf '\n::%s::\n' "$token"
}

echo "Waiting for SSH on the machine"
for attempt in $(seq 1 "$SSH_ATTEMPTS"); do
  if remote true 2>/dev/null; then break; fi
  if [[ "$attempt" == "$SSH_ATTEMPTS" ]]; then
    remote true 2>&1 | quoted || true
    echo "::error::The machine didn't accept the run's SSH key with the host key the run gave it."
    exit 1
  fi
  sleep 10
done

if [[ "$GUARDS" == true ]]; then
  echo "Waiting for cloud-init"
  set +e
  remote timeout 1200 cloud-init status --wait --long 2>&1 | head -c 65536 | quoted
  status="${PIPESTATUS[0]}"
  set -e
  # cloud-init exits 2 when it finished with recoverable errors, such as a deprecated key; the checks below decide.
  if [[ "$status" != 0 && "$status" != 2 ]]; then
    echo "::error::cloud-init failed on the machine (exit $status)."
    exit 1
  fi
  if ! remote 'grep -qx "ENABLED=yes" /etc/ufw/ufw.conf && systemctl is-active --quiet kaeso-bench-power-off.timer'; then
    echo "::error::The machine's firewall or its power-off timer isn't in place, so the run stops here."
    exit 1
  fi
fi

args=(
  "$REPOSITORY_URL"
  "$(jq -r .version "$PLAN")" "$(jq -r .versionCommit "$PLAN")"
  "$(jq -r .baseline "$PLAN")" "$(jq -r .baselineCommit "$PLAN")"
  "$(jq -r .rounds "$PLAN")" "$MODE"
)
remote "cat > machine.sh" <"$here/machine.sh"
remote "setsid -f bash machine.sh $(printf '%q ' "${args[@]}") </dev/null >/dev/null 2>&1"

echo "machine.sh started; it builds both releases and runs them in turn"
shown=0
progress() {
  local lines
  lines="$(remote "wc -l < $work/machine.log 2>/dev/null || echo 0" 2>/dev/null | head -c 20 || echo "$shown")"
  if [[ "$lines" =~ ^[0-9]+$ && "$lines" -gt "$shown" ]]; then
    remote "sed -n '$((shown + 1)),${lines}p' $work/machine.log | grep '^machine.sh: '" 2>/dev/null | head -c 4096 | quoted || true
    shown="$lines"
  fi
}
while :; do
  sleep 60
  progress
  if code="$(remote "cat $work/machine.exit 2>/dev/null" 2>/dev/null | head -c 8)" && [[ -n "$code" ]]; then
    [[ "$code" =~ ^[0-9]{1,3}$ ]] || code=unreadable
    progress
    break
  fi
  if (($(date +%s) > DEADLINE)); then
    echo "::error::machine.sh didn't finish in time; the results so far are kept."
    code=timeout
    break
  fi
done
echo "machine.sh ended: $code"

fetch() {
  mkdir -p "$(dirname "$OUT/$2")"
  if ! remote "cat -- $(printf '%q' "$work/$1")" 2>/dev/null | head -c 8388608 >"$OUT/$2" || [[ ! -s "$OUT/$2" ]]; then rm -f "$OUT/$2"; fi
}
mkdir -p "$OUT"
fetch out/machine.json machine.json
for round in $(seq 1 "$(jq -r .rounds "$PLAN")"); do
  for side in version baseline; do
    for file in report.json report.md exit; do fetch "out/runs/$side-$round/$file" "runs/$side-$round/$file"; done
    remote "tail -c 1048576 -- $work/out/runs/$side-$round/stdout.log" 2>/dev/null | head -c 1048576 >"$OUT/runs/$side-$round/stdout.log" || true
    remote "tail -c 4194304 -- $work/out/runs/$side-$round/gateway.log" 2>/dev/null | head -c 4194304 >"$OUT/runs/$side-$round/gateway.log" || true
  done
done
remote "tail -c 4194304 -- $work/machine.log" 2>/dev/null | head -c 4194304 >"$OUT/machine.log" || true
[[ "$code" == 0 ]]
