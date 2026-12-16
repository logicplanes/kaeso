import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { parse } from "yaml";

const read = (path) => parse(readFileSync(new URL(`../${path.replace(/^\.\//, "")}`, import.meta.url), "utf8"));
const release = read(".github/workflows/release.yml");

// GitHub's expressions as these files write them: inputs, other contexts (unknown here), strings, booleans, ==, !=, !, &&, ||
// and parentheses. A value nobody can know here stays unknown, so a step is only off when its condition is false for sure.
const UNKNOWN = Symbol("unknown");

function evaluate(text, inputs) {
  const tokens = text.match(/'(?:[^']|'')*'|==|!=|&&|\|\||[!()]|[A-Za-z_][\w.-]*/g) ?? [];
  let at = 0;
  const peek = () => tokens[at];
  const value = () => {
    const token = tokens[at++];
    if (token === "(") {
      const inner = or();
      at++;
      return inner;
    }
    if (token === "!") {
      const operand = value();
      return operand === UNKNOWN ? UNKNOWN : !operand;
    }
    if (token.startsWith("'")) return token.slice(1, -1).replace(/''/g, "'");
    if (token === "true" || token === "false") return token === "true";
    if (token.startsWith("inputs.")) {
      const given = inputs[token.slice("inputs.".length)];
      return given === undefined ? UNKNOWN : String(given);
    }
    return UNKNOWN;
  };
  const compare = () => {
    let left = value();
    while (peek() === "==" || peek() === "!=") {
      const negate = tokens[at++] === "!=";
      const right = value();
      left = left === UNKNOWN || right === UNKNOWN ? UNKNOWN : (String(left) === String(right)) !== negate;
    }
    return left;
  };
  const falsy = (v) => v === false || v === "";
  const and = () => {
    let left = compare();
    while (peek() === "&&") {
      at++;
      const right = compare();
      left = falsy(left) ? left : left === UNKNOWN ? (falsy(right) ? right : UNKNOWN) : right;
    }
    return left;
  };
  const or = () => {
    let left = and();
    while (peek() === "||") {
      at++;
      const right = and();
      left = left === UNKNOWN ? UNKNOWN : falsy(left) ? right : left;
    }
    return left;
  };
  return or();
}

function resolve(field, inputs) {
  if (typeof field !== "string") return field;
  const whole = /^\$\{\{(.*)\}\}$/s.exec(field.trim());
  if (whole) return evaluate(whole[1], inputs);
  return field.includes("${{") ? UNKNOWN : field;
}

const off = (condition, inputs) => condition !== undefined && resolve(condition.includes?.("${{") ? condition : `\${{ ${condition} }}`, inputs) === false;
const no = (step, name, inputs) => [undefined, false, "", "false"].includes(resolve(step.with?.[name], inputs));

// Every action a release job reaches, and what it may do there. An action that isn't listed fails the test, so a new one
// is looked at before a release runs it.
const RULES = {
  "actions/checkout": () => [],
  "actions/upload-artifact": () => [],
  "actions/attest-build-provenance": () => [],
  "docker/login-action": () => [],
  "docker/setup-buildx-action": () => [],
  "rust-lang/crates-io-auth-action": () => [],
  "taiki-e/install-action": () => [],
  "actions/download-artifact": (step, inputs) => (no(step, "run-id", inputs) ? [] : ["downloads another run's artifact"]),
  "actions/setup-node": (step, inputs) => [
    ...(no(step, "cache", inputs) ? [] : ["setup-node restores a package cache"]),
    ...(resolve(step.with?.["package-manager-cache"], inputs) === false ? [] : ["setup-node's package-manager-cache isn't false"]),
  ],
  "actions/setup-python": (step, inputs) => (no(step, "cache", inputs) ? [] : ["setup-python restores a package cache"]),
  "pnpm/action-setup": (step, inputs) => (no(step, "cache", inputs) ? [] : ["pnpm/action-setup restores the store"]),
  "docker/build-push-action": (step, inputs) => [
    ...(resolve(step.with?.["no-cache"], inputs) === true ? [] : ["builds the image with Docker's cache"]),
    ...(no(step, "cache-from", inputs) ? [] : ["builds the image from another cache"]),
  ],
  "actions/cache": () => ["restores a cache"],
  "actions/cache/restore": () => ["restores a cache"],
  "Swatinem/rust-cache": () => ["restores a Rust cache"],
};

// ci.yml runs as the release's Checks; what it builds is checked, not shipped. It's safe only while nothing the release
// downloads by name can be one of its artifacts, which the last test holds.
const CHECKS_ONLY = new Set(["./.github/workflows/ci.yml"]);

function problems(steps, inputs, where) {
  const found = [];
  for (const [i, step] of steps.entries()) {
    const here = `${where} step ${i + 1}`;
    if (off(step.if, inputs)) continue;
    if (step.run && /--cache-from|type=gha|sccache|ACTIONS_CACHE_URL/.test(step.run)) found.push(`${here}: a command uses a build cache`);
    if (!step.uses) continue;
    const uses = step.uses.split("@")[0];
    if (uses.startsWith("./.github/actions/")) {
      const action = read(`${uses}/action.yml`);
      const given = Object.fromEntries(
        Object.entries(action.inputs ?? {}).map(([name, spec]) => {
          const passed = step.with?.[name];
          const resolved = passed === undefined ? spec.default : resolve(passed, inputs);
          return [name, resolved === UNKNOWN ? undefined : resolved];
        }),
      );
      found.push(...problems(action.runs.steps, given, `${here} (${uses})`));
    } else if (RULES[uses]) {
      found.push(...RULES[uses](step, inputs).map((problem) => `${here} (${uses}): ${problem}`));
    } else {
      found.push(`${here}: ${uses} has no rule here`);
    }
  }
  return found;
}

