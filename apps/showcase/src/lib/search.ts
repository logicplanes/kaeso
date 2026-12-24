export interface SearchEntry {
  parts: string[];
  props: string[];
  description: string;
  examples: { title: string; description?: string; text: string }[];
}

export type SearchIndex = Record<string, SearchEntry>;

export interface MatchLabels {
  part: string;
  prop: string;
  description: string;
  example: string;
  named: (label: string, name: string) => string;
}

type Translate = (english: string) => string;

// Below this length a word is still being typed: naming a reason for it would change most results' hints on every key.
const REASON_MIN = 3;

const exampleTexts = (e: SearchEntry["examples"][number], t: Translate) => [
  e.title,
  t(e.title),
  e.text,
  ...(e.description ? [e.description, t(e.description)] : []),
];

export function searchKeywords(entry: SearchEntry, t: Translate): string[] {
  return [...entry.parts, ...entry.props, entry.description, t(entry.description), ...entry.examples.flatMap((e) => exampleTexts(e, t))];
}

export function matchReason(label: string, entry: SearchEntry, query: string, t: Translate, labels: MatchLabels): string | null {
  const name = label.toLowerCase();
  const words = query
    .toLowerCase()
    .split(/\s+/)
    .filter((w) => w.length >= REASON_MIN && !name.includes(w));
  if (!words.length) return null;
  const candidates: [reason: string, texts: string[]][] = [
    ...entry.parts.map((p): [string, string[]] => [labels.named(labels.part, p), [p]]),
    ...entry.props.map((p): [string, string[]] => [labels.named(labels.prop, p), [p]]),
    [labels.description, [entry.description, t(entry.description)]],
    ...entry.examples.map((e): [string, string[]] => [labels.named(labels.example, t(e.title)), exampleTexts(e, t)]),
  ];
  let best: string | null = null;
  let most = 0;
  for (const [reason, texts] of candidates) {
    const hay = texts.join(" ").toLowerCase();
    // A name that is exactly a query word (the prop pressed for "pressed") beats one that only contains it (onPressedChange).
    const held = words.filter((w) => hay.includes(w)).length + (texts.some((x) => words.includes(x.toLowerCase())) ? 0.5 : 0);
    if (held > most) {
      best = reason;
      most = held;
    }
  }
  return best;
}

const joined = (text: string) => text.toLowerCase().replace(/[\s.-]+/g, "");

/**
 * How near a page is to a query, nearest first: its name, then what others call it, its parts, its props, its
 * description, and last a word somewhere in its examples.
 */
export function nearness(label: string, entry: SearchEntry | undefined, also: string[], query: string, t: Translate): number {
  const q = joined(query);
  if (!q) return 0;
  const starts = (names: string[]) => names.some((n) => joined(n).startsWith(q));
  const name = joined(label);
  if (name === q) return 0;
  if (also.some((n) => joined(n) === q)) return 1;
  if (name.startsWith(q)) return 2;
  if (starts(label.split(/(?=[A-Z][a-z])/).slice(1))) return 3;
  if (name.includes(q)) return 4;
  if (also.some((n) => starts([n, ...n.split(/[\s-]+/)]))) return 5;
  if (!entry) return 9;
  if (starts(entry.parts.flatMap((p) => [p, ...p.split(".")]))) return 6;
  if (starts(entry.props)) return 7;
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const said = `${entry.description} ${t(entry.description)}`.toLowerCase();
  return words.every((w) => said.includes(w)) ? 8 : 9;
}
