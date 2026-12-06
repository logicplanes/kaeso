import type { SearchEntry, SearchSection } from "~/markdown/ast";

export interface Hit {
  kind: "page" | "heading" | "text";
  path: string;
  id?: string;
  label: string;
  hint?: string;
  snippet: string;
  score: number;
  order: number;
}

export interface Results {
  terms: string[];
  pages: Hit[];
  headings: Hit[];
  text: Hit[];
}

const LATIN_WORD = /^[\p{Script=Latin}\p{N}_-]+$/u;
const LETTER = /[\p{L}\p{N}]/u;
const WIDE = /[\u2e80-\u9fff\uac00-\ud7af\uf900-\ufaff\ufe30-\ufe4f\uff00-\uffef]/u;
const PAGES = 6;
const HEADINGS = 8;
const TEXT = 10;
const PER_PAGE = 3;
const SNIPPET = 140;
const LEAD = 32;

// "limits" also finds "limit": a Latin word loses a plural s, so the shorter form matches both as part of a word.
function stem(word: string): string {
  if (!LATIN_WORD.test(word) || word.length < 4) return word;
  if (word.endsWith("ies")) return word.slice(0, -3);
  if (word.endsWith("s") && !/(ss|us|is)$/.test(word)) return word.slice(0, -1);
  return word;
}

export function terms(query: string): string[] {
  return [...new Set(query.toLowerCase().split(/\s+/).filter(Boolean).map(stem))];
}

// A Latin word matches at the start of a word ("limit" in "limits", not in "unlimited"); Chinese has no
// spaces between words, so it matches anywhere.
function at(hay: string, t: string): number {
  if (!LATIN_WORD.test(t)) return hay.indexOf(t);
  for (let i = hay.indexOf(t); i >= 0; i = hay.indexOf(t, i + 1)) if (i === 0 || !LETTER.test(hay[i - 1] ?? "")) return i;
  return -1;
}
const found = (hay: string, t: string) => at(hay, t) >= 0;

const holds = (text: string, ts: string[]) => {
  const hay = text.toLowerCase();
  return ts.every((t) => found(hay, t));
};

// One typo in a longer word: a letter changed, left out, added or two swapped.
function near(a: string, b: string): boolean {
  if (Math.abs(a.length - b.length) > 1) return false;
  let i = 0;
  while (i < a.length && i < b.length && a[i] === b[i]) i++;
  if (i === a.length && i === b.length) return true;
  const rest = (x: number, y: number) => a.slice(i + x) === b.slice(i + y);
  return rest(1, 1) || rest(1, 0) || rest(0, 1) || (a[i] === b[i + 1] && a[i + 1] === b[i] && rest(2, 2));
}

const words = (text: string) =>
  text
    .toLowerCase()
    .split(/[^\p{L}\p{N}_]+/u)
    .filter(Boolean);
const typo = (w: string, t: string) => t.length >= 5 && (near(w, t) || near(w.slice(0, t.length), t) || near(w.slice(0, t.length + 1), t));
const roughly = (text: string, ts: string[]) => {
  const ws = words(text);
  return ts.every((t) => ws.some((w) => (LATIN_WORD.test(t) ? w.startsWith(t) : w.includes(t)) || typo(w, t)));
};

// A line of the text around the first word searched, so the reader sees why it matched.
export function snippet(text: string, ts: string[], room = SNIPPET): string {
  const lower = text.toLowerCase();
  const hits = ts.map((t) => at(lower, t)).filter((i) => i >= 0);
  const first = hits.length ? Math.min(...hits) : -1;
  // A Chinese character is about twice as wide, so half as many of them lead up to the match.
  const lead = Math.floor(Math.min(LEAD, room / 4) / (WIDE.test(text[first] ?? "") ? 2 : 1));
  let start = first > lead ? first - lead : 0;
  if (start > 0) {
    const space = text.indexOf(" ", start);
    if (space >= 0 && space < first) start = space + 1;
  }
  const end = start + room;
  return `${start > 0 ? "…" : ""}${text.slice(start, end).trim()}${end < text.length ? "…" : ""}`;
}

