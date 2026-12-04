import assert from "node:assert/strict";
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { basename, dirname, extname, join, relative } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const json = (path) => JSON.parse(readFileSync(join(root, path), "utf8"));
const text = (path) => readFileSync(join(root, path), "utf8");
const version = json("package.json").version;
const KEBAB = /^[a-z0-9]+(-[a-z0-9]+)*$/;

// Claude Code installs plugins/kaeso from the plugin directory, Grok Build (formerly Cursor) installs plugins/kaeso-cursor, a
// folder name its marketplace listing points to.
const CLAUDE = "plugins/kaeso";
const CURSOR = "plugins/kaeso-cursor";

const files = (dir) =>
  readdirSync(join(root, dir), { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile() || entry.isSymbolicLink())
    .map((entry) => relative(root, join(entry.parentPath, entry.name)))
    .sort();

const skill = (path) => {
  const [, front = "", body = ""] = /^---\n([\s\S]*?)\n---\n([\s\S]*)$/.exec(text(path)) ?? [];
  return { name: /^name: (.*)$/m.exec(front)?.[1], description: /^description: (.*)$/m.exec(front)?.[1] ?? "", body };
};

const CODE_BLOCK = /^```[^\n]*\n[\s\S]*?^```$/gm;
const words = (markdown) => markdown.replace(CODE_BLOCK, "").split(/\s+/).filter(Boolean);

test("each marketplace lists its plugin's folder, and the folder's manifest carries the listed name", () => {
  for (const [file, manifest, folder] of [
    [".claude-plugin/marketplace.json", ".claude-plugin/plugin.json", CLAUDE],
    [".cursor-plugin/marketplace.json", ".cursor-plugin/plugin.json", CURSOR],
  ]) {
    const market = json(file);
    assert.match(market.name, KEBAB, file);
    assert.ok(market.owner?.name, file);
    assert.deepEqual(
      market.plugins.map((entry) => entry.source.replace(/^\.\//, "")),
      [folder],
      file,
    );
    for (const entry of market.plugins) {
      assert.match(entry.name, KEBAB, file);
      assert.equal(json(join(folder, manifest)).name, entry.name, `${file}: ${entry.name}`);
    }
  }
  assert.deepEqual(readdirSync(join(root, "plugins")).sort(), [CLAUDE, CURSOR].map((dir) => basename(dir)).sort());
});

for (const [dir, manifest] of [
  [CLAUDE, ".claude-plugin/plugin.json"],
  [CURSOR, ".cursor-plugin/plugin.json"],
]) {
  test(`${dir} ships the release's version, its license and a README`, () => {
    const plugin = json(`${dir}/${manifest}`);
    assert.equal(plugin.version, version);
    assert.equal(plugin.license, json("package.json").license);
    assert.equal(text(`${dir}/LICENSE`), text("LICENSE"));
    assert.ok(words(text(`${dir}/README.md`)).length >= 40, "the directories ask for a README of 40 words or more outside code blocks");
    assert.match(plugin.homepage, /^https:\/\//);
  });

  test(`${dir}'s skills say when to use them`, () => {
    for (const name of readdirSync(join(root, dir, "skills"))) {
      const { name: declared, description } = skill(`${dir}/skills/${name}/SKILL.md`);
      assert.equal(declared, name);
      assert.ok(description.length >= 40, name);
      assert.match(description, /^Use when /, name);
    }
  });
}

// The plugin directory reads the icon from .claude-plugin/icon.png or from `icon`: a square PNG or JPEG of 512 to 2048 px
// under 2 MB. Only plugin.json and the icon belong in .claude-plugin; every other file sits at the plugin's root.
test("the Claude Code plugin has its listing icon next to its manifest, its links, and no Grok Build files", () => {
  const claude = json(`${CLAUDE}/.claude-plugin/plugin.json`);
  assert.equal(claude.icon, "./.claude-plugin/icon.png");
  assert.deepEqual(readdirSync(join(root, CLAUDE, ".claude-plugin")).sort(), ["icon.png", "plugin.json"]);
  const icon = readFileSync(join(root, CLAUDE, claude.icon));
  assert.ok(icon.subarray(0, 8).equals(Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a])), "the icon is a PNG");
  assert.equal(icon.subarray(12, 16).toString("latin1"), "IHDR");
  const [width, height] = [icon.readUInt32BE(16), icon.readUInt32BE(20)];
  assert.equal(width, height, "the icon is square");
  assert.ok(width >= 512 && width <= 2048, `the icon is ${width} px wide`);
  assert.ok(icon.length < 2 * 1024 * 1024, "the icon is under 2 MB");
  for (const url of [claude.homepage, claude.documentationUrl, claude.supportUrl, claude.privacyPolicyUrl]) assert.match(url, /^https:\/\//);
  assert.equal(existsSync(join(root, CLAUDE, ".cursor-plugin")), false);
  assert.equal(existsSync(join(root, CURSOR, ".claude-plugin")), false);
});

test("the Claude Code plugin's marketplace entry describes it as its manifest does and leaves the listing fields to the manifest", () => {
  const [entry] = json(".claude-plugin/marketplace.json").plugins;
  assert.equal(entry.description, json(`${CLAUDE}/.claude-plugin/plugin.json`).description);
  for (const field of ["icon", "documentationUrl", "supportUrl", "privacyPolicyUrl", "termsOfServiceUrl"]) assert.equal(entry[field], undefined, field);
});

// The plugin directory refuses a plugin whose text tells Claude or the user to add an MCP server the plugin doesn't
// declare, and it accepts a declared server only at one fixed public address. Every Kaeso install has its own address,
// so the plugin is its skill alone: it says how to use Kaeso's tools where a conversation has them, and connecting
// Kaeso is left to the console's Add to Claude dialog and the documentation.
const ADDS_A_SERVER = [
  ["a `claude mcp` command", /\bclaude mcp\b/i, "Run `claude mcp add --transport http --scope user kaeso https://<their install>/mcp`."],
  ["a transport option", /--transport\b/, "Add it with --transport http."],
  ["the `/mcp` command", /(^|[^\w/.:-])\/mcp\b/m, "Then they run `/mcp`, choose `kaeso` and **Authenticate**."],
  ["an install's MCP address", /(\.example\.com|>|\})\/mcp\b/, "Claude connects to `https://kaeso.example.com/mcp`."],
  [
    "a connector form or link",
    /customize\/connectors|admin-settings\/connectors|add-custom-connector|connectorUrl|custom connector/i,
    "Open **Customize** › **Connectors** and choose **Add custom connector**.",
  ],
  ["the console's connect buttons", /\bAdd to (Claude|Cursor|Grok Build|VS Code)\b/i, "Choose **Add to Claude** in the console."],
  ["an MCP server configuration", /\.?\bmcp\.json\b|\bmcpServers\b|\/plugin configure|\buser_config\b/, "Set `${user_config.kaeso_mcp_url}` in `.mcp.json`."],
  [
    "a step that adds or connects a server",
    /\b(add|connect)(s|ing)? (the |a |an |your |their )?(kaeso |kaeso's )?(mcp )?(server|connector|install)\b/i,
    "Help the user connect their Kaeso install first.",
  ],
  ["a section about connecting", /^#+ .*\bconnect/im, "## Connecting Kaeso"],
];

test("each rule about adding a server catches the sentence it is written against", () => {
  for (const [what, pattern, sample] of ADDS_A_SERVER) assert.match(sample, pattern, what);
});

test("the Claude Code plugin declares no MCP server and nothing in it tells Claude or the user to add one", () => {
  const claude = json(`${CLAUDE}/.claude-plugin/plugin.json`);
  for (const key of ["mcpServers", "userConfig", "lspServers", "hooks"]) assert.equal(claude[key], undefined, key);
  for (const file of [".mcp.json", "mcp.json", "hooks/hooks.json"]) assert.equal(existsSync(join(root, CLAUDE, file)), false, file);
  const [entry] = json(".claude-plugin/marketplace.json").plugins;
  const texts = [
    ...files(CLAUDE)
      .filter((file) => !IMAGES[extname(file).toLowerCase()])
      .map((file) => [file, text(file)]),
    [".claude-plugin/marketplace.json", JSON.stringify(entry)],
  ];
  for (const [file, content] of texts) for (const [what, pattern] of ADDS_A_SERVER) assert.doesNotMatch(content, pattern, `${file} has ${what}`);
});

test("the Release workflow's Tag job fast-forwards claude-plugin, the branch the plugin directory follows, to the release commit only", () => {
  const workflow = text(".github/workflows/release.yml");
  const tag = workflow.slice(workflow.indexOf("\n  tag:"), workflow.indexOf("\n  sync:"));
  const pushes = workflow.split("\n").filter((line) => line.includes("claude-plugin") && line.includes("git push"));
  assert.deepEqual(
    pushes.map((line) => line.trim()),
    ['if out="$(git push origin "HEAD:refs/heads/claude-plugin" 2>&1)"; then', 'echo "git push origin v$VERSION^{commit}:refs/heads/claude-plugin"'],
  );
  for (const line of pushes) assert.ok(tag.includes(line), line);
  assert.ok(tag.indexOf("refs/heads/claude-plugin") > tag.indexOf('git push origin "refs/tags/v$VERSION"'), "after the tag");
});

test("the Grok Build plugin asks for the instance's address and reaches its MCP server there", () => {
  const cursor = json(`${CURSOR}/.cursor-plugin/plugin.json`);
  assert.match(cursor.logo, /^[\w/-]+\.svg$/);
  assert.match(text(join(CURSOR, cursor.logo)), /^<svg [^>]*viewBox="0 0 512 512"/);
  const config = text(`${CURSOR}/mcp.json`);
  for (const server of Object.values(JSON.parse(config).mcpServers)) assert.match(server.url, /^\$\{\w+\}\/mcp$/);
  for (const name of [...config.matchAll(/\$\{(\w+)\}/g)].map((m) => m[1])) {
    assert.equal(cursor.variables.properties[name]?.type, "string", name);
    assert.ok(cursor.variables.required.includes(name), name);
  }
});

// The MCP server names each tool after its method and route, as `route_name` in crates/kaeso-server/src/mcp/tools.rs
// does, and offers only operations an agent may call, plus show_usage_stats, which draws its own view.
test("every tool the skills name is one the MCP server offers", () => {
  const singular = (w) => (w.endsWith("ies") ? `${w.slice(0, -3)}y` : w.endsWith("ases") ? w.slice(0, -2) : w.endsWith("ss") ? w : w.replace(/s$/, ""));
  const routeName = (method, path) => {
    const segments = path.replace("/platform/v1", "").split("/").filter(Boolean);
    const words = [];
    for (let i = 0; i < segments.length; i += 1) {
      const next = segments[i + 1];
      if (!segments[i].startsWith("{") && next?.startsWith("{")) {
        const one = singular(segments[i]);
        words.push(one, ...(one === segments[i] ? [next.slice(1, -1)] : []));
        i += 1;
      } else words.push(segments[i].replace(/[{}]/g, ""));
    }
    if (words[0] === "org" && words[1] === "project") words.shift();
    return [method, ...words].join("_").replaceAll("-", "_");
  };
  const offered = new Set(["show_usage_stats"]);
  for (const [path, item] of Object.entries(json("openapi.json").paths))
    for (const [method, op] of Object.entries(item)) if (op?.operationId && op.security?.some((req) => "agent" in req)) offered.add(routeName(method, path));
  for (const name of readdirSync(join(root, CLAUDE, "skills"))) {
    const named = [...skill(`${CLAUDE}/skills/${name}/SKILL.md`).body.matchAll(/`((?:get|post|put|patch|delete|show)_[a-z_]+)`/g)].map((m) => m[1]);
    assert.ok(named.length >= 20, `${name} names ${named.length} tools`);
    for (const tool of named) assert.ok(offered.has(tool), `${name} names ${tool}, which the MCP server doesn't offer`);
  }
});

test("the Grok Build plugin ships the Claude Code plugin's skills unchanged", () => {
  const skills = (dir) => readdirSync(join(root, dir, "skills")).sort();
  assert.deepEqual(skills(CURSOR), skills(CLAUDE));
  for (const name of skills(CLAUDE)) assert.equal(text(`${CURSOR}/skills/${name}/SKILL.md`), text(`${CLAUDE}/skills/${name}/SKILL.md`), name);
});

// What the plugin directory accepts from any organization: text, complete PNG, JPEG, GIF and WebP images, nothing it
// would hold for a reviewer (another binary such as .ico, a file over 256 KiB, more than 512 files) and no system files.
const ALLOWED = new Set([".md", ".markdown", ".txt", ".json", ".yaml", ".yml", ".png", ".jpg", ".jpeg", ".gif", ".webp"]);
const NAMED = new Set(["LICENSE", ".gitignore"]);
const SYSTEM = new Set([".DS_Store", "Thumbs.db", "desktop.ini"]);
const IMAGES = {
  ".png": (b) => b.subarray(0, 8).equals(Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a])),
  ".jpg": (b) => b[0] === 0xff && b[1] === 0xd8 && b[2] === 0xff,
  ".jpeg": (b) => b[0] === 0xff && b[1] === 0xd8 && b[2] === 0xff,
  ".gif": (b) => /^GIF8[79]a/.test(b.subarray(0, 6).toString("latin1")),
  ".webp": (b) => b.subarray(0, 4).toString("latin1") === "RIFF" && b.subarray(8, 12).toString("latin1") === "WEBP",
};
const PACKAGE_MANAGER = new Set([
  "package.json",
  "package-lock.json",
  "npm-shrinkwrap.json",
  "pnpm-workspace.yaml",
  "pnpm-lock.yaml",
  "yarn.lock",
  ".yarnrc.yml",
  ".npmrc",
  "bun.lock",
  "deno.json",
  "composer.json",
  "requirements.txt",
]);
const utf8 = new TextDecoder("utf-8", { fatal: true });
const urls = (value, found = []) => {
  if (Array.isArray(value)) for (const item of value) urls(item, found);
  else if (value && typeof value === "object")
    for (const [key, item] of Object.entries(value)) {
      if ((key === "url" || key === "authServerMetadataUrl") && typeof item === "string") found.push(item);
      else urls(item, found);
    }
  return found;
};

test("every file of the Claude Code plugin is a type the plugin directory accepts from any organization", () => {
  const all = files(CLAUDE);
  assert.ok(all.length <= 512, `${all.length} files`);
  const images = all.filter((file) => IMAGES[extname(file).toLowerCase()]).map((file) => basename(file));
  for (const file of all) {
    const name = basename(file);
    const ext = extname(name).toLowerCase();
    const bytes = readFileSync(join(root, file));
    assert.equal(statSync(join(root, file)).isFile(), true, `${file} is a link`);
    assert.ok(!SYSTEM.has(name) && !file.split("/").includes("__MACOSX"), `${file} is a system file`);
    assert.ok(NAMED.has(name) || ALLOWED.has(ext), `${file} is not Markdown, text, JSON, YAML or a PNG, JPEG, GIF or WebP image`);
    assert.equal(PACKAGE_MANAGER.has(name), false, `${file} is a package manager's configuration`);
    assert.notEqual(bytes.subarray(0, 2).toString("latin1"), "#!", `${file} starts with #!`);
    if (IMAGES[ext]) {
      assert.ok(IMAGES[ext](bytes), `${file} is not the image its name says`);
      continue;
    }
    assert.ok(bytes.length < 256 * 1024, `${file} is 256 KiB or more`);
    assert.doesNotThrow(() => utf8.decode(bytes), `${file} is not UTF-8`);
    assert.equal(bytes.includes(0), false, `${file} has a NUL byte`);
    if ([".md", ".markdown"].includes(ext)) {
      const code = [...bytes.toString("utf8").matchAll(/`[^`\n]+`|^```[^\n]*\n[\s\S]*?^```$/gm)].map((m) => m[0]).join("\n");
      for (const image of images) assert.equal(code.includes(image), false, `${file} names ${image} in code`);
    }
    if (ext === ".json")
      for (const url of urls(JSON.parse(bytes.toString("utf8")))) {
        assert.equal(url.includes("${"), false, `${file}: ${url} has a variable`);
        assert.match(url, /^[\x21-\x7e]+$/, `${file}: ${url} is not plain ASCII`);
      }
  }
});