function releaseProblems(workflow, inputs, where) {
  const found = [];
  for (const [id, job] of Object.entries(workflow.jobs)) {
    if (off(job.if, inputs)) continue;
    if (job.uses) {
      if (CHECKS_ONLY.has(job.uses)) continue;
      const called = read(job.uses);
      const declared = called.on.workflow_call.inputs ?? {};
      const given = Object.fromEntries(Object.entries(declared).map(([name, spec]) => [name, job.with?.[name] !== undefined ? "given" : spec.default]));
      for (const [name, passed] of Object.entries(job.with ?? {})) given[name] = resolve(passed, inputs) === UNKNOWN ? "given" : resolve(passed, inputs);
      found.push(...releaseProblems(called, given, `${where} ${id} (${job.uses})`));
    } else {
      found.push(...problems(job.steps ?? [], inputs, `${where} ${id}`));
    }
  }
  return found;
}

// A cache that a run on dev wrote is restored on prod, so a release would build and sign what that run left there.
test("no release job, nor an action or workflow it reaches, restores a cache that another run could have written", () => {
  assert.deepEqual(releaseProblems(release, {}, "release.yml"), []);
});

test("the rules see what they are for", () => {
  const check = (steps, inputs = {}) => problems(steps, inputs, "t");
  assert.deepEqual(check([{ uses: "actions/setup-node@x", with: { "package-manager-cache": false } }]), []);
  assert.equal(check([{ uses: "actions/setup-node@x", with: { cache: "pnpm", "package-manager-cache": false } }]).length, 1);
  assert.equal(check([{ uses: "pnpm/action-setup@x", with: { cache: true } }]).length, 1);
  assert.equal(check([{ uses: "actions/setup-python@x", with: { cache: "pip" } }]).length, 1);
  assert.equal(check([{ uses: "actions/download-artifact@x", with: { "run-id": "${{ github.event.workflow_run.id }}" } }]).length, 1);
  assert.equal(check([{ uses: "actions/setup-go@x" }]).length, 1, "an action without a rule");
  assert.equal(check([{ run: "docker buildx build --cache-from type=gha ." }]).length, 1);
  assert.deepEqual(check([{ uses: "Swatinem/rust-cache@x", if: "inputs.version == ''" }], { version: "1.2.3" }), []);
  assert.equal(check([{ uses: "Swatinem/rust-cache@x", if: "inputs.version == ''" }], { version: "" }).length, 1);
  assert.equal(check([{ uses: "./.github/actions/node" }]).length > 0, true, "the Node.js action with its default caches");
  assert.deepEqual(check([{ uses: "./.github/actions/node", with: { cache: false, libraries: true, playwright: "kaeso-docs" } }]), []);
  assert.equal(evaluate("inputs.a == 'true' && (inputs.b == 'x' || true)", { a: "true", b: "y" }), true);
  assert.equal(evaluate("inputs.a == 'true' && 'pnpm' || ''", { a: "false" }), "");
  assert.equal(evaluate("inputs.a != 'false' && runner.os == 'Linux'", { a: "false" }), false);
  assert.equal(evaluate("inputs.a != 'false' && runner.os == 'Linux'", { a: "true" }), UNKNOWN);
});

test("nothing the release downloads by name can be an artifact of the checks it runs", () => {
  const glob = (text) => text.replace(/\$\{\{[^}]*\}\}/g, "*");
  const expand = (pattern) => {
    const brace = /\{([^{}]*)\}/.exec(pattern);
    return brace ? brace[1].split(",").flatMap((choice) => expand(pattern.replace(brace[0], choice))) : [pattern];
  };
  const prefix = (pattern) => pattern.split("*")[0];
  const uploads = (workflow, artifactPrefix) =>
    Object.values(workflow.jobs).flatMap((job) =>
      (job.steps ?? [])
        .filter((s) => s.uses?.startsWith("actions/upload-artifact@"))
        .map((s) => glob(s.with.name.replace("${{ inputs.artifact-prefix }}", artifactPrefix))),
    );
  const checks = [...uploads(read(".github/workflows/ci.yml"), ""), ...uploads(read(".github/workflows/cli.yml"), "checks-")];
  const downloads = Object.values(release.jobs)
    .flatMap((job) => job.steps ?? [])
    .filter((s) => s.uses?.startsWith("actions/download-artifact@") && (s.with?.name || s.with?.pattern))
    .flatMap((s) => expand(glob(s.with.name ?? s.with.pattern)));
  for (const wanted of downloads) {
    for (const made of checks) {
      const [a, b] = [prefix(wanted), prefix(made)];
      assert.ok(!(a.startsWith(b) || b.startsWith(a)), `the release's ${wanted} could take the checks' ${made}`);
    }
  }
});
