import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync, readdirSync } from "node:fs";
import { test } from "node:test";
import { parse } from "yaml";
import { publishedPorts } from "../.github/scripts/stack-ports.mjs";

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");
const compose = read("deploy/compose.dev.yaml");

test("every port the development stack publishes is reserved, and none beside them", () => {
  // The same file read as YAML, with nothing left out: a port written in another way would be missed here first.
  const published = Object.values(parse(compose).services)
    .flatMap(({ ports = [] }) => ports)
    .map((port) => {
      const host = /^127\.0\.0\.1:(?:\$\{\w+:-(\d+)\}|(\d+)):/.exec(port);
      assert.ok(host, `${port} isn't written as 127.0.0.1:\${NAME:-port}:port`);
      return Number(host[1] ?? host[2]);
    });
  assert.deepEqual(
    publishedPorts(compose),
    [...new Set(published)].sort((a, b) => a - b),
  );
  assert.ok(published.includes(55432));
  assert.deepEqual(publishedPorts(compose, { KAESO_POSTGRES_PORT: "50001" }).includes(50001), true);
  const { KAESO_POSTGRES_PORT: _own, ...env } = process.env;
  assert.match(
    execFileSync(process.execPath, [new URL("../.github/scripts/stack-ports.mjs", import.meta.url).pathname], { encoding: "utf8", env }),
    /^\d+(,\d+)+\n$/,
  );
});

test("every job that starts the stack reserves its ports right after the checkout, before it downloads anything", () => {
  const starts = [];
  for (const name of readdirSync(new URL("../.github/workflows/", import.meta.url)))
    for (const [job, { steps = [] }] of Object.entries(parse(read(`.github/workflows/${name}`)).jobs)) {
      if (!steps.some(({ run }) => /compose\.dev\.yaml\b[^\n]*\bup\b/.test(run ?? ""))) continue;
      starts.push(`${name} ${job}`);
      const checkout = steps.findIndex(({ uses }) => uses?.startsWith("actions/checkout@"));
      assert.equal(steps[checkout + 1]?.uses, "./.github/actions/stack-ports", `${name}, ${job}`);
    }
  assert.ok(starts.length >= 6, starts.join(", "));
});

test("the ports of the console's end-to-end stack, which it starts itself, are none Linux hands out", () => {
  const e2e = /\n {2}e2e: \{([\s\S]*?)\n {2}\},/.exec(read("apps/console/scripts/stack.mjs"))[1];
  const ports = [...e2e.matchAll(/Port: (\d+)/g)].map(([, port]) => Number(port));
  assert.ok(ports.length > 5);
  assert.deepEqual(
    ports.filter((port) => port >= 32768),
    [],
  );
});