function rank(entries: SearchEntry[], query: string, match: (text: string, ts: string[]) => boolean, fuzzy: boolean): Results {
  const ts = terms(query);
  const q = query.trim().toLowerCase();
  const pages: Hit[] = [];
  const headings: Hit[] = [];
  const text: Hit[] = [];
  entries.forEach((e, order) => {
    const title = e.title.toLowerCase();
    const named = match(e.title, ts);
    const described = !named && match(e.description, ts);
    // A title or heading that holds some of the words, whose text holds the rest, is found too, below full matches.
    const inTitle = ts.filter((t) => found(title, t)).length;
    const whole =
      !fuzzy &&
      inTitle > 0 &&
      !named &&
      !described &&
      holds([e.title, e.description, ...e.sections.map((x) => `${x.label} ${x.text} ${x.more}`)].join(" "), ts);
    if (named || described || whole) {
      const score = named ? 100 + (title === q ? 50 : 0) + (title.startsWith(ts[0] ?? "") ? 10 : 0) : described ? 40 : 30 + 10 * inTitle;
      pages.push({ kind: "page", path: e.path, label: e.title, ...(e.section ? { hint: e.section } : {}), snippet: e.description, score, order });
    }
    for (const s of e.sections) {
      const label = s.label.toLowerCase();
      const inLabel = ts.filter((t) => found(label, t)).length;
      if (s.label && match(s.label, ts)) {
        const score = 70 + (label === q ? 50 : 0) + (s.level === 2 ? 5 : 0) + (label.startsWith(ts[0] ?? "") ? 5 : 0);
        headings.push(sectionHit("heading", e, s, ts, score, order));
      } else if (!fuzzy && s.label && inLabel > 0 && holds(`${s.label} ${s.text} ${s.more}`, ts)) {
        headings.push(sectionHit("heading", e, s, ts, 40 + 5 * inLabel, order));
      } else if (!fuzzy && match(`${e.title} ${s.label} ${s.text} ${s.more}`, ts) && ts.some((t) => holds(`${s.text} ${s.more}`, [t]))) {
        if (!s.id && (named || described)) continue;
        const count = ts.reduce((n, t) => n + (found(s.text.toLowerCase(), t) ? s.text.toLowerCase().split(t).length - 1 : 0), 0);
        text.push(sectionHit("text", e, s, ts, 10 + Math.min(count, 10) + (holds(s.text, ts) ? 5 : 0), order));
      }
    }
  });
  const best = (a: Hit, b: Hit) => b.score - a.score || a.order - b.order;
  const capped = (hits: Hit[], max: number, taken = new Set<string>()) => {
    const per = new Map<string, number>();
    return hits
      .sort(best)
      .filter((h) => {
        const key = `${h.path}#${h.id ?? ""}`;
        const n = per.get(h.path) ?? 0;
        if (taken.has(key) || n >= PER_PAGE) return false;
        per.set(h.path, n + 1);
        taken.add(key);
        return true;
      })
      .slice(0, max);
  };
  const shown = new Set<string>();
  return { terms: ts, pages: capped(pages, PAGES, shown), headings: capped(headings, HEADINGS, shown), text: capped(text, TEXT, shown) };
}

function sectionHit(kind: "heading" | "text", e: SearchEntry, s: SearchSection, ts: string[], score: number, order: number): Hit {
  return {
    kind,
    path: e.path,
    ...(s.id ? { id: s.id } : {}),
    label: s.label || e.title,
    ...(s.id ? { hint: e.title } : e.section ? { hint: e.section } : {}),
    snippet: snippet(s.text || e.description, ts),
    score,
    order,
  };
}

// Pages whose title or description holds every word first, then headings, then sections whose text does; with
// nothing found, the same again allowing one typo in each longer word of titles and headings.
export function search(entries: SearchEntry[], query: string): Results {
  const exact = rank(entries, query, holds, false);
  if (exact.pages.length || exact.headings.length || exact.text.length) return exact;
  return rank(entries, query, roughly, true);
}
