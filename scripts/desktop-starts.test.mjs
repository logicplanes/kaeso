import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const starts = join(dirname(fileURLToPath(import.meta.url)), "..", "apps/desktop-windows-linux/scripts/starts.sh");
const linux = process.platform === "linux";

// An app whose window shows once it runs, with a helper process that writes the shader cache
// under $XDG_CACHE_HOME without pause, as the app's web and GPU processes do. `onTerm` is what
// the helper does when it is asked to stop.
const app = (onTerm) => `#!/usr/bin/env bash
(
  ${onTerm}
  echo "$BASHPID" > "$HELPER_PID"
  while :; do
    mkdir -p "$XDG_CACHE_HOME/mesa_shader_cache/index"
    : > "$XDG_CACHE_HOME/mesa_shader_cache/index/$RANDOM"
    if [ -n "\${stop_at:-}" ] && [ "$SECONDS" -ge "$stop_at" ]; then exit 0; fi
  done
) &
trap 'exit 0' TERM
touch "$SHOWN"
while :; do sleep 0.05; done
`;

function check(script) {
  const root = mkdtempSync(join(tmpdir(), "kaeso-desktop-starts-"));
  try {
    const bin = join(root, "bin");
    const temp = join(root, "tmp");
    mkdirSync(bin);
    mkdirSync(temp);
    const command = join(bin, "kaeso-desktop");
    writeFileSync(command, script);
    writeFileSync(join(bin, "xwininfo"), `#!/usr/bin/env bash\n[ -e "$SHOWN" ] && echo '  0x1 "Kaeso": ("kaeso" "Kaeso")'\n`);
    chmodSync(command, 0o755);
    chmodSync(join(bin, "xwininfo"), 0o755);
    const helper = join(root, "helper.pid");
    const started = Date.now();
    const run = spawnSync("bash", [starts, command], {
      encoding: "utf8",
      timeout: 60_000,
      env: { ...process.env, PATH: `${bin}:${process.env.PATH}`, TMPDIR: temp, SHOWN: join(root, "shown"), HELPER_PID: helper },
    });
    const pid = existsSync(helper) ? Number(readFileSync(helper, "utf8")) : undefined;
    // A helper that ended but wasn't reaped yet is a zombie: still a pid, no longer running.
    let helperAlive = false;
    if (pid) {
      try {
        helperAlive = !/^\d+ \(.*\) Z/.test(readFileSync(`/proc/${pid}/stat`, "utf8"));
        if (helperAlive) process.kill(pid, "SIGKILL");
      } catch {}
    }
    return { status: run.status, stdout: run.stdout, stderr: run.stderr, left: readdirSync(temp), helperAlive, seconds: (Date.now() - started) / 1000 };
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
}

test("the start check passes and leaves nothing behind while the app's helpers still write their cache as it stops", { skip: !linux }, () => {
  for (let i = 0; i < 5; i++) {
    const r = check(app(`stop_at=""; trap 'stop_at=$((SECONDS + 1))' TERM`));
    assert.equal(r.status, 0, r.stderr);
    assert.match(r.stdout, /shows its window/);
    assert.deepEqual(r.left, [], "the app's home is removed");
    assert.equal(r.helperAlive, false, "no helper outlives the check");
  }
});

test("the start check stops a helper that ignores the request to stop, within seconds", { skip: !linux }, () => {
  const r = check(app(`trap '' TERM`));
  assert.equal(r.status, 0, r.stderr);
  assert.deepEqual(r.left, []);
  assert.equal(r.helperAlive, false);
  assert.ok(r.seconds < 15, `${r.seconds} s`);
});

test("the start check still fails for an app that stops before it shows a window", { skip: !linux }, () => {
  const r = check(`#!/usr/bin/env bash\necho "no display"\nexit 3\n`);
  assert.equal(r.status, 1);
  assert.match(r.stderr, /stopped before it showed a window/);
  assert.match(r.stderr, /no display/);
  assert.deepEqual(r.left, []);
});
