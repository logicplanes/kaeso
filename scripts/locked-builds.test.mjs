import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { parse } from "yaml";

const root = fileURLToPath(new URL("..", import.meta.url));
const read = (path) => readFileSync(join(root, path), "utf8");

function scripts() {
  const found = [];
  const steps = (where, list = []) => list.forEach((step, i) => step.run && found.push({ where: `${where} step ${i + 1}`, text: step.run }));
  for (const name of readdirSync(join(root, ".github/workflows"))) {
    const file = `.github/workflows/${name}`;
    for (const [id, job] of Object.entries(parse(read(file)).jobs)) steps(`${file} ${id}`, job.steps);
  }
  for (const name of readdirSync(join(root, ".github/actions"))) {
    const file = `.github/actions/${name}/action.yml`;
    steps(file, parse(read(file)).runs.steps);
  }
  for (const name of readdirSync(join(root, "deploy")).filter((n) => n.endsWith("Dockerfile"))) {
    const file = `deploy/${name}`;
    for (const [i, line] of read(file).replace(/\\\n/g, " ").split("\n").entries()) {
      if (/^RUN\s/.test(line)) found.push({ where: `${file} line ${i + 1}`, text: line });
    }
  }
  return found;
}

// Subcommands that resolve the dependency graph, and so would write a new Cargo.lock where the committed one is stale.
const RESOLVING = /^(build|test|check|clippy|run|doc|publish|nextest|llvm-cov(?! report)|coverage-kpp|coverage-gateway|chef cook)\b/;

function commands(text, tool) {
  return text
    .split(/\n|&&|\|\||;|\|/)
    .map((part) => part.trim())
    .filter((part) => part.startsWith(`${tool} `));
}

test("every Cargo command that resolves dependencies takes the committed Cargo.lock as it is", () => {
  const unlocked = [];
  for (const { where, text } of scripts()) {
    for (const command of commands(text, "cargo")) {
      const rest = command.slice("cargo ".length);
      if (rest.startsWith("+") || !RESOLVING.test(rest)) continue;
      if (!/(^|\s)--(locked|frozen)(\s|$)/.test(rest)) unlocked.push(`${where}: ${command}`);
    }
  }
  assert.deepEqual(unlocked, []);
});

test("every pnpm install takes the committed lockfile as it is, and every pip install checks hashes", () => {
  const loose = [];
  for (const { where, text } of scripts()) {
    for (const command of commands(text, "pnpm")) {
      if (/^pnpm (install|i|fetch)\b/.test(command) && !/--frozen-lockfile/.test(command)) loose.push(`${where}: ${command}`);
    }
    for (const command of [...commands(text, "pip"), ...commands(text, "e2e/.venv/bin/pip")]) {
      if (/\binstall\b/.test(command) && !/--require-hashes/.test(command)) loose.push(`${where}: ${command}`);
    }
  }
  assert.deepEqual(loose, []);
});
