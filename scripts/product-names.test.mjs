import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");

// Every word people read: every Markdown file (the pages, READMEs, agent guides and templates), the console's, the
// library's and the showcase's catalogs, the plugins and their listings, and the emails. CI's `node` filter lists the
// same paths. Released changelog entries stay as they were written.
const READ_BY_PEOPLE = [
  ":(glob)**/*.md",
  "apps/docs/content/**",
  "apps/docs/src/i18n/**",
  "apps/console/src/i18n/locales/**",
  "apps/showcase/src/i18n/**",
  "apps/showcase/src/guides/**",
  "packages/ui/src/i18n/**",
  "plugins/**",
  ".claude-plugin/**",
  ".cursor-plugin/**",
  "crates/kaeso-mail/src/templates.rs",
];
const HISTORY = new Set(["CHANGELOG.md"]);
const TEXT = /\.(md|json|ts|tsx|rs|txt)$/;

/**
 * Products that took a new name: a sentence may name the old one only beside the new one, as in "Grok Build (formerly
 * Cursor)", "Grok Build keeps Cursor's paths" or "Cursor 1.0, now Grok Build". `not` lists the same word meaning
 * something else, such as a paging cursor, which German writes with a capital.
 */
export const RENAMED = [
  {
    old: /\bCursor\b/,
    now: "Grok Build",
    not: ["Cursor-style paging", "Cursor-basiertes Blättern", "per Cursor", "kein Cursor einer", "ein Cursor, den"],
  },
  { old: /\bGrok CLI\b/, now: "Grok Build TUI", not: [] },
];

const FENCE = /^ *(```|~~~)[^\n]*\n[\s\S]*?^ *\1 *$/gm;
const CODE_SPAN = /`[^`\n]*`/g;
const ADDRESS = /\b[a-z][a-z0-9+.-]*:\/\/[^\s)"'<>\]]+/gi;
const SENTENCES = /(?<=[.!?;])\s+|(?<=[。！？；])|\n/;

export function oldNames(text) {
  const prose = text.replace(FENCE, "").replace(CODE_SPAN, "").replace(ADDRESS, "");
  const found = [];
  for (const sentence of prose.split(SENTENCES)) {
    for (const { old, now, not } of RENAMED) {
      if (!old.test(sentence) || sentence.includes(now)) continue;
      const left = not.reduce((s, phrase) => s.replaceAll(phrase, ""), sentence);
      if (old.test(left)) found.push(sentence.trim());
    }
  }
  return found;
}

const tracked = () =>
  execFileSync("git", ["ls-files", "-z", "--", ...READ_BY_PEOPLE], { cwd: root, encoding: "utf8" })
    .split("\0")
    .filter((file) => file && TEXT.test(file) && !HISTORY.has(file));

test("a renamed product's old name shows only beside its new one", () => {
  assert.deepEqual(oldNames("Install Kaeso from the Cursor Marketplace."), ["Install Kaeso from the Cursor Marketplace."]);
  assert.deepEqual(oldNames("| A client such as ChatGPT or Cursor | OAuth |"), ["| A client such as ChatGPT or Cursor | OAuth |"]);
  assert.deepEqual(oldNames("例如 Cursor 会发送显示名称。下一句。"), ["例如 Cursor 会发送显示名称。"]);
  assert.deepEqual(oldNames("Grok CLI replays its reasoning."), ["Grok CLI replays its reasoning."]);
  for (const fine of [
    "Grok Build (formerly Cursor) lists the server.",
    "Grok Build (früher Cursor) führt den Server auf.",
    "Grok Build（原 Cursor）会列出该服务器。",
    "The Grok Build TUI (formerly Grok CLI) replays its reasoning.",
    "Grok Build keeps Cursor's paths: add it to `.cursor/mcp.json`.",
    "Open `cursor://anysphere.cursor-deeplink/mcp/install` or https://cursor.com/docs.",
    '```json\n{ "Cursor": true }\n```',
    "`after` ist kein Cursor einer vorherigen Seite.",
    "Cursor-style paging for the console's APIs.",
    "The plugins/kaeso-cursor folder and the cursor parameter.",
  ])
    assert.deepEqual(oldNames(fine), [], fine);
});

test("every word people read calls Cursor Grok Build and Grok CLI the Grok Build TUI", () => {
  const files = tracked();
  assert.ok(files.includes("apps/docs/content/en/api/mcp.md"), "the pages are read");
  assert.ok(files.includes("apps/console/src/i18n/locales/en/account.json"), "the console's catalogs are read");
  const found = files.flatMap((file) => oldNames(readFileSync(join(root, file), "utf8")).map((sentence) => `${file}: ${sentence}`));
  assert.deepEqual(found, []);
});
