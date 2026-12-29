import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const LANGUAGES = ["en", "de", "zh-CN"];
const catalogs = (language) => join(root, "apps/console/src/i18n/locales", language);
const pages = (language) => join(root, "apps/docs/content", language);

// Paths through the menus of the desktop apps and the screens of other products (Claude, Grok Build, GitHub, App Store Connect
// and identity providers), which no catalog of the console holds, on the page that names them.
const ELSEWHERE = {
  "api/mcp.md": ["Customize › Connectors"],
  "coding-agents/grok-build.md": ["Grok Build Settings › Models", "Models › API Keys"],
  "console/desktop-app.md": [
    "Kaeso › Check for Updates",
    "Kaeso › Nach Updates suchen",
    "Kaeso › 检查更新",
    "Edit › AutoFill › Passwords",
    "AutoFill › Passwords",
    "Bearbeiten › Automatisch ausfüllen › Passwörter",
    "Automatisch ausfüllen › Passwörter",
    "编辑 › 自动填充 › 密码",
    "自动填充 › 密码",
  ],
  "console/desktop-app-windows-linux.md": ["Help › Check for Updates", "Hilfe › Nach Updates suchen", "帮助 › 检查更新"],
  "development/releasing.md": ["Settings › Environments", "Users and Access › Integrations", "Benutzer und Zugriff › Integrationen", "用户和访问 › 集成"],
  "self-hosting/sign-in-saml.md": [
    "Applications › Applications",
    "Enterprise applications › New application › Create your own application",
    "Apps › Web and mobile apps › Add app › Add custom SAML app",
    "Basic Information › Primary email",
  ],
};

// "Turn <b>on</b>" without its marks, over and over until none is left.
function untagged(message) {
  let text = message;
  let before;
  do {
    before = text;
    text = text.replace(/<\/?\w+\/?>/g, "");
  } while (text !== before);
  return text;
}

// "{count, plural, one {# key} other {# keys}}" reads as either form.
function forms(message) {
  const open = /\{\w+, (?:plural|select|selectordinal),/.exec(message);
  if (!open) return [untagged(message)];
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

const plain = (label) => label.replace(/[\s.…。:：]+$/u, "").trim();

function labels(language) {
  const known = new Set();
  for (const file of readdirSync(catalogs(language)))
    for (const message of Object.values(JSON.parse(readFileSync(join(catalogs(language), file), "utf8"))))
      for (const form of forms(message)) known.add(plain(form));
  return known;
}

// "**Settings** › **Model retirement**", or with an arrow: the labels someone clicks one after the other.
function paths(markdown) {
  const prose = markdown.replace(/^```[\s\S]*?^```/gm, "");
  return [...prose.matchAll(/\*\*[^*\n]+\*\*(?:\s*[›→]\s*\*\*[^*\n]+\*\*)+/g)].map(([run]) =>
    [...run.matchAll(/\*\*([^*]+)\*\*/g)].map(([, label]) => plain(label)),
  );
}

const met = new Set();
for (const language of LANGUAGES) {
  test(`every path through the console on the ${language} pages is made of the console's own labels`, () => {
    const known = labels(language);
    const wrong = [];
    let checked = 0;
    for (const file of readdirSync(pages(language), { recursive: true }).filter((f) => f.endsWith(".md"))) {
      const elsewhere = ELSEWHERE[file.replaceAll("\\", "/")] ?? [];
      for (const path of paths(readFileSync(join(pages(language), file), "utf8"))) {
        if (elsewhere.includes(path.join(" › "))) {
          met.add(path.join(" › "));
          continue;
        }
        checked++;
        for (const label of path) if (!known.has(label)) wrong.push(`${relative(root, join(pages(language), file))}: "${label}" in ${path.join(" › ")}`);
      }
    }
    assert.ok(checked > 40, `only ${checked} paths found`);
    assert.deepEqual(wrong, []);
  });
}

test("every path named as another product's is on its page", () => {
  assert.deepEqual(
    Object.values(ELSEWHERE)
      .flat()
      .filter((path) => !met.has(path)),
    [],
  );
});

test("a path is read label by label, and never from code", () => {
  assert.deepEqual(paths("Open **Settings** › **Keys**, then **Save**.\n\n```\n**A** › **B**\n```\n"), [["Settings", "Keys"]]);
  assert.deepEqual(paths("Under **Settings** → **Shared links**."), [["Settings", "Shared links"]]);
  assert.deepEqual(forms("{count, plural, one {# key} other {# keys}} left"), ["# key left", "# keys left"]);
  assert.deepEqual(forms("Turn <b>on</b>"), ["Turn on"]);
  assert.deepEqual(forms("Turn <<b>b>on"), ["Turn on"]);
});
