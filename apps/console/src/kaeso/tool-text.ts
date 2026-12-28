import { t } from "~/i18n";
import { toolPrefix, valueOf } from "./mcp-servers";

interface Described {
  name: string;
  title?: string | null | undefined;
  description?: string | null | undefined;
}

// What follows such a word is written for the model that calls the tool: its parameters, its answer, when to use it.
const PART =
  /^[ \t]*(?:#+[ \t]*|\*\*)?(?:args|arguments|parameters|params|inputs?|returns?|raises|examples?|usage|notes?|best for|when to use)(?:\*\*)?[ \t]*:/im;
const PART_INLINE = /\s(?:Args|Arguments|Parameters|Params|Returns|Raises):\s/;
const SHORTENED = /(?:^|[\s("'])(?:e\.g|i\.e|etc|vs|cf|approx|incl|excl|max|min|no|nr|st|dr|mr|ms|z\.\s?b|d\.\s?h|bzw|ca|usw|\p{L}(?:\.\p{L})+)\.$/iu;

/** The first sentence of what the server says, word for word and as plain text; empty where it says nothing before its first list of parameters. */
export function firstSentence(description: string | null | undefined): string {
  let text = withUnseen(description ?? "").trim();
  for (const part of [PART, PART_INLINE]) {
    const at = text.search(part);
    if (at >= 0) text = text.slice(0, at);
  }
  text = (text.trim().split(/\n[ \t]*\n/)[0] ?? "").replace(/\s+/g, " ").trim();
  let open = 0;
  for (let i = 0; i < text.length; i++) {
    const c = text.charAt(i);
    if (c === "(" || c === "[") open++;
    else if (c === ")" || c === "]") open = Math.max(0, open - 1);
    else if ("。！？".includes(c)) return text.slice(0, i + 1);
    else if (
      ".!?".includes(c) &&
      open === 0 &&
      text.charAt(i + 1) === " " &&
      !/[\p{Ll}\d]/u.test(text.charAt(i + 2)) &&
      !(c === "." && SHORTENED.test(text.slice(Math.max(0, i - 8), i + 1)))
    )
      return text.slice(0, i + 1);
  }
  return text;
}

/** What a tool does, on one line: the server's own first sentence, else its title. A tool that has neither goes by its name alone. */
export function whatItDoes(tool: Described): string | undefined {
  return firstSentence(tool.description).replace(/(?<![.…])[.。]$/, "") || withUnseen(tool.title ?? "").trim() || undefined;
}

/** A name for clients, apart: the server's prefix, which every tool of it has, and the rest. A long name Kaeso had to cut keeps both. */
export function nameParts(exposed: string, handle: string): { prefix: string; name: string } {
  const prefix = toolPrefix(handle);
  return exposed.startsWith(prefix) && exposed.length > prefix.length ? { prefix, name: exposed.slice(prefix.length) } : { prefix: "", name: exposed };
}

export interface Claim {
  id: string;
  label: string;
  means: string;
  warns: boolean;
}

/** Everything a server claims about what a tool may do, each with what it means; what it doesn't say is said to be unsaid. */
export function claimsOf(annotations: unknown): Claim[] {
  const claims: Claim[] = [];
  const add = (id: string, label: string, means: string, warns = false) => claims.push({ id, label, means, warns });
  const reads = valueOf(annotations, "readOnlyHint");
  const destroys = valueOf(annotations, "destructiveHint");
  const repeats = valueOf(annotations, "idempotentHint");
  const outside = valueOf(annotations, "openWorldHint");
  if (destroys === true)
    add("destructive", t("project.tools.hint.destructive", "Destructive"), t("project.tools.claim.destructive", "It can delete or overwrite things."), true);
  if (reads === true) add("read_only", t("project.tools.hint.readOnly", "Read-only"), t("project.tools.claim.readOnly", "It only reads and changes nothing."));
  else if (destroys === false)
    add("additive", t("project.tools.hint.additive", "Only adds"), t("project.tools.claim.additive", "It can add things, but deletes and overwrites nothing."));
  else if (destroys !== true)
    add(
      "unsaid",
      reads === false ? t("project.tools.hint.writes", "Makes changes") : t("project.tools.hint.unsaid", "Not said"),
      reads === false
        ? t("project.tools.claim.writes", "It can change things; the server doesn't say whether it deletes any.")
        : t("project.tools.claim.unsaid", "The server doesn't say whether it changes or deletes anything."),
    );
  if (repeats === true)
    add("idempotent", t("project.tools.hint.idempotent", "Repeatable"), t("project.tools.claim.idempotent", "The same call twice does no more than once."));
  if (repeats === false && reads !== true)
    add("repeats", t("project.tools.hint.repeats", "Not repeatable"), t("project.tools.claim.repeats", "The same call twice does it twice."));
  if (outside === true)
    add("open_world", t("project.tools.hint.openWorld", "Open world"), t("project.tools.claim.openWorld", "It reaches beyond the server, such as to the web."));
  if (outside === false)
    add(
      "closed_world",
      t("project.tools.hint.closedWorld", "Closed world"),
      t("project.tools.claim.closedWorld", "It works only with what the server itself holds."),
    );
  return claims;
}

// Characters nobody sees, but a model reads: controls, marks that turn text around, and the tags that can spell out a whole hidden
// sentence. The two joiners stay, which some scripts and emoji need.
const UNSEEN = /[\p{Cc}\p{Cf}]/gu;
const JOINS = new Set(["\n", "\t", "\r", "\u00ad", "\u200c", "\u200d"]);

/** The same text with every invisible character written out, such as `[U+202E]`, so that nothing in it can hide. */
export const withUnseen = (text: string): string =>
  text.replace(UNSEEN, (c) => (JOINS.has(c) ? c : `[U+${(c.codePointAt(0) ?? 0).toString(16).toUpperCase().padStart(4, "0")}]`));

export const hasUnseen = (text: string): boolean => withUnseen(text) !== text;
