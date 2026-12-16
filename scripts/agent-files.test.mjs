import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { after, test } from "node:test";
import { PR_SECTIONS, PR_TEMPLATE, anchors, pnpmCommands, problems, repositoryPaths } from "./agent-files.mjs";

const made = [];
after(() => {
  for (const dir of made) rmSync(dir, { recursive: true, force: true });
});

function repository(files) {
  const root = mkdtempSync(join(tmpdir(), "kaeso-agent-files-"));
  made.push(root);
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text);
  }
  execFileSync("git", ["init", "-q"], { cwd: root });
  return root;
}

const TEMPLATE = PR_SECTIONS.map((s) => `## ${s}\n`).join("\n");
const SOUND = {
  "package.json": JSON.stringify({ scripts: { test: "x", shots: "x" } }),
  "apps/console/package.json": JSON.stringify({ name: "kaeso-console", scripts: { e2e: "x" } }),
  "apps/console/scripts/shots.mjs": "",
  "AGENTS.md": "# Rules\n\n## Before you push\n\nRun `pnpm test` and `pnpm --filter kaeso-console e2e`; see [the console](apps/console/AGENTS.md#checks).\n",
  "CLAUDE.md": "@AGENTS.md\n",
  "apps/console/AGENTS.md":
    "# Console\n\nThe root [`AGENTS.md`](../../AGENTS.md#before-you-push).\n\n## Checks\n\n`scripts/shots.mjs` and `apps/console/scripts/shots.mjs`.\n",
  "apps/console/CLAUDE.md": "@AGENTS.md\n",
  [PR_TEMPLATE]: TEMPLATE,
};

test("the repository's agent files link, name and run only what exists, and the pull request template asks for every section", () => {
  assert.deepEqual(problems(), []);
});

test("a sound set of agent files has no problems", () => {
  assert.deepEqual(problems(repository(SOUND)), []);
});

test("every kind of problem is named with its file", () => {
  const root = repository({
    ...SOUND,
    "AGENTS.md":
      "# Rules\n\nRun `pnpm tset` and `pnpm --filter kaeso-console e3e` and `pnpm --filter kaeso-cosnole e2e`.\n" +
      "See [gone](docs/gone.md), [no heading](apps/console/AGENTS.md#nowhere) and [docs](https://docs.kaeso.app/development/testing#pictures).\n" +
      "`crates/kaeso-server/src/gone.rs` holds it.\n",
    "apps/console/AGENTS.md": "# Console\n\nNo link to the root rules, and `scripts/gone.mjs`.\n",
    "apps/docs/content/en/development/testing.md": "# Testing\n\n## Before a change is done\n",
    "packages/AGENTS.md": "# Packages\n\n[Root](../AGENTS.md).\n",
    [PR_TEMPLATE]: "## What and why\n\n## Testing\n",
  });
  assert.deepEqual(problems(root).sort(), [
    `${PR_TEMPLATE}: has no "## Pictures" section`,
    `${PR_TEMPLATE}: has no "## Security" section`,
    `${PR_TEMPLATE}: has no "## What people notice" section`,
    "AGENTS.md: https://docs.kaeso.app/development/testing#pictures: the page has no heading #pictures",
    "AGENTS.md: links apps/console/AGENTS.md#nowhere, whose page has no heading #nowhere",
    "AGENTS.md: links docs/gone.md, which doesn't exist",
    "AGENTS.md: names `crates/kaeso-server/src/gone.rs`, which doesn't exist",
    "AGENTS.md: runs `pnpm --filter kaeso-console e3e`, which isn't a script of kaeso-console",
    "AGENTS.md: runs `pnpm --filter kaeso-cosnole e2e`, but no package is called kaeso-cosnole",
    "AGENTS.md: runs `pnpm tset`, which isn't a script in package.json",
    "apps/console/AGENTS.md: doesn't link the root rules (../../AGENTS.md)",
    "apps/console/AGENTS.md: names `scripts/gone.mjs`, which doesn't exist",
    "packages/AGENTS.md: has no packages/CLAUDE.md beside it that loads it with @AGENTS.md",
  ]);
});

test("anchors are GitHub's: lowercase, punctuation dropped, letters of every language kept, repeats numbered", () => {
  const text =
    "# Before you push\n\n## Bevor eine Änderung fertig ist\n\n### `pnpm shots` and *pictures*\n\n## 完成变更之前\n\n```sh\n# not a heading\n```\n\n## Repeated\n\n## Repeated\n";
  assert.deepEqual(
    [...anchors(text)],
    ["before-you-push", "bevor-eine-änderung-fertig-ist", "pnpm-shots-and-pictures", "完成变更之前", "repeated", "repeated-1"],
  );
});

test("paths and commands are read from code, not from prose or links", () => {
  const text =
    "Run `pnpm shots --help` or `KAESO_X=1 pnpm --filter kaeso-docs lastmod`, then `pnpm exec vitest`, `pnpm dlx x`, `pnpm -r build`, `pnpm --dir apps/docs x`, " +
    "`pnpm -C apps/docs x`, `pnpm --filter=kaeso-console e2e`, `pnpm -F kaeso-ui... build`, `pnpm --workspace-concurrency 1 e2e`, `pnpm approve-builds` and `pnpm i`.\n\n" +
    "```sh\npnpm build:packages\n```\n\n`apps/console/` and `src/test/network.ts`, not `owner/repo`, `/settings/account` or https://example.com/a/b.\n";
  assert.deepEqual(pnpmCommands(text), [
    { filter: undefined, script: "shots" },
    { filter: "kaeso-docs", script: "lastmod" },
    { filter: "kaeso-console", script: "e2e" },
    { filter: "kaeso-ui...", script: "build" },
    { filter: undefined, script: "e2e" },
    { filter: undefined, script: "build:packages" },
  ]);
  assert.deepEqual(repositoryPaths(text), ["apps/console/", "src/test/network.ts"]);
});
