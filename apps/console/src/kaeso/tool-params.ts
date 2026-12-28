import { t } from "~/i18n";

type Json = Record<string, unknown>;

export interface Param {
  name: string;
  /** Its type in words; empty where the schema doesn't say. */
  type: string;
  required: boolean;
  /** Its default as people would write it. */
  fallback: string | undefined;
  /** What the server says it means. */
  means: string | undefined;
  /** The only values it takes. */
  values: string[];
  /** The fields of an object, or of each entry of a list. */
  fields: Param[];
}

const isObject = (v: unknown): v is Json => typeof v === "object" && v !== null && !Array.isArray(v);
const text = (v: unknown): string | undefined => (typeof v === "string" && v.trim() ? v.trim() : undefined);

const DEPTH = 5;
// How much of a schema is read. A small one that points at itself many times would otherwise grow into millions of fields.
const BUDGET = 4_000;
let left = 0;

class TooMuch extends Error {}

function spend(n = 1): void {
  left -= n;
  if (left < 0) throw new TooMuch();
}

function written(value: unknown): string {
  if (typeof value === "string" && value !== "") return value;
  const json = JSON.stringify(value) as string | undefined;
  if (!json) return "";
  return json.length > 80 ? `${json.slice(0, 79)}…` : json;
}

/** Follows a reference inside the schema, and takes `null` out of a choice that is only there to say that the value can be left out. */
function resolved(schema: unknown, root: Json, hops = 0): Json {
  spend();
  if (!isObject(schema) || hops > DEPTH) return {};
  if (typeof schema.$ref === "string") {
    if (!schema.$ref.startsWith("#/")) return schema;
    let at: unknown = root;
    for (const part of schema.$ref.slice(2).split("/")) {
      const key = part.replace(/~1/g, "/").replace(/~0/g, "~");
      at = isObject(at) && Object.hasOwn(at, key) ? at[key] : undefined;
    }
    const { $ref: _, ...own } = schema;
    const target = resolved(at, root, hops + 1);
    spend(Object.keys(target).length);
    return { ...target, ...own };
  }
  if (Array.isArray(schema.allOf)) {
    const { allOf, ...own } = schema;
    const parts = [...(allOf as unknown[]).map((s) => resolved(s, root, hops + 1)), own];
    spend(parts.reduce((n, p) => n + Object.keys(p).length + (isObject(p.properties) ? Object.keys(p.properties).length : 0), 0));
    const properties = Object.assign({}, ...parts.map((p) => (isObject(p.properties) ? p.properties : {}))) as Json;
    const required = parts.flatMap((p) => (Array.isArray(p.required) ? (p.required as unknown[]) : []));
    return { ...(Object.assign({}, ...parts) as Json), ...(Object.keys(properties).length ? { properties, required } : {}) };
  }
  const choices = choicesOf(schema).filter((c) => !isObject(c) || c.type !== "null");
  if (choices.length === 1) {
    const { anyOf: _a, oneOf: _o, ...own } = schema;
    return { ...resolved(choices[0], root, hops + 1), ...own };
  }
  return schema;
}

function choicesOf(schema: Json): unknown[] {
  const choices = (Array.isArray(schema.anyOf) ? schema.anyOf : Array.isArray(schema.oneOf) ? schema.oneOf : []) as unknown[];
  spend(choices.length);
  return choices;
}

function word(type: unknown): string | undefined {
  switch (type) {
    case "string":
      return t("project.tools.type.text", "text");
    case "integer":
      return t("project.tools.type.integer", "whole number");
    case "number":
      return t("project.tools.type.number", "number");
    case "boolean":
      return t("project.tools.type.boolean", "yes or no");
    case "object":
      return t("project.tools.type.object", "object");
    default:
      return undefined;
  }
}

function typeWords(schema: Json, root: Json, depth: number): string {
  const type = schema.type ?? (isObject(schema.properties) ? "object" : "items" in schema ? "array" : undefined);
  const or = (words: (string | undefined)[]) => {
    const each = [...new Set(words.filter((w) => !!w))] as string[];
    return each.reduce((a, b) => (a ? t("project.tools.type.or", "{a} or {b}", { a, b }) : b), "");
  };
  if (type === "array") {
    const of = depth > 0 ? typeWords(resolved(schema.items, root), root, depth - 1) : "";
    return of ? t("project.tools.type.listOf", "list of {type}", { type: of }) : t("project.tools.type.list", "list");
  }
  if (Array.isArray(type)) return or((type as unknown[]).map((one) => (one === "array" ? t("project.tools.type.list", "list") : word(one))));
  const choices = choicesOf(schema);
  if (choices.length && type === undefined && depth > 0) return or(choices.map((c) => typeWords(resolved(c, root), root, depth - 1)));
  const known = word(type);
  if (known && typeof schema.format === "string") return t("project.tools.type.format", "{type}, {format}", { type: known, format: schema.format });
  return known ?? (valuesOf(schema).length ? t("project.tools.type.choice", "one of these") : "");
}

function valuesOf(schema: Json): string[] {
  if (Array.isArray(schema.enum)) return (schema.enum as unknown[]).filter((v) => v !== null).map(written);
  if ("const" in schema) return [written(schema.const)];
  const choices = choicesOf(schema);
  const each = choices.map((c) => (isObject(c) && "const" in c ? written(c.const) : undefined));
  return each.length > 0 && each.every((v) => v !== undefined) ? each : [];
}

