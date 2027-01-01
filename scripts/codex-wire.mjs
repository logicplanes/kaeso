// Names what Codex can send to a Responses provider that `crates/kaeso-core/tests/coding_apps/types.json` doesn't list yet:
//   node scripts/codex-wire.mjs            compares with Codex's newest release
//   node scripts/codex-wire.mjs --renew    also writes the new list; the test coding_apps then asks for a request with each new type and field
//   node scripts/codex-wire.mjs --issue    also opens an issue, once for each release, and passes while it is open
// Needs gh, signed in. Reads Codex's source at the release's tag, and reports a type it can't find too, so that none goes unseen.
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

const LIST = new URL("../crates/kaeso-core/tests/coding_apps/types.json", import.meta.url);
const REPOSITORY = "openai/codex";
const MODELS = "codex-rs/protocol/src/models.rs";

const TOOLS = "codex-rs/tools/src/responses_api.rs";

/** Where each list of types stands in Codex's source. */
export const SOURCES = {
  item: { file: MODELS, enum: "ResponseItem" },
  message: { file: MODELS, enum: "ContentItem" },
  agent_message: { file: MODELS, enum: "AgentMessageInputContent" },
  output: { file: MODELS, enum: "FunctionCallOutputContentItem" },
  summary: { file: MODELS, enum: "ReasoningItemReasoningSummary" },
  reasoning: { file: MODELS, enum: "ReasoningItemContent" },
  search: { file: MODELS, enum: "WebSearchAction" },
  shell: { file: MODELS, enum: "LocalShellAction" },
  tool: { file: "codex-rs/tools/src/tool_spec.rs", enum: "ToolSpec", structs: TOOLS },
  effort: { file: "codex-rs/protocol/src/openai_models.rs", enum: "ReasoningEffort" },
  metadata: { file: MODELS, struct: "InternalChatMessageMetadataPassthrough" },
  field: { file: "codex-rs/codex-api/src/common.rs", struct: "ResponsesApiRequest" },
  event: { file: "codex-rs/codex-api/src/sse/responses.rs", events: "process_responses_event" },
};

const snake = (name) => name.replaceAll(/(?<=[a-z0-9])(?=[A-Z])/g, "_").toLowerCase();
const CLOSES = { "}": "{", "]": "[", ")": "(", ">": "<" };

// The source between the braces after `start`. Skips strings and comments, which hold braces of their own.
function block(text, start) {
  let depth = 0;
  const from = text.indexOf("{", start);
  const tokens = /"(?:[^"\\]|\\.)*"|\/\/.*|\/\*[\s\S]*?\*\/|[{}]/g;
  tokens.lastIndex = from;
  for (let token = tokens.exec(text); from >= 0 && token; token = tokens.exec(text)) {
    if (token[0] === "{") depth += 1;
    if (token[0] === "}") depth -= 1;
    if (depth === 0 && token[0] === "}") return text.slice(from + 1, token.index);
  }
  throw new Error(`the block at ${start} doesn't end`);
}

// A struct's fields or an enum's variants: each one's serde attributes and the rest of its source, without comments.
function members(body) {
  const found = [];
  const open = [];
  let [text, attribute, serde] = ["", "", []];
  for (const [token] of `${body},`.matchAll(/"(?:[^"\\]|\\.)*"|\/\/.*|\/\*[\s\S]*?\*\/|[\s\S]/g)) {
    if (token.startsWith("//") || token.startsWith("/*")) continue;
    if (token === "#" && !text.trim() && open.length === 0) {
      attribute = "#";
      continue;
    }
    if (token === "," && open.length === 0) {
      if (text.trim()) found.push({ serde: serde.join(", "), text: text.trim() });
      [text, serde] = ["", []];
      continue;
    }
    if (attribute) attribute += token;
    else text += token;
    // Inside an attribute or a value `<` compares.
    if ("{[(".includes(token) || (token === "<" && !attribute)) open.push(token);
    else if (CLOSES[token] && open.at(-1) === CLOSES[token]) open.pop();
    if (attribute && open.length === 0 && token === "]") {
      const inner = /^#\[serde\(([\s\S]*)\)\]$/.exec(attribute)?.[1];
      if (inner) serde.push(inner);
      attribute = "";
    }
  }
  return found;
}

