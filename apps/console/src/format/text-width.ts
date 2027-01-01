// Inter's widest Latin run: 6.9px a character at 13px (apps/console/AGENTS.md), so 7.4px at the cells' 14px and 6.4px at the
// headers' 12px; CJK takes a full em.
const CELL = { latin: 7.4, wide: 14 };
const HEADER = { latin: 6.4, wide: 12 };
const CELL_PADDING = 24;
// Tabular figures all take the widest digit's advance, 9.1px at the cells' 14px: wider than the Latin average above.
const TABULAR_DIGIT = 9.1;
// DataTable keeps a sortable header's arrow (an xs icon, 14px) and its 4px gap in place while it's hidden, so the label
// doesn't move.
const SORT_ARROW = 18;

const isWide = (code: number) => (code >= 0x2e80 && code <= 0xa4cf) || (code >= 0xac00 && code <= 0xd7a3) || (code >= 0xff00 && code <= 0xffef);

// Always this estimate, never a canvas: a canvas measures with whichever font is loaded, so a column sized before the web
// font arrived changed width when the next render measured it with Inter, and every header beside it moved.
const isDigit = (code: number) => code >= 0x30 && code <= 0x39;

function measure(text: string, { latin, wide }: typeof CELL, digit = latin): number {
  let width = 0;
  for (const ch of text) {
    const code = ch.charCodeAt(0);
    width += isWide(code) ? wide : isDigit(code) ? digit : latin;
  }
  return width;
}

export const textWidth = (text: string): number => measure(text, CELL);

const onGrid = (width: number) => Math.ceil(width / 8) * 8;

export function cellWidth(texts: Iterable<string>, { min, max, tabular = false }: { min: number; max: number; tabular?: boolean }): number {
  let widest = 0;
  for (const text of texts) widest = Math.max(widest, tabular ? measure(text, CELL, TABULAR_DIGIT) : textWidth(text));
  return Math.min(max, Math.max(min, onGrid(widest + CELL_PADDING)));
}

export function headerWidth(header: string, min: number): number {
  return Math.max(min, onGrid(measure(header, HEADER) + SORT_ARROW + CELL_PADDING));
}

export function columnWidth(header: string, values: Iterable<string>, { min, max }: { min: number; max: number }): number {
  return Math.max(headerWidth(header, min), cellWidth(values, { min, max }));
}

// Where a dozen columns stand side by side an average is too coarse: it cuts "+3.8%" and leaves "Fehlerquote" air. These are
// Inter's own advances at medium weight, rounded up, tabular figures at 14px and headers at 12px.
const FIGURE_CHARS: Record<string, number> = { "%": 14, M: 13, m: 12, K: 10, ".": 4, ",": 4, " ": 4, "\u00a0": 4, i: 4 };
const HEADER_CHARS: Record<string, number> = { M: 10.5, m: 10.5, w: 10, W: 12, i: 4, l: 4, t: 4, ".": 4, " ": 4, r: 5, f: 5 };
const exactly = (text: string, chars: Record<string, number>, usual: (ch: string) => number, wide: number): number =>
  [...text].reduce((width, ch) => width + (isWide(ch.charCodeAt(0)) ? wide : (chars[ch] ?? usual(ch))), 0);

/** A column of figures in a table of many, exactly as wide as it needs: its sort arrow stands in the padding beside it. */
export function figureWidth(header: string, values: Iterable<string>, min: number): number {
  let widest = exactly(header, HEADER_CHARS, (ch) => (/\p{Lu}/u.test(ch) ? 9.3 : /\d/.test(ch) ? 8 : 7.2), HEADER.wide);
  for (const text of values)
    widest = Math.max(
      widest,
      exactly(text, FIGURE_CHARS, () => TABULAR_DIGIT, CELL.wide),
    );
  return Math.max(min, Math.ceil(widest + CELL_PADDING));
}
