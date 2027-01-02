import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { parse } from "yaml";
import { compare, events, fields, issue, read, SOURCES, variants } from "./codex-wire.mjs";

const STRUCTS = `
pub struct Compaction {
    pub encrypted_content: String,
    pub r#type: Option<String>,
}
pub enum ImageReference {
    Inline { image_url: Arc<str> },
    File { file_id: String },
}
`;

const ITEMS = `
#[derive(Debug)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ResponseItem {
    // A brace in a comment: {
    AdditionalTools {
        #[serde(rename = "kind")]
        note: String,
        tools: Vec<Value>,
        by_name: Option<HashMap<String, Vec<u8>>>,
    },
    Message { role: String, #[debug("{:?} <{", &x[..x.floor(/*index*/ 512)])] text: String, #[serde(flatten)] image: ImageReference },
    #[serde(
        rename = "compaction",
        alias = "compaction_summary",
    )]
    Compacted(Compaction),
    CompactionTrigger,
    #[serde(other)]
    Other,
}

pub enum ResponseItemKind { Unrelated }
`;

const names = (found) => found.flatMap((v) => [v.name, ...v.aliases]);

test("reads an enum's names on the wire, renamed ones and aliases included", () => {
  assert.deepEqual(names(variants(ITEMS, "ResponseItem", STRUCTS)), ["additional_tools", "message", "compaction", "compaction_summary", "compaction_trigger"]);
});

test("reads each variant's fields, and which of them may be missing", () => {
  const found = Object.fromEntries(variants(ITEMS, "ResponseItem", STRUCTS).map((v) => [v.name, v.fields]));
  assert.deepEqual(found, {
    additional_tools: ["kind", "tools", "by_name?"],
    message: ["role", "text", "image_url?", "file_id?"],
    compaction: ["encrypted_content", "type?"],
    compaction_trigger: [],
  });
});

test("reads levels, without the one for any other word", () => {
  const source = "pub enum ReasoningEffort {\n    None,\n    #[default]\n    Medium,\n    XHigh,\n    /// Any other.\n    Custom(String),\n}";
  assert.deepEqual(names(variants(source, "ReasoningEffort")), ["none", "medium", "xhigh"]);
});

test("reads a struct's own fields", () => {
  const source = `
pub struct Request {
    // pub old: String,
    pub model: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r#type: Option<Vec<(String, { 2 })>>,
    #[serde(default, skip_serializing)]
    pub read_only: Option<u64>,
    #[serde(skip)]
    pub inner: bool,
}`;
  assert.deepEqual(fields(source, "Request"), ["model", "type"]);
});

test("reads the events a function matches, not the strings inside an arm", () => {
  const source = `
pub fn process(event: Event) -> Result<Option<Out>, Error> {
    match event.kind.as_str() {
        "error" => {
            match reason { "content_filter" => 1, _ => 2 }
        }
        "response.completed" | "response.incomplete" => {}
        "codex.metadata"
        | "response.in_progress" => {}
        kind if kind.ends_with(".delta") => {}
        _ => {}
    }
}`;
  assert.deepEqual(events(source, "process"), ["error", "response.completed", "response.incomplete", "codex.metadata", "response.in_progress"]);
});

test("reads a long line of strings that is no arm in no time", () => {
  const source = `pub fn process() {\n        "."${'\t"."'.repeat(30)};\n        "one" => {}\n}`;
  const start = performance.now();
  assert.deepEqual(events(source, "process"), ["one"]);
  assert.ok(performance.now() - start < 1000);
});

