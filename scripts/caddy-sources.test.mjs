import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { caddySources } from "./caddy-sources.mjs";

const read = (file) => readFileSync(new URL(`../${file}`, import.meta.url), "utf8");
const now = caddySources(read);
const DOCKERFILE = "deploy/console.Dockerfile";

function changed(name, from, to) {
  return caddySources((file) => {
    const text = read(file);
    if (file !== name) return text;
    assert.match(text, from, `${name} has what the test changes`);
    return text.replace(from, to);
  });
}

test("Caddy's checksum changes with everything the binary and its system come from", () => {
  assert.match(now, /^[0-9a-f]{64}$/);
  for (const [name, from, to] of [
    ["deploy/console/caddy/go.mod", /^go .*$/m, "go 9.9.9"],
    ["deploy/console/caddy/go.sum", /h1:/, "h1:A"],
    ["deploy/console/caddy/main.go", /package main/, "package  main"],
    ["deploy/console/edge.Caddyfile", /admin off/, "admin  off"],
    ["deploy/console/edge.sh", /exec caddy run/, "exec  caddy run"],
    [DOCKERFILE, /^FROM golang:\S+/m, "FROM golang:9.9.9-alpine"],
    [DOCKERFILE, /-trimpath /, ""],
    [DOCKERFILE, /^FROM alpine:\S+/m, "FROM alpine:9.9.9"],
    [DOCKERFILE, /apk add --no-cache /, "apk add --no-cache tzdata "],
    [DOCKERFILE, /^USER console$/m, "RUN apk upgrade --no-cache\nUSER console"],
    [DOCKERFILE, /^USER console$/m, "ENV GODEBUG=x=1\nUSER console"],
    [DOCKERFILE, /--chmod=0555 \/caddy /, "--chmod=0755 /caddy "],
  ]) {
    assert.notEqual(changed(name, from, to), now, `${name}: ${from}`);
  }
});

test("Caddy's checksum stays when only the console changes, as in nearly every release", () => {
  assert.equal(
    caddySources((file) => (file === "deploy/console/Caddyfile" ? "" : read(file))),
    now,
  );
  for (const [from, to] of [
    [/^FROM node:\S+/m, "FROM node:99.9.9-alpine"],
    [/deploy\/console\/pack\.mjs/, "deploy/console/other.mjs"],
    [/^COPY --chmod=0444 deploy\/console\/Caddyfile /m, "COPY --chmod=0400 deploy/console/Caddyfile "],
    [/^# Caddy with .*$/m, "# Another comment"],
  ]) {
    assert.equal(changed(DOCKERFILE, from, to), now, `${from}`);
  }
});

test("a Dockerfile that builds Caddy another way is refused instead of compared", () => {
  assert.throws(() => changed(DOCKERFILE, / AS caddy$/m, " AS edge"), /no longer builds Caddy/);
});

test("both workflows give the console's image Caddy's checksum, and the image keeps it as the label the updater reads", () => {
  const label = /CADDY_LABEL: &str = "([^"]+)"/.exec(read("crates/kaeso-updater/src/compose_cli.rs"))?.[1];
  assert.ok(label);
  assert.match(read(DOCKERFILE), new RegExp(`\\nARG CADDY=\\n(?:.*\\n)*.*${label.replaceAll(".", "\\.")}="\\$\\{CADDY\\}"`));
  for (const workflow of ["release", "ci"]) {
    const text = read(`.github/workflows/${workflow}.yml`);
    assert.match(text, /node scripts\/caddy-sources\.mjs/, workflow);
    assert.match(text, /CADDY=(?:\$\{\{|\{0\})/, workflow);
  }
});
