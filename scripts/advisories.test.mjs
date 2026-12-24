import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const read = (file) => readFileSync(join(root, file), "utf8");

const denyIgnores = () =>
  [...read("deny.toml").matchAll(/\{ id = "([^"]+)", reason = "([^"]+)" \}/g)].map(([, id, reason]) => ({
    id,
    reason,
  }));

const osvIgnores = () =>
  read("osv-scanner.toml")
    .split("[[IgnoredVulns]]")
    .slice(1)
    .map((entry) => ({ id: /^id = "([^"]+)"$/m.exec(entry)?.[1], reason: /^reason = "([^"]+)"$/m.exec(entry)?.[1] }));

test("cargo deny and the OSV scanner ignore the same advisories for the same reasons", () => {
  assert.ok(denyIgnores().length > 0);
  assert.deepEqual(osvIgnores(), denyIgnores());
});

test("every ignored advisory says when to look at it again", () => {
  const app = "apps/desktop-windows-linux/src-tauri";
  const files = ["deny.toml", "osv-scanner.toml", `${app}/deny.toml`, `${app}/osv-scanner.toml`, "deploy/console/caddy/osv-scanner.toml"];
  const reasons = files.flatMap((file) => [...read(file).matchAll(/reason = "([^"]+)"/g)].map(([, reason]) => [file, reason]));
  assert.ok(reasons.length > 0);
  for (const [file, reason] of reasons) assert.match(reason, /\. Look again by \d{4}-\d{2}-\d{2}\.$/, file);
});

test("cargo audit ignores the advisories cargo deny ignores", () => {
  const audit = /^ignore = \[([^\]]*)\]/m.exec(read(".cargo/audit.toml"))?.[1] ?? "";
  assert.deepEqual(
    [...audit.matchAll(/"([^"]+)"/g)].map(([, id]) => id),
    denyIgnores().map(({ id }) => id),
  );
});
