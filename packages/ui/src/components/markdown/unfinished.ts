const FENCE = /^[ \t>]*(?:[-*+] +|\d{1,9}[.)] +)?(?:```|~~~)/gm;
// A last line of nothing but marks: a list's next item, a rule, a table's delimiter row, one or two of a fence's ticks.
// Each part begins with a character that the one before it can't take: a model's long run of spaces would freeze the page otherwise.
const BARE = /(?:^|\n)[ \t>]*(?:[-=*+_#|:][-=*+_#|: \t]*|`{1,2}|\d{1,9}[.)]?)$/;
const TABLE_HEAD = /(?:^|\n)[ \t]*\|[^\n]*$/;
const LINK = /!?\[([^[\]\n]*)(?:\](?:\([^()\n]*)?)?$/;
const EMPHASIS = /(?:^|[\s([{"'“„«>:—–-])(\*|__?|~~)(?=[^\s*_~])(?:(?!\1).)*$/;

function closed(line: string): string {
  const ticks = line.split("`");
  if (ticks.length % 2 === 0) {
    const code = ticks.pop();
    const before = ticks.join("`");
    if (!code) return closed(before);
    return `${before}\`${code}\`${before.split("**").length % 2 === 0 ? "**" : ""}`;
  }
  const text = line.replace(LINK, "$1").replace(/(?<![*_~])[*_~]+$/, "");
  const open = EMPHASIS.exec(text.replace(/\*\*/g, "  "))?.[1] ?? "";
  return `${text}${open}${text.split("**").length % 2 === 0 ? "**" : ""}`;
}

/**
 * A block of a text that is still being written, with its end as it will most likely read: a mark that has no partner yet is
 * closed, and a last line that is only marks waits for its first word. Otherwise `**` stands in the sentence until the words
 * are bold, a table begins as a line of bars, and a lone `-` makes a heading of the line over it.
 */
export function finishBlock(block: { type: string; raw: string }): string {
  const raw = block.raw.trimEnd();
  if (block.type === "code" || (raw.match(FENCE)?.length ?? 0) % 2 === 1) return block.raw;
  // A table's head and the row under it are already a table.
  if (block.type === "table" && raw.split("\n").length === 2) return block.raw;
  let text = raw.replace(BARE, "");
  if (block.type === "paragraph" || block.type === "heading") text = text.replace(TABLE_HEAD, "");
  if (text === raw) {
    const at = raw.lastIndexOf("\n") + 1;
    text = raw.slice(0, at) + closed(raw.slice(at));
  }
  return text === raw ? block.raw : text;
}
