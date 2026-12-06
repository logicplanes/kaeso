import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");

// The gateway's own test keeps this snapshot equal to `settings()`, so the page follows the code through it.
const SNAPSHOT = "crates/kaeso-server/tests/server/snapshots/server__configuration_reference__settings_reference.snap";
const PAGE = (language) => `apps/docs/content/${language}/self-hosting/configuration.md`;

const WORDS = {
  en: { text: "text", bool: "bool", integer: "integer", secret: "secret", required: "required", default: "default" },
  de: { text: "Text", bool: "Bool", integer: "Ganzzahl", secret: "Secret", required: "erforderlich", default: "Standard" },
  "zh-CN": { text: "文本", bool: "布尔", integer: "整数", secret: "机密", required: "必填", default: "默认值" },
};

function cells(row) {
  return row
    .trim()
    .replace(/^\||\|$/g, "")
    .split(/(?<!\\)\|/)
    .map((cell) => cell.trim().replaceAll("\\|", "|"));
}

function settings(snapshot) {
  return snapshot
    .split("\n")
    .filter((line) => line.startsWith("| `"))
    .map((line) => {
      const [env, key, kind, fallback] = cells(line);
      const [type, secret] = kind.split(", ");
      return {
        env: env.slice(1, -1),
        key: key.slice(1, -1),
        type,
        secret: secret === "secret",
        fallback,
      };
    });
}

function expectedMeta(setting, words) {
  const parts = [`\`${setting.key}\``, words[setting.type]];
  if (setting.secret) parts.push(words.secret);
  if (setting.fallback === "required") parts.push(words.required);
  else if (setting.fallback !== "—") parts.push(`${words.default} ${setting.fallback}`);
  return parts.join(" · ");
}

function entries(page) {
  const found = new Map();
  const lines = page.split("\n");
  for (const [i, line] of lines.entries()) {
    const heading = /^#### `(KAESO_[A-Z0-9_]+)`$/.exec(line);
    if (heading) found.set(heading[1], { meta: lines[i + 2] ?? "", count: (found.get(heading[1])?.count ?? 0) + 1 });
  }
  return found;
}

function baseUrls(page) {
  const found = new Map();
  for (const line of page.split("\n")) {
    if (!line.startsWith("| ")) continue;
    const row = cells(line);
    const env = /^`(KAESO_PROVIDERS_[A-Z0-9_]+_BASE_URL)`$/.exec(row[1] ?? "");
    if (env) found.set(env[1], row[2]);
  }
  return found;
}

const snapshot = settings(readFileSync(join(root, SNAPSHOT), "utf8"));

test("the snapshot lists settings with their types", () => {
  assert.ok(snapshot.length > 100);
  for (const s of snapshot) assert.ok(["text", "bool", "integer"].includes(s.type), `${s.env}: ${s.type}`);
});

for (const [language, words] of Object.entries(WORDS)) {
  test(`every setting is on the ${language} configuration page with its key, type and default`, () => {
    const page = readFileSync(join(root, PAGE(language)), "utf8");
    const found = entries(page);
    const urls = baseUrls(page);
    for (const s of snapshot) {
      if (/^providers\.[a-z0-9-]+\.base_url$/.test(s.key)) {
        assert.equal(urls.get(s.env), s.fallback, `${PAGE(language)}: the base URL table's default for ${s.env}`);
        continue;
      }
      const entry = found.get(s.env);
      assert.ok(entry, `${PAGE(language)} has no entry #### \`${s.env}\``);
      assert.equal(entry.count, 1, `${PAGE(language)} has #### \`${s.env}\` more than once`);
      assert.equal(entry.meta, expectedMeta(s, words), `${PAGE(language)}: the line under #### \`${s.env}\``);
    }
    const known = new Set(snapshot.map((s) => s.env));
    for (const env of [...found.keys(), ...urls.keys()]) assert.ok(known.has(env), `${PAGE(language)} documents ${env}, which is no setting`);
  });
}

test("a meta line names the key, the type, a secret and the default", () => {
  const words = WORDS.en;
  assert.equal(expectedMeta({ key: "postgres.url", type: "text", secret: true, fallback: "required" }, words), "`postgres.url` · text · secret · required");
  assert.equal(expectedMeta({ key: "listen", type: "text", secret: false, fallback: "`0.0.0.0:8080`" }, words), "`listen` · text · default `0.0.0.0:8080`");
  assert.equal(expectedMeta({ key: "valkey.ca", type: "text", secret: false, fallback: "—" }, words), "`valkey.ca` · text");
});

test("an entry is found once with the line two below its heading", () => {
  const page = "#### `KAESO_LISTEN`\n\n`listen` · text\n\nAddress.\n\n#### `KAESO_LISTEN`\n\nx\n";
  assert.deepEqual(entries(page).get("KAESO_LISTEN"), { meta: "x", count: 2 });
  assert.equal(
    baseUrls("| OpenAI | `KAESO_PROVIDERS_OPENAI_BASE_URL` | `https://api.openai.com` |").get("KAESO_PROVIDERS_OPENAI_BASE_URL"),
    "`https://api.openai.com`",
  );
});
