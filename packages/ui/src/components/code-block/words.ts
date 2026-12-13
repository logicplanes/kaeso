import type { CodeToken } from "./highlighter.js";

export type WordPart = Pick<CodeToken, "content" | "className">;

export function splitWords(tokens: readonly WordPart[]): (string | WordPart[])[] {
  const out: (string | WordPart[])[] = [];
  for (const token of tokens) {
    for (const part of token.content.split(/(\s+)/)) {
      if (!part) continue;
      const last = out[out.length - 1];
      if (/^\s/.test(part)) {
        if (typeof last === "string") out[out.length - 1] = last + part;
        else out.push(part);
      } else if (Array.isArray(last)) last.push({ content: part, className: token.className });
      else out.push([{ content: part, className: token.className }]);
    }
  }
  return joinContinuation(out);
}

// A line's closing backslash stays with the word before it, so a wrapped line never leaves the backslash on a line of its own.
function joinContinuation(words: (string | WordPart[])[]): (string | WordPart[])[] {
  const [before, space, last] = words.slice(-3);
  if (!Array.isArray(before) || typeof space !== "string" || !Array.isArray(last)) return words;
  if (last.length !== 1 || last[0]?.content !== "\\") return words;
  return [...words.slice(0, -3), [...before, { content: space, className: "" }, ...last]];
}

// Where a word too long for its line may break: after a run of separators, and between camel-case parts.
const SOFT_BREAK = /(?<=\S[./_:,({[@=&?-]+)(?=[^\s./_:,(){}[\]@=&?-])|(?<=[a-z\d])(?=[A-Z][a-z])/;
const LONG = 12;

export function softBreaks(content: string): string[] {
  return content.length > LONG ? content.split(SOFT_BREAK) : [content];
}