function find(text, pattern, what) {
  const found = [...text.matchAll(pattern)];
  if (found.length !== 1) throw new Error(`${what} is there ${found.length} times`);
  return found[0].index;
}

const named = (text, kind, name) => block(text, find(text, new RegExp(String.raw`^pub ${kind} ${name}\b`, "gm"), `${kind} ${name}`));
// An issue quotes these names, so they have to be names and nothing else.
const given = (serde, key) =>
  [...serde.matchAll(new RegExp(String.raw`\b${key} = "([^"]*)"`, "g"))].map(([, name]) => {
    if (!/^[\w.]+$/.test(name)) throw new Error(`can't read the name ${name}`);
    return name;
  });

// The names of `body`'s fields on the wire, with a `?` after one that may be missing. `text` holds the types it flattens.
function fieldsOf(body, text) {
  return members(body).flatMap(({ serde, text: field }) => {
    if (/\bskip(?:_serializing)?\b(?!_)/.test(serde)) return [];
    const [, name, type] = /^(?:pub(?:\([^)]*\))? )?(?:r#)?(\w+)\s*:\s*([\s\S]+)$/.exec(field) ?? [];
    if (!name) throw new Error(`can't read the field ${field}`);
    if (/\bflatten\b/.test(serde))
      return [...new Set(members(named(text, "enum", type)).flatMap((one) => fieldsOf(block(one.text, 0), text)))].map((f) => `${f}?`);
    return [`${given(serde, "rename")[0] ?? name}${type.startsWith("Option<") ? "?" : ""}`];
  });
}

/** An enum's variants by their names on the wire, each with its other names and its fields, without the one that stands for all others, `#[serde(other)]` or one with only a `String`. */
export function variants(text, name, structs = text) {
  const found = members(named(text, "enum", name)).flatMap(({ serde, text: variant }) => {
    if (/\bother\b/.test(serde)) return [];
    const [, own, inside] = /^(\w+)\s*(?:\(([\w:]+)\)|\{[\s\S]*\})?$/.exec(variant) ?? [];
    if (!own) throw new Error(`can't read the variant ${variant}`);
    if (inside === "String") return [];
    const body = inside ? named(structs, "struct", inside) : variant.includes("{") ? block(variant, 0) : "";
    return [{ name: given(serde, "rename")[0] ?? snake(own), aliases: given(serde, "alias"), fields: fieldsOf(body, structs) }];
  });
  if (found.length === 0) throw new Error(`enum ${name} has no variants`);
  return found;
}

/** The names of a struct's fields. */
export function fields(text, name) {
  const names = fieldsOf(named(text, "struct", name), text).map((field) => field.replace("?", ""));
  if (names.length === 0) throw new Error(`struct ${name} has no fields`);
  return names;
}

