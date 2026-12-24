import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const LANGUAGES = ["en", "de", "zh-CN"];
const catalogs = (language) => join(root, "apps/console/src/i18n/locales", language);
const pages = (language) => join(root, "apps/docs/content", language);

// Paths through the menus of the desktop apps and through the screens of other products (GitHub, identity providers, Claude and
// Grok Build), which no catalog of the console holds.
const ELSEWHERE = [
  "api/mcp.md",
  "coding-agents/grok-build.md",
  "console/desktop-app.md",
  "console/desktop-app-windows-linux.md",
  "development/releasing.md",
  "self-hosting/sign-in-saml.md",
];

// "{count, plural, one {# key} other {# keys}}" reads as either form.
function forms(message) {
  const open = /\{\w+, (?:plural|select|selectordinal),/.exec(message);
  if (!open) return [message.replace(/<\/?\w+\/?>/g, "")];
  let depth = 0;
  let end = open.index;
  do {
    if (message[end] === "{") depth++;
    if (message[end] === "}") depth--;
    end++;
  } while (depth > 0);
  const inner = message.slice(open.index + open[0].length, end - 1);
  return [...inner.matchAll(/=?\w+\s*\{((?:[^{}]|\{[^{}]*\})*)\}/g)].flatMap(([, form]) => forms(message.slice(0, open.index) + form + message.slice(end)));
}

const plain = (label) => label.trim().replace(/[.…。:：]+$/u, "");

function labels(language) {
  const known = new Set();
  for (const file of readdirSync(catalogs(language)))
    for (const message of Object.values(JSON.parse(readFileSync(join(catalogs(language), file), "utf8"))))
      for (const form of forms(message)) known.add(plain(form));
  return known;
}

// "**Settings** › **Model retirement**": the labels someone clicks one after the other.
function paths(markdown) {
  const prose = markdown.replace(/^```[\s\S]*?^```/gm, "");
  return [...prose.matchAll(/\*\*[^*\n]+\*\*(?:\s*›\s*\*\*[^*\n]+\*\*)+/g)].map(([run]) =>
    [...run.matchAll(/\*\*([^*]+)\*\*/g)].map(([, label]) => plain(label)),
  );
}

for (const language of LANGUAGES) {
  test(`every path through the console on the ${language} pages is made of the console's own labels`, () => {
    const known = labels(language);
    const wrong = [];
    let checked = 0;
    for (const file of readdirSync(pages(language), { recursive: true }).filter((f) => f.endsWith(".md"))) {
      if (ELSEWHERE.includes(file.replaceAll("\\", "/"))) continue;
      for (const path of paths(readFileSync(join(pages(language), file), "utf8"))) {
        checked++;
        for (const label of path) if (!known.has(label)) wrong.push(`${relative(root, join(pages(language), file))}: "${label}" in ${path.join(" › ")}`);
      }
    }
    assert.ok(checked > 40, `only ${checked} paths found`);
    assert.deepEqual(wrong, []);
  });
}

test("a path is read label by label, and never from code", () => {
  assert.deepEqual(paths("Open **Settings** › **Keys**, then **Save**.\n\n```\n**A** › **B**\n```\n"), [["Settings", "Keys"]]);
  assert.deepEqual(forms("{count, plural, one {# key} other {# keys}} left"), ["# key left", "# keys left"]);
  assert.deepEqual(forms("Turn <b>on</b>"), ["Turn on"]);
});
