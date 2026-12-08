import type { Block, Inline, TocEntry } from "./ast";

export function plainText(xs: Inline[]): string {
  return xs.map((x) => (x.t === "text" || x.t === "code" ? x.v : x.t === "img" ? x.alt : x.t === "br" ? " " : "c" in x ? plainText(x.c) : "")).join("");
}

// On this page: the page's own ## and ### headings, not those inside a list or a quote, a step with its number.
export function tocOf(blocks: Block[]): TocEntry[] {
  return blocks.flatMap((b) =>
    b.t === "heading" && (b.level === 2 || b.level === 3)
      ? [{ id: b.id, label: `${b.step ? `${b.step}. ` : ""}${plainText(b.c).trim()}`, depth: b.level === 2 ? (0 as const) : (1 as const) }]
      : [],
  );
}