/** The kinds of stream events a function matches. */
export function events(text, name) {
  const body = block(text, text.indexOf("{", find(text, new RegExp(String.raw`^pub fn ${name}\b`, "gm"), `fn ${name}`)));
  const names = [...body.matchAll(/^ {8}(?=["|])((?:\s*(?:\|\s*)?"[\w.]+")+)\s*=>/gm)].flatMap((m) => [...m[1].matchAll(/"([\w.]+)"/g)].map((n) => n[1]));
  if (names.length === 0) throw new Error(`fn ${name} matches no events`);
  return names;
}

const sorted = (names) => [...new Set(names)].sort();

/** Every type in `sources`, a map of path to text, by list, the fields of those that have some, and why a list can't be read. */
export function read(sources) {
  const [types, ofTypes, unread] = [{}, {}, {}];
  for (const [list, source] of Object.entries(SOURCES)) {
    const text = sources[source.file];
    try {
      if (source.enum) {
        const found = variants(text, source.enum, sources[source.structs] ?? text);
        types[list] = sorted(found.flatMap((v) => [v.name, ...v.aliases]));
        for (const v of found.filter((one) => one.fields.length > 0)) ofTypes[`${list}/${v.name}`] = sorted(v.fields);
      } else types[list] = sorted(source.struct ? fields(text, source.struct) : events(text, source.events));
    } catch (error) {
      unread[list] = error.message;
    }
  }
  return { types, fields: ofTypes, unread };
}

const flat = ({ types, fields: ofTypes }) => [
  ...Object.entries(types).flatMap(([list, names]) => names.map((name) => `${list}/${name}`)),
  ...Object.entries(ofTypes).flatMap(([type, names]) => names.map((name) => `${type}.${name}`)),
];

/** What differs between the list in the repository and Codex's, new and gone: `list/type`, and `list/type.field`, with a `?` when it may be missing. */
export function compare(known, now) {
  const [before, after] = [new Set(flat(known)), new Set(flat(now))];
  const read = (type) => !(type.split("/")[0] in (now.unread ?? {}));
  return { added: [...after].filter((t) => !before.has(t)), gone: [...before].filter((t) => !after.has(t) && read(t)) };
}

export function issue(release, added, unread = []) {
  const where = (list) => {
    const { file, enum: types, struct, events: reads } = SOURCES[list];
    return `- \`${list}\`: \`${types ?? struct ?? reads}\` in \`${file}\``;
  };
  return {
    title: `What Codex ${release} can send has changed`,
    body: [
      ...(added.length > 0
        ? [
            `These are new in Codex ${release}, and Kaeso's tests don't know them. A \`?\` stands after a field that may be missing.`,
            "",
            ...added.map((type) => `- \`${type}\``),
            "",
          ]
        : []),
      ...(unread.length > 0
        ? ["`scripts/codex-wire.mjs` can't read these any more where they were. Correct `SOURCES` or the reader in it first.", "", ...unread.map(where), ""]
        : []),
      "Run `node scripts/codex-wire.mjs --renew`. The test `coding_apps` then fails until `crates/kaeso-core/tests/coding_apps/cases.json` has a request with each new type and field, and shows what every provider gets of it. For a new `event/` no test fails: check that Kaeso's Responses streams need nothing for it.",
    ].join("\n"),
  };
}

const gh = (...args) => execFileSync("gh", args, { encoding: "utf8", maxBuffer: 64 * 1024 * 1024, stdio: ["ignore", "pipe", "pipe"] });

// A file that has moved reads as an empty one, and what stood in it as gone from there.
function source(file, tag) {
  try {
    return gh("api", "-H", "Accept: application/vnd.github.raw+json", `repos/${REPOSITORY}/contents/${file}?ref=${tag}`);
  } catch (error) {
    if (!String(error.stderr).includes("HTTP 404")) throw error;
    return "";
  }
}

function newest() {
  const { tag_name: tag } = JSON.parse(gh("api", `repos/${REPOSITORY}/releases/latest`));
  const release = /^rust-v(\d+\.\d+\.\d+)$/.exec(tag)?.[1];
  if (!release) throw new Error(`can't tell which release ${tag} is`);
  const files = [...new Set(Object.values(SOURCES).flatMap((s) => [s.file, s.structs ?? s.file]))];
  return { release, now: read(Object.fromEntries(files.map((file) => [file, source(file, tag)]))) };
}

function main(args) {
  const known = JSON.parse(readFileSync(LIST, "utf8"));
  const { release, now } = newest();
  const { added, gone } = compare(known, now);
  for (const type of added) console.log(`new in Codex ${release}: ${type}`);
  for (const type of gone) console.log(`no longer in Codex ${release}: ${type}`);
  for (const [list, why] of Object.entries(now.unread)) console.log(`can't be read in Codex ${release}: ${list}, ${why}`);
  const unread = Object.keys(now.unread);
  if (args.includes("--renew")) {
    if (unread.length > 0) throw new Error("the list stays as it is until every type can be read");
    writeFileSync(LIST, `${JSON.stringify({ codex: release, types: now.types, fields: now.fields }, null, 2)}\n`);
    return;
  }
  if (added.length + unread.length === 0) {
    console.log(`Codex ${release} sends nothing the tests don't know.`);
    return;
  }
  if (args.includes("--issue")) {
    const { title, body } = issue(release, added, unread);
    const found = JSON.parse(gh("issue", "list", "--state", "all", "--limit", "20", "--search", `in:title "${title}"`, "--json", "title,state"));
    const states = found.filter((one) => one.title === title).map((one) => one.state);
    if (states.includes("OPEN")) {
      console.log(`The issue "${title}" is open.`);
      return;
    }
    if (states.length > 0) console.log(`The issue "${title}" is closed, but the list isn't renewed.`);
    else console.log(gh("issue", "create", "--title", title, "--body", body).trim());
  }
  process.exitCode = 1;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) main(process.argv.slice(2));