test("stops when Codex moved or renamed what it reads", () => {
  assert.throws(() => variants(ITEMS, "InputItem"), /enum InputItem is there 0 times/);
  assert.throws(() => variants(ITEMS, "ResponseItem", "pub struct Other {}"), /enum ImageReference is there 0 times|struct Compaction is there 0 times/);
  assert.throws(() => variants("pub enum Item { Odd<T> { it: T } }", "Item"), /can't read the variant/);
  assert.throws(() => fields("pub struct Request;\n", "Request"), /doesn't end/);
  assert.throws(() => events("pub fn process() { other() }", "process"), /matches no events/);
  assert.throws(() => variants('pub enum Item {\n    #[serde(rename = "a` @b")]\n    A,\n}', "Item"), /can't read the name/);
});

test("names what is new and what is gone, fields and whether they may be missing included", () => {
  const known = { types: { item: ["message", "old"], tool: ["custom"] }, fields: { "item/message": ["id", "role"] } };
  const now = { types: { item: ["message", "new"], tool: ["custom"], shell: ["exec"] }, fields: { "item/message": ["id?", "phase?", "role"] } };
  assert.deepEqual(compare(known, now), {
    added: ["item/new", "shell/exec", "item/message.id?", "item/message.phase?"],
    gone: ["item/old", "item/message.id"],
  });
});

test("the issue names the release, each new type and each list that can't be read", () => {
  const { title, body } = issue("9.9.9", ["item/new", "item/message.phase?"]);
  assert.equal(title, "What Codex 9.9.9 can send has changed");
  assert.match(body, /- `item\/new`\n- `item\/message\.phase\?`/);
  assert.doesNotMatch(body, /can't read/);
  assert.match(issue("9.9.9", [], ["effort"]).body, /^`scripts.*can't read[^]*- `effort`: `ReasoningEffort` in `codex-rs\/protocol\/src\/openai_models\.rs`/);
});

test("the list in the repository has every kind of type, and fields only of types it names", () => {
  const list = JSON.parse(readFileSync(new URL("../crates/kaeso-core/tests/coding_apps/types.json", import.meta.url), "utf8"));
  assert.match(list.codex, /^\d+\.\d+\.\d+$/);
  assert.deepEqual(Object.keys(list.types), Object.keys(SOURCES));
  for (const [name, types] of Object.entries(list.types)) assert.ok(types.length > 0, name);
  assert.ok(Object.keys(list.fields).length > 30);
  for (const type of Object.keys(list.fields)) {
    const [name, own] = type.split("/");
    assert.ok(list.types[name].includes(own), type);
  }
});

test("every list is read from the file and the type that hold it", () => {
  const enums = Object.values(SOURCES).filter((s) => s.enum);
  const sources = Object.fromEntries(
    Object.values(SOURCES)
      .flatMap((s) => [s.file, s.structs ?? s.file])
      .map((file) => [file, ""]),
  );
  for (const { file, enum: name } of enums) sources[file] += `pub enum ${name} {\n    Only { own_field: Option<String> },\n}\n`;
  for (const { file, struct } of Object.values(SOURCES)) if (struct) sources[file] += `pub struct ${struct} {\n    pub one: String,\n}\n`;
  for (const { file, events: name } of Object.values(SOURCES))
    if (name) sources[file] += `pub fn ${name}() {\n    match kind {\n        "only.event" => {}\n    }\n}\n`;
  const { types, fields: ofTypes, unread } = read(sources);
  assert.deepEqual(unread, {});
  assert.deepEqual(types.item, ["only"]);
  assert.deepEqual(types.metadata, ["one"]);
  assert.deepEqual(types.event, ["only.event"]);
  assert.deepEqual(ofTypes["shell/only"], ["own_field?"]);
  assert.equal(Object.keys(ofTypes).length, enums.length);
  const moved = read({ ...sources, [SOURCES.effort.file]: "" });
  assert.deepEqual(moved.unread, { effort: "enum ReasoningEffort is there 0 times" });
  assert.deepEqual(compare({ types, fields: ofTypes }, moved), { added: [], gone: [] });
});

test("the check runs on a schedule and by hand, and only its own job may open an issue", () => {
  const { on, permissions, jobs } = parse(readFileSync(new URL("../.github/workflows/codex-wire.yml", import.meta.url), "utf8"));
  assert.deepEqual(Object.keys(on).sort(), ["schedule", "workflow_dispatch"]);
  assert.deepEqual(permissions, {});
  assert.deepEqual(
    Object.values(jobs).map((job) => job.permissions),
    [{ contents: "read", issues: "write" }],
  );
});