function fieldsOf(schema: Json, root: Json, depth: number, meanings: Map<string, string>): Param[] {
  if (!isObject(schema.properties)) return [];
  const wanted = Array.isArray(schema.required) ? (schema.required as unknown[]) : [];
  const required = new Set(wanted);
  const rank = (name: string) => (required.has(name) ? wanted.indexOf(name) : wanted.length);
  const entries = Object.entries(schema.properties).sort(([a], [b]) => rank(a) - rank(b));
  return entries.map(([name, value]) => {
    spend();
    const own = resolved(value, root);
    const entry = own.type === "array" || "items" in own ? resolved(own.items, root) : own;
    const fallback = own.default === undefined || own.default === null ? undefined : written(own.default);
    return {
      name,
      type: typeWords(own, root, 3),
      required: required.has(name),
      fallback,
      means: text(own.description) ?? meanings.get(name) ?? text(own.title === undefined ? undefined : entry === own ? undefined : entry.description),
      values: valuesOf(entry),
      fields: depth > 0 ? fieldsOf(entry, root, depth - 1, new Map()) : [],
    };
  });
}

const LISTED = /(?:^|\s)(?:Args|Arguments|Parameters|Params)\s*:/;
const LISTED_END = /(?:^|\n)[ \t]*(?:Returns?|Raises|Yields|Examples?|Notes?|Usage)\s*:/i;

// No description means anything beyond this; without an end to it, one made for that keeps the page busy.
const READ = 50_000;
const NAMES = 300;

const escaped = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

// Where a line no deeper than the entry begins another one, for a name the schema doesn't have.
function nextEntry(text: string, depth: number): number | undefined {
  for (const line of text.matchAll(/\n([ \t]*)(?:[-*][ \t]+)?[\w.-]+(?:[ \t]{0,20}\([^)\n]{0,200}\))?:/g))
    if ((line[1] ?? "").length <= depth) return line.index;
  return undefined;
}

/** What the description says about each parameter under "Args:", for the names the schema has, exactly as written there. */
export function meaningsIn(description: string | null | undefined, names: string[]): Map<string, string> {
  const found = new Map<string, string>();
  const all = (description ?? "").slice(0, READ);
  const start = LISTED.exec(all);
  if (!start || names.length === 0 || names.length > NAMES) return found;
  let part = all.slice(start.index + start[0].length);
  const end = LISTED_END.exec(part);
  if (end) part = part.slice(0, end.index);
  // On lines of their own a name begins its line; in a description that is one line it stands after a space.
  const lines = part.trim().includes("\n");
  const longestFirst = [...names].sort((a, b) => b.length - a.length).map(escaped);
  const entry = new RegExp(
    `${lines ? "(?:^|\\n)[ \\t]*(?:[-*][ \\t]+)?" : "(?:^|\\s)"}\`?(${longestFirst.join("|")})\`?(?:[ \\t]{0,20}\\([^)\\n]{0,200}\\))?[ \\t]{0,20}:[ \\t]+`,
    "g",
  );
  const at = [...part.matchAll(entry)];
  at.forEach((m, i) => {
    const name = m[1] ?? "";
    const rest = part.slice(m.index + m[0].length, at[i + 1]?.index);
    const means = (lines ? rest.slice(0, nextEntry(rest, /^\n?([ \t]*)/.exec(m[0])?.[1]?.length ?? 0)) : rest).replace(/\s+/g, " ").trim();
    if (means && !found.has(name)) found.set(name, means);
  });
  return found;
}

// Kaeso stores a schema with its names sorted. The server's own order is still in its list of what is required, which comes first
// anyway, and in its description, when that names every field.
function inOrder(params: Param[], described: string[]): Param[] {
  if (params.length > 0 && params.every((p) => described.includes(p.name)))
    return [...params].sort((a, b) => described.indexOf(a.name) - described.indexOf(b.name));
  return params;
}

/**
 * What a tool takes, read from its input schema. A schema that is broken, empty, not a set of fields or too large to be read gives
 * none; its JSON is there to read.
 */
export function paramsOf(inputSchema: unknown, description?: string | null): Param[] {
  if (!isObject(inputSchema)) return [];
  for (const depth of [DEPTH, 1, 0]) {
    left = BUDGET;
    try {
      const root = resolved(inputSchema, inputSchema);
      const names = isObject(root.properties) ? Object.keys(root.properties) : [];
      const meanings = meaningsIn(description, names);
      return inOrder(fieldsOf(root, inputSchema, depth, meanings), [...meanings.keys()]);
    } catch (e) {
      if (!(e instanceof TooMuch)) return [];
    }
  }
  return [];
}

const isEmpty = (v: unknown): boolean => v === undefined || (typeof v === "object" && v !== null && Object.keys(v).length === 0);

/**
 * Whether the schema says that the tool is called without any values, and nothing else: whatever more stands in it, such as values
 * under names of one's own or words for the model, is for the reader to see.
 */
export const takesNothing = (inputSchema: unknown): boolean =>
  isObject(inputSchema) &&
  (inputSchema.type === undefined || inputSchema.type === "object") &&
  !Array.isArray(inputSchema.properties) &&
  isEmpty(inputSchema.properties) &&
  isEmpty(inputSchema.required) &&
  (inputSchema.additionalProperties === undefined || inputSchema.additionalProperties === false) &&
  (inputSchema.title === undefined || (typeof inputSchema.title === "string" && /^\w{0,80}$/.test(inputSchema.title))) &&
  Object.keys(inputSchema).every((k) => ["type", "properties", "required", "additionalProperties", "title", "$schema"].includes(k));
