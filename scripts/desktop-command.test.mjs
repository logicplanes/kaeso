import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, cpSync, existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const script = fileURLToPath(new URL("../apps/desktop/scripts/command.sh", import.meta.url));

// A checkout whose cargo builds a command that says it is `says`.
function checkout(t, says) {
  const root = mkdtempSync(join(tmpdir(), "desktop-command-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const bin = join(root, "bin");
  const program = (name, body) => {
    writeFileSync(join(bin, name), `#!/bin/sh\n${body}\n`);
    chmodSync(join(bin, name), 0o755);
  };
  mkdirSync(bin);
  mkdirSync(join(root, "apps/desktop/scripts"), { recursive: true });
  cpSync(script, join(root, "apps/desktop/scripts/command.sh"));
  for (const target of ["aarch64-apple-darwin", "x86_64-apple-darwin"]) {
    mkdirSync(join(root, "sysroot/lib/rustlib", target, "lib"), { recursive: true });
    mkdirSync(join(root, "target", target, "dist"), { recursive: true });
    writeFileSync(join(root, "target", target, "dist/kaeso"), `#!/bin/sh\necho kaeso ${says}\n`);
    chmodSync(join(root, "target", target, "dist/kaeso"), 0o755);
  }
  program("cargo", "exit 0");
  program("rustc", `[ "$1" = -vV ] && echo "host: aarch64-apple-darwin" || echo "${root}/sysroot"`);
  program("lipo", 'cp "$4" "$3" && chmod 755 "$3"');
  const file = join(root, "out/kaeso");
  return (...args) => {
    const env = { ...process.env, PATH: `${bin}${delimiter}${process.env.PATH}`, KAESO_CLI: "" };
    const run = spawnSync("bash", [join(root, "apps/desktop/scripts/command.sh"), ...args, file], { env, encoding: "utf8" });
    return { status: run.status, stderr: run.stderr, written: existsSync(file) };
  };
}

test("an app for others brings along the command of its own version", (t) => {
  assert.deepEqual(checkout(t, "1.4.0")("1.4.0"), { status: 0, stderr: "", written: true });
  const other = checkout(t, "1.3.0")("1.4.0");
  assert.notEqual(other.status, 0);
  assert.match(other.stderr, /kaeso 1\.3\.0, not 1\.4\.0/);
  assert.equal(other.written, false);
});

test("an app that stays on this Mac takes the command as the checkout builds it", (t) => {
  assert.deepEqual(checkout(t, "1.3.0")("--this-mac", "1.4.0"), { status: 0, stderr: "", written: true });
});
