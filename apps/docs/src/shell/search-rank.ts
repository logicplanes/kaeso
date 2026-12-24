import type { Locale } from "~/i18n/locales";
import type { SearchEntry, SearchSection } from "~/markdown/ast";
import { SEARCH_WORDS } from "./search-words";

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
// The pages for contributors name every format and field: someone who runs or calls Kaeso wants the guides first.
const CONTRIBUTORS = /(^|\/)development(\/|$)/;
const BEHIND = 65;
const FEW = 3;
const LITERAL = 12;
const CJK = /[\u2e80-\u9fff\uac00-\ud7af\uf900-\ufaff]/u;

// "limits" also finds "limit": a Latin word loses a plural s, so the shorter form matches both as part of a word.
function stem(word: string): string {
  if (!LATIN_WORD.test(word) || word.length < 4) return word;
  if (word.endsWith("ies")) return word.slice(0, -3);
  if (word.endsWith("s") && !/(ss|us|is)$/.test(word)) return word.slice(0, -1);
  return word;
}

// What a query asks for, each word once; the words that only make it a question are left out while others remain. At its
// start, "kaeso" may be the command ("kaeso limit").
export function terms(query: string, locale: Locale = "en"): string[] {
  const { empty } = SEARCH_WORDS[locale];
  const typed = query
    .toLowerCase()
    .replace(/[?？!！。，]/g, " ")
    .split(/\s+/)
    .filter(Boolean);
  const asked = typed.filter((w, i) => !empty.has(w) || (w === "kaeso" && i === 0));
  return [...new Set((asked.length ? asked : typed).map(stem))];
}

// Chinese sets no spaces, so there the empty words are cut out of a phrase, once the phrase itself has found too little:
// "应用的密钥" is a heading as it stands.
function bare(word: string, locale: Locale): string {
  if (!CJK.test(word)) return word;
  const left = [...SEARCH_WORDS[locale].empty].filter((e) => CJK.test(e)).reduce((text, e) => text.replaceAll(e, ""), word);
  return left || word;
}

// The words the pages use for one a reader typed: "uninstall" also finds "Remove Kaeso". A key that ends in * stands for
// every word that starts with it.
function others(t: string, locale: Locale): string[] {
  return Object.entries(SEARCH_WORDS[locale].also).flatMap(([typed, words]) => {
    if (CJK.test(typed)) return t.includes(typed) ? words.map((w) => t.replace(typed, w)) : [];
    return (typed.endsWith("*") ? t.startsWith(typed.slice(0, -1)) : t === stem(typed)) ? [...words] : [];
  });
}

// A Latin word matches at the start of a word ("limit" in "limits", not in "unlimited"); Chinese has no
// spaces between words, so it matches anywhere.
function at(hay: string, t: string): number {
  if (!LATIN_WORD.test(t)) return hay.indexOf(t);
  for (let i = hay.indexOf(t); i >= 0; i = hay.indexOf(t, i + 1)) if (i === 0 || !LETTER.test(hay[i - 1] ?? "")) return i;
  return -1;
}
interface Term {
  word: string;
  also: string[];
}
const found = (hay: string, t: Term) => at(hay, t.word) >= 0 || t.also.some((w) => at(hay, w) >= 0);
const holds = (text: string, ts: Term[]) => {
  const hay = text.toLowerCase();
  return ts.every((t) => found(hay, t));
};
const asTyped = (text: string, ts: Term[]) =>
  holds(
    text,
    ts.map((t) => ({ ...t, also: [] })),
  );
const spelled = (ts: Term[]) => ts.flatMap((t) => [t.word, ...t.also]);
const everything = (e: SearchEntry) => [e.title, e.description, ...e.sections.map((x) => `${x.label} ${x.text} ${x.more}`)].join(" ");
const behind = (e: SearchEntry) => (CONTRIBUTORS.test(e.path) ? BEHIND : 0);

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
const roughly = (text: string, ts: Term[]) => {
  const ws = words(text);
  return ts.every(({ word: t }) => ws.some((w) => (LATIN_WORD.test(t) ? w.startsWith(t) : w.includes(t)) || typo(w, t)));
};

