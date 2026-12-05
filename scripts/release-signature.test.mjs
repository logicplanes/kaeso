import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

import { KEYS_FILE, generate, parseKeys, privateKeys, signatureLine, verifyLine } from "./release-signature.mjs";

const SCRIPT = fileURLToPath(new URL("release-signature.mjs", import.meta.url));
const BODY = Buffer.from('{"schema":1,"version":"40.1.0"}\n');

test("a release signed with every listed key verifies, and a changed release.json does not", () => {
  const { publicLines, privatePem } = generate("kaeso-release-test", ["ed25519", "ml-dsa-87"]);
  const keys = parseKeys(publicLines.join("\n"));
  assert.deepEqual(
    keys.map((k) => `${k.id}:${k.algorithm}`),
    ["kaeso-release-test:ed25519", "kaeso-release-test:ml-dsa-87"],
  );
  const line = signatureLine(BODY, keys, privateKeys(privatePem));
  assert.match(line, /^ed25519=kaeso-release-test:[A-Za-z0-9+/=]{88}, ml-dsa-87=kaeso-release-test:[A-Za-z0-9+/=]{6172}$/);
  verifyLine(BODY, line, keys);
  assert.throws(() => verifyLine(Buffer.from('{"schema":1,"version":"40.1.1"}\n'), line, keys), /does not match release.json/);
});

test("a key list entry without an algorithm is Ed25519, and malformed entries are refused", () => {
  const { publicLines } = generate("k", ["ed25519"]);
  assert.equal(parseKeys(`${publicLines[0]}\n\n`)[0].algorithm, "ed25519");
  assert.throws(() => parseKeys("k:rsa:AAAA"), /is not <key id>/);
  assert.throws(() => parseKeys("k:AAAA"), /not a base64 ed25519 public key/);
  assert.throws(() => parseKeys("a b:AAAA"), /is not <key id>/);
  assert.deepEqual(parseKeys(""), []);
});

test("signing needs the private key of every listed key, so no listed half can be left out", () => {
  const ed = generate("kaeso-release-test", ["ed25519"]);
  const both = generate("kaeso-release-test", ["ed25519", "ml-dsa-87"]);
  const keys = parseKeys(both.publicLines.join("\n"));
  assert.throws(() => signatureLine(BODY, keys, privateKeys(ed.privatePem)), /holds no private key for kaeso-release-test:ed25519/);
  const pqOnly = privateKeys(both.privatePem).filter((k) => k.algorithm === "ml-dsa-87");
  assert.throws(() => signatureLine(BODY, keys, pqOnly), /holds no private key for kaeso-release-test:ed25519/);
});

test("a signature line missing one algorithm or naming another key fails", () => {
  const { publicLines, privatePem } = generate("kaeso-release-test", ["ed25519", "ml-dsa-87"]);
  const keys = parseKeys(publicLines.join("\n"));
  const line = signatureLine(BODY, keys, privateKeys(privatePem));
  const [ed] = line.split(", ");
  assert.throws(() => verifyLine(BODY, ed, keys), /lacks the ml-dsa-87 signature of kaeso-release-test/);
  assert.throws(() => verifyLine(BODY, line.replaceAll("kaeso-release-test", "other"), keys), /lacks the ed25519 signature/);
});

test("keygen writes the private keys to a new file only its owner reads and prints the public key lines", () => {
  const dir = mkdtempSync(join(tmpdir(), "kaeso-release-keys-"));
  const out = join(dir, "release.pem");
  const printed = execFileSync(process.execPath, [SCRIPT, "keygen", "kaeso-release-test", out], { encoding: "utf8" });
  const keys = parseKeys(printed);
  assert.deepEqual(
    keys.map((k) => k.algorithm),
    ["ed25519", "ml-dsa-87"],
  );
  assert.equal(statSync(out).mode & 0o777, 0o600);
  assert.doesNotMatch(printed, /PRIVATE KEY/);
  assert.equal(privateKeys(readFileSync(out, "utf8")).length, 2);
  const again = spawnSync(process.execPath, [SCRIPT, "keygen", "kaeso-release-test", out], { encoding: "utf8" });
  assert.equal(again.status, 1);
  assert.match(again.stderr, /exists; choose a new file/);
  const pq = execFileSync(process.execPath, [SCRIPT, "keygen", "kpmr-2026-10", join(dir, "kpmr.pem"), "ml-dsa-87"], { encoding: "utf8" });
  assert.match(pq, /^kpmr-2026-10:ml-dsa-87:[A-Za-z0-9+/=]{3456}\n$/);
});

test("signing follows the built-in key list: nothing to sign without keys, a refusal without their private keys", () => {
  const listed = parseKeys(readFileSync(KEYS_FILE, "utf8"));
  const dir = mkdtempSync(join(tmpdir(), "kaeso-release-sign-"));
  const manifest = join(dir, "release.json");
  writeFileSync(manifest, BODY);
  const run = spawnSync(process.execPath, [SCRIPT, "sign", manifest], { encoding: "utf8", env: { PATH: process.env.PATH } });
  if (listed.length) {
    assert.equal(run.status, 1);
    assert.match(run.stderr, /set KAESO_RELEASE_SIGNING_KEYS in the release environment/);
  } else {
    assert.equal(run.status, 0, run.stderr);
    assert.equal(run.stdout, "No release keys are built in, so release.json goes out without release.json.sig.\n");
  }
});
