import assert from "node:assert/strict";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { parse } from "yaml";

const root = fileURLToPath(new URL("..", import.meta.url));
const read = (path) => readFileSync(join(root, path), "utf8");
const joined = (text) => text.replace(/\\\r?\n/g, " ");

function fromSteps(file, steps) {
  if (!Array.isArray(steps)) throw new Error(`${file} has no list of steps`);
  return steps.flatMap((step, i) => (step.run ? [{ where: `${file} step ${i + 1}`, text: joined(step.run) }] : []));
}

function fromDockerfile(file, text) {
  const found = [];
  const lines = text.split("\n");
  for (let i = 0; i < lines.length; i++) {
    const start = i;
    let line = lines[i];
    while (line.endsWith("\\") && i + 1 < lines.length) line = `${line.slice(0, -1)} ${lines[++i]}`;
    if (/^RUN\s/i.test(line)) found.push({ where: `${file} line ${start + 1}`, text: line.replace(/^RUN\s+(--\S+\s+)*/i, "") });
  }
  return found;
}

function dockerfiles() {
  return [
    ...readdirSync(join(root, "deploy"))
      .filter((n) => n.endsWith("Dockerfile"))
      .map((n) => `deploy/${n}`),
    ".oss-scanner/Dockerfile",
  ].filter((file) => existsSync(join(root, file)));
}

function scripts() {
  const found = [];
  for (const name of readdirSync(join(root, ".github/workflows")).filter((n) => /\.ya?ml$/.test(n))) {
    const file = `.github/workflows/${name}`;
    for (const [id, job] of Object.entries(parse(read(file)).jobs)) if (job.steps) found.push(...fromSteps(`${file} ${id}`, job.steps));
  }
  for (const name of readdirSync(join(root, ".github/actions"))) {
    const file = `.github/actions/${name}/action.yml`;
    const runs = parse(read(file)).runs;
    if (runs.using === "composite") found.push(...fromSteps(file, runs.steps));
  }
  for (const file of dockerfiles()) found.push(...fromDockerfile(file, read(file)));
  return found;
}

// The commands of a script, with what only prepares them taken off: variables set before them, env, sudo, a !, a cargo
// toolchain or global flag, and the script the gateway's image runs cargo with.
function commands(text) {
  return text
    .split(/\n|&&|\|\||;|\||\$\(|`|\(|\)|\bthen\b|\bdo\b/)
    .map((part) =>
      part
        .trim()
        .replace(/^(?:!\s*|if\s+!?\s*|env\s+|sudo\s+|(?:[A-Z_][A-Z0-9_]*=(?:"[^"]*"|'[^']*'|\S*)\s+))+/, "")
        .replace(/^gateway-profile\s+(?=cargo\s)/, "")
        .replace(/^(\S*\/)?(cargo)\s+(?:\+\S+\s+|-q\s+|--quiet\s+|--color\s+\S+\s+)*/, "cargo ")
        .replace(/^(\S*\/)?(python3?)\s+-m\s+pip\b/, "pip")
        .replace(/^(\S*\/)?(pip3?|uv pip)\b/, "pip"),
    )
    .filter(Boolean);
}

// Subcommands that resolve the dependency graph, and so would write a new Cargo.lock where the committed one is stale.
const RESOLVING = /^cargo (build|test|check|clippy|run|doc|publish|install|fetch|nextest|llvm-cov(?! report)|coverage-kpp|coverage-gateway|chef cook)\b/;
const LOCKED = /(^|\s)--(locked|frozen)(\s|$)/;

function loose({ where, text }) {
  const found = [];
  for (const command of commands(text)) {
    const bad = (why) => found.push(`${where}: ${command} (${why})`);
    if (RESOLVING.test(command) && !LOCKED.test(command)) bad("Cargo may change the lockfile");
    if (/^pnpm\b(?:\s+(?:--filter|-F|-C|--dir)\s+\S+)*\s+(install|i|fetch|add|update|up)\b/.test(command) && !/--frozen-lockfile/.test(command)) {
      bad("pnpm may change the lockfile");
    }
    if (/--trust-lockfile/.test(command) && !/--offline/.test(command)) bad("pnpm doesn't check the lockfile against its supply-chain rules");
    if (/^pnpm\s+dlx\b|^npx\b|^npm\s+(install|i|add|exec|x)\b/.test(command)) bad("installs or runs a package without a lockfile");
    if (/^pip\s+install\b/.test(command) && !/--require-hashes/.test(command)) bad("pip doesn't check hashes");
  }
  return found;
}

test("every command that installs or builds takes the committed lockfile as it is", () => {
  assert.deepEqual(scripts().flatMap(loose), []);
});

test("an image that trusts its lockfile offline has fetched with the same one before", () => {
  for (const { file, runs } of dockerfiles().map((file) => ({ file, runs: fromDockerfile(file, read(file)).flatMap((r) => commands(r.text)) }))) {
    const trusts = runs.findIndex((c) => /--trust-lockfile/.test(c));
    if (trusts < 0) continue;
    const fetches = runs.findIndex((c) => /^pnpm fetch\b/.test(c));
    assert.ok(fetches >= 0 && fetches < trusts, `${file}: no pnpm fetch before --trust-lockfile`);
  }
});

test("the check finds an unlocked command wherever it is written", () => {
  const steps = (run) => fromSteps("w.yml", [{ run }]);
  const docker = (text) => fromDockerfile("Dockerfile", text);
  const finds = (sources) => sources.flatMap(loose).length;
  for (const bad of [
    "cargo build -p kaeso",
    "cargo \\\n  build -p kaeso",
    "cargo +nightly build",
    "RUSTFLAGS=-Dwarnings cargo test",
    "if ! cargo clippy --workspace; then exit 1; fi",
    "cargo -q build",
    "cargo install cargo-chef",
    "gateway-profile cargo build -p kaeso",
    "pnpm install",
    "pnpm --filter kaeso-console install",
    "pnpm install --frozen-lockfile --trust-lockfile",
    "python -m pip install -r e2e/requirements.txt",
    "uv pip install pytest",
    "npx some-tool",
    "pnpm dlx some-tool",
  ]) {
    assert.equal(finds(steps(bad)), 1, bad);
  }
  for (const good of [
    "cargo build \\\n  --locked -p kaeso",
    "cargo fmt --all --check",
    "cargo llvm-cov report --summary-only",
    "pnpm install --frozen-lockfile",
    "pnpm install --offline --frozen-lockfile --trust-lockfile",
    "npm ci",
  ]) {
    assert.equal(finds(steps(good)), 0, good);
  }
  assert.equal(finds(docker("FROM x\nRUN cargo chef cook -p kaeso\nRUN --mount=type=cache,target=/x pnpm install\n")), 2);
  assert.equal(finds(docker("RUN cargo build --profile release \\\n  --locked -p kaeso \\\n && cargo run -p notices\n")), 1);
  assert.equal(docker("FROM x\n\nRUN a \\\n  b\nRUN c")[1].where, "Dockerfile line 5");
});
