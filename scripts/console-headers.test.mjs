import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const caddyfile = readFileSync(new URL("../deploy/console/Caddyfile", import.meta.url), "utf8");

const PINNED = [
  "Content-Security-Policy",
  "X-Frame-Options",
  "X-Content-Type-Options",
  "Referrer-Policy",
  "Permissions-Policy",
  "Cross-Origin-Opener-Policy",
  "Cross-Origin-Resource-Policy",
];

const POLICY = {
  "default-src": ["'self'"],
  "script-src": ["'self'"],
  "style-src": ["'self'"],
  "img-src": ["'self'", "data:"],
  "media-src": ["'self'", "blob:"],
  "font-src": ["'self'"],
  "connect-src": ["'self'"],
  "frame-ancestors": ["'none'"],
  "base-uri": ["'self'"],
  "form-action": ["'self'"],
  "object-src": ["'none'"],
  "require-trusted-types-for": ["'script'"],
  "trusted-types": ["'none'"],
};

function headers() {
  const found = new Map();
  for (const line of caddyfile.split("\n")) {
    const set = /^\s*(?:header\s+(?:@\S+\s+)?)?[-+>?]?([A-Za-z][\w-]*)(?:\s+(?:"(.*)"|(.*?)))?\s*$/.exec(line);
    const name = set && PINNED.find((pinned) => pinned.toLowerCase() === set[1].toLowerCase());
    if (name) found.set(name, [...(found.get(name) ?? []), set[2] ?? set[3] ?? ""]);
  }
  return found;
}

function header(name) {
  const values = headers().get(name) ?? [];
  assert.equal(values.length, 1, `the Caddyfile sets ${name} once, for every answer`);
  return values[0];
}

function policy() {
  const directives = {};
  for (const part of header("Content-Security-Policy").split(";")) {
    const [name, ...sources] = part.trim().split(/\s+/);
    assert.ok(!(name in directives), `${name} appears once`);
    directives[name] = sources;
  }
  return directives;
}

test("every security header is set once, in the site's own block, and nowhere overridden", () => {
  for (const name of PINNED) header(name);
  assert.match(caddyfile, /\n:3000 \{\n[\s\S]*?\n\theader \{\n(?:\t\t.*\n)*?\t\tContent-Security-Policy "/);
  assert.doesNotMatch(caddyfile, /^\s*(?:header\s+(?:@\S+\s+)?)?-(?:Content-Security-Policy|X-Frame-Options)\b/im);
});

test("errors carry the security headers too, since nothing in their block makes Caddy wait for a handler's answer", () => {
  const block = /\n\theader \{\n((?:\t\t.*\n)*?\t\tContent-Security-Policy .*\n(?:\t\t.*\n)*)\t\}\n/.exec(caddyfile)?.[1];
  assert.ok(block, "the site's own header block");
  assert.doesNotMatch(block, /^\t\t(?:-|\?|>|defer\b|match\b)/m);
});

test("the console runs only its own scripts, styles and workers, and loads nothing from another origin", () => {
  assert.deepEqual(policy(), POLICY);
});

test("no page can write markup into a script sink, and no script can make a policy that would let it", () => {
  const directives = policy();
  assert.deepEqual(directives["require-trusted-types-for"], ["'script'"]);
  assert.deepEqual(directives["trusted-types"], ["'none'"]);
});

test("no other site can frame the console, sniff its files, learn where its people came from or reach its window", () => {
  assert.deepEqual(policy()["frame-ancestors"], ["'none'"]);
  assert.equal(header("X-Frame-Options"), "DENY");
  assert.equal(header("X-Content-Type-Options"), "nosniff");
  assert.equal(header("Referrer-Policy"), "no-referrer");
  assert.equal(header("Cross-Origin-Opener-Policy"), "same-origin");
  assert.equal(header("Cross-Origin-Resource-Policy"), "same-origin");
});

test("the console may use the microphone for recorded prompts, and no camera, location or payments", () => {
  assert.equal(header("Permissions-Policy"), "camera=(), microphone=(self), geolocation=(), payment=()");
});
