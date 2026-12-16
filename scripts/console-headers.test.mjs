import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const caddyfile = readFileSync(new URL("../deploy/console/Caddyfile", import.meta.url), "utf8");

function consoleHeaders() {
  const site = caddyfile.slice(caddyfile.indexOf(":3000 {"));
  const block = /\n\theader \{\n([\s\S]*?)\n\t\}/.exec(site)?.[1];
  assert.ok(block, "the console's site has a header block");
  return new Map(
    block
      .split("\n")
      .map((line) => /^\t\t([\w-]+) "(.*)"$/.exec(line))
      .filter(Boolean)
      .map(([, name, value]) => [name.toLowerCase(), value]),
  );
}

function policy() {
  const value = consoleHeaders().get("content-security-policy");
  assert.ok(value, "the console sends a Content-Security-Policy");
  const directives = new Map();
  for (const part of value.split(";")) {
    const [name, ...sources] = part.trim().split(/\s+/);
    assert.ok(!directives.has(name), `${name} appears once`);
    directives.set(name, sources);
  }
  return directives;
}

test("the console runs only its own scripts and styles, with nothing inline or evaluated", () => {
  const directives = policy();
  assert.deepEqual(directives.get("default-src"), ["'self'"]);
  assert.deepEqual(directives.get("script-src"), ["'self'"]);
  assert.deepEqual(directives.get("style-src"), ["'self'"]);
  assert.deepEqual(directives.get("connect-src"), ["'self'"]);
  assert.deepEqual(directives.get("object-src"), ["'none'"]);
  assert.deepEqual(directives.get("base-uri"), ["'self'"]);
  assert.deepEqual(directives.get("form-action"), ["'self'"]);
  for (const [name, sources] of directives) {
    for (const source of name === "media-src" ? sources.filter((s) => s !== "blob:") : sources) {
      assert.doesNotMatch(source, /^'unsafe-|^'wasm-unsafe-eval'$|^\*$|^https?:$|^blob:$/, `${name} allows ${source}`);
    }
  }
  assert.deepEqual(directives.get("media-src"), ["'self'", "blob:"], "generated audio plays from blob: links, and nothing else may");
});

test("no page can write markup into a script sink, and no script can make a policy that would let it", () => {
  const directives = policy();
  assert.deepEqual(directives.get("require-trusted-types-for"), ["'script'"]);
  assert.deepEqual(directives.get("trusted-types"), ["'none'"]);
});

test("no other site can frame the console, sniff its files or learn where its people came from", () => {
  const headers = consoleHeaders();
  assert.deepEqual(policy().get("frame-ancestors"), ["'none'"]);
  assert.equal(headers.get("x-frame-options"), "DENY");
  assert.equal(headers.get("x-content-type-options"), "nosniff");
  assert.equal(headers.get("referrer-policy"), "no-referrer");
  assert.equal(headers.get("cross-origin-opener-policy"), "same-origin");
  assert.equal(headers.get("cross-origin-resource-policy"), "same-origin");
  assert.match(headers.get("permissions-policy") ?? "", /camera=\(\)/);
  assert.match(headers.get("permissions-policy") ?? "", /geolocation=\(\)/);
});