// A line of the text around the first word searched, so the reader sees why it matched.
export function snippet(text: string, ts: readonly string[], room = SNIPPET): string {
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

interface Found {
  pages: Hit[];
  headings: Hit[];
  text: Hit[];
}

function pageHit(e: SearchEntry, score: number, order: number): Hit {
  return { kind: "page", path: e.path, label: e.title, ...(e.section ? { hint: e.section } : {}), snippet: e.description, score, order };
}

function rank(entries: SearchEntry[], query: string, ts: Term[], match: (text: string, ts: Term[]) => boolean, fuzzy: boolean): Found {
  const q = query.trim().toLowerCase();
  const alone = ts.length === 1 ? spelled(ts) : [];
  const same = (name: string) => name === q || alone.includes(stem(name));
  const starts = (name: string) => name.startsWith(ts[0]?.word ?? "");
  const pages: Hit[] = [];
  const headings: Hit[] = [];
  const text: Hit[] = [];
  entries.forEach((e, order) => {
    const title = e.title.toLowerCase();
    const named = match(e.title, ts);
    const described = !named && match(e.description, ts);
    // A title or heading that holds some of the words, whose text holds the rest, is found too, below full matches.
    const inTitle = ts.filter((t) => found(title, t)).length;
    const whole = !fuzzy && inTitle > 0 && !named && !described && holds(everything(e), ts);
    const less = (label: string) => behind(e) + (fuzzy || asTyped(label, ts) ? 0 : LITERAL);
    if (named) pages.push(pageHit(e, 100 + (same(title) ? 50 : 0) + (starts(title) ? 10 : 0) - less(title), order));
    else if (described) pages.push(pageHit(e, 40 - less(e.description), order));
    else if (whole) pages.push(pageHit(e, 30 + 10 * inTitle - behind(e), order));
    for (const s of e.sections) {
      const label = s.label.toLowerCase();
      const inLabel = ts.filter((t) => found(label, t)).length;
      if (s.label && match(s.label, ts)) {
        const score = 70 + (same(label) ? 50 : 0) + (s.level === 2 ? 5 : 0) + (starts(label) ? 5 : 0) - less(label);
        headings.push(sectionHit("heading", e, s, ts, score, order));
      } else if (!fuzzy && s.label && inLabel > 0 && holds(`${s.label} ${s.text} ${s.more}`, ts)) {
        headings.push(sectionHit("heading", e, s, ts, 40 + 5 * inLabel - behind(e), order));
      } else if (!fuzzy && match(`${e.title} ${s.label} ${s.text} ${s.more}`, ts) && ts.some((t) => holds(`${s.text} ${s.more}`, [t]))) {
        if (!s.id && (named || described)) continue;
        const count = ts.reduce((n, t) => n + (found(s.text.toLowerCase(), t) ? s.text.toLowerCase().split(t.word).length - 1 : 0), 0);
        text.push(sectionHit("text", e, s, ts, 10 + Math.min(count, 10) + (holds(s.text, ts) ? 5 : 0) - behind(e), order));
      }
    }
  });
  return { pages, headings, text };
}

// Chinese has no spaces between words: a phrase nothing holds is looked for in pairs of characters.
const pairs = (t: Term): Term[] =>
  CJK.test(t.word) && t.word.length > 2 ? Array.from({ length: t.word.length - 1 }, (_, i) => ({ word: t.word.slice(i, i + 2), also: [] })) : [t];

const texts = new WeakMap<SearchEntry[], string[]>();
function lowered(entries: SearchEntry[]): string[] {
  let hays = texts.get(entries);
  if (!hays) texts.set(entries, (hays = entries.map((e) => everything(e).toLowerCase())));
  return hays;
}

// When no page holds every word, the ones that hold the most, a rare word counting for more than a common one.
function closest(entries: SearchEntry[], asked: Term[]): Found {
  const ts = asked.flatMap(pairs);
  const pages: Hit[] = [];
  const headings: Hit[] = [];
  if (ts.length < 2) return { pages, headings, text: [] };
  const hays = lowered(entries);
  const weights = ts.map((t) => {
    const n = hays.filter((hay) => found(hay, t)).length;
    return n > 0 ? Math.log(1 + entries.length / n) : 0;
  });
  const sum = (worth: (t: Term) => number) => ts.reduce((n, t, i) => n + (weights[i] ?? 0) * worth(t), 0);
  entries.forEach((e, order) => {
    const title = e.title.toLowerCase();
    const description = e.description.toLowerCase();
    const least = behind(e) ? 0.5 : 1;
    const score = sum((t) => (found(title, t) ? 3 : found(description, t) ? 1 : 0)) * least;
    if (score > 0) pages.push(pageHit(e, score, order));
    for (const s of e.sections) {
      const label = s.label.toLowerCase();
      const body = `${s.text} ${s.more}`.toLowerCase();
      if (!s.label || !ts.some((t) => found(label, t))) continue;
      headings.push(sectionHit("heading", e, s, ts, sum((t) => (found(label, t) ? 3 : found(body, t) || found(title, t) ? 1 : 0)) * least, order));
    }
  });
  const best = Math.max(0, ...pages.map((h) => h.score), ...headings.map((h) => h.score));
  const near = (h: Hit) => h.score >= best * 0.6;
  return { pages: pages.filter(near), headings: headings.filter(near), text: [] };
}

function shown(rounds: Found[], ts: Term[]): Results {
  const best = (a: Hit, b: Hit) => b.score - a.score || a.order - b.order;
  const taken = new Set<string>();
  const capped = (kind: "pages" | "headings" | "text", max: number) => {
    const per = new Map<string, number>();
    return rounds
      .flatMap((r) => r[kind].sort(best))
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
  return { terms: spelled(ts), pages: capped("pages", PAGES), headings: capped("headings", HEADINGS), text: capped("text", TEXT) };
}

function sectionHit(kind: "heading" | "text", e: SearchEntry, s: SearchSection, ts: Term[], score: number, order: number): Hit {
  return {
    kind,
    path: e.path,
    ...(s.id ? { id: s.id } : {}),
    label: s.label || e.title,
    ...(s.id ? { hint: e.title } : e.section ? { hint: e.section } : {}),
    snippet: snippet(s.text || e.description, spelled(ts)),
    score,
    order,
  };
}

// Pages whose title or description holds every word first, then headings, then sections whose text does; with
// nothing found, the same again allowing one typo in each longer word of titles and headings. When that leaves the
// reader with next to nothing, the pages and headings closest to what was asked follow.
export function search(entries: SearchEntry[], query: string, locale: Locale = "en"): Results {
  const known = (words: string[]) => words.map((word): Term => ({ word, also: others(word, locale) }));
  const guides = (rounds: Found[]) => rounds.flatMap((r) => [...r.pages, ...r.headings, ...r.text]).filter((h) => !CONTRIBUTORS.test(h.path)).length;
  const words = terms(query, locale);
  const ts = known(words);
  const exact = rank(entries, query, ts, holds, false);
  const rounds = [exact.pages.length || exact.headings.length || exact.text.length ? exact : rank(entries, query, ts, roughly, true)];
  if (guides(rounds) >= FEW) return shown(rounds, ts);
  const shorter = [...new Set(words.map((w) => bare(w, locale)))];
  if (shorter.join(" ") === words.join(" ")) return shown([...rounds, closest(entries, ts)], ts);
  const cut = known(shorter);
  rounds.push(rank(entries, shorter.join(" "), cut, holds, false));
  return shown(guides(rounds) < FEW ? [...rounds, closest(entries, cut)] : rounds, [...ts, ...cut]);
}
