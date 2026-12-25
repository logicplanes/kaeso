import type { Locale } from "~/i18n/locales";
import type { SearchEntry, SearchSection } from "~/markdown/ast";
import { SEARCH_WORDS, type SearchWords } from "./search-words";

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
  // What only comes close: another word for the one typed, or some of the words.
  related: Hit[];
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
const RELATED = 6;
// The pages for contributors name every format and field: someone who runs or calls Kaeso wants the guides first.
const CONTRIBUTORS = /(^|\/)development(\/|$)/;
const FEW = 3;
const LITERAL = 12;
const CJK = /[\u2e80-\u9fff\uac00-\ud7af\uf900-\ufaff]/u;
const RUNS = /[\u2e80-\u9fff\uac00-\ud7af\uf900-\ufaff]+|[^\u2e80-\u9fff\uac00-\ud7af\uf900-\ufaff]+/gu;

const plain = (text: string) =>
  text
    .toLowerCase()
    .replace(/[?？!！。，]/g, " ")
    .replace(/\s+/g, " ")
    .trim();

// "limits" also finds "limit": a Latin word loses a plural s, so the shorter form matches both as part of a word.
function stem(word: string): string {
  if (!LATIN_WORD.test(word) || word.length < 4) return word;
  if (word.endsWith("ies")) return word.slice(0, -3);
  if (word.endsWith("s") && !/(ss|us|is)$/.test(word)) return word.slice(0, -1);
  return word;
}

// What a query asks for, each word once; the words that only make it a question are left out while others remain. At its
// start, "kaeso" may be the command ("kaeso limit"). A Latin word written against Chinese ("Helm部署") is a word of its own.
export function terms(query: string, locale: Locale = "en"): string[] {
  const { empty } = SEARCH_WORDS[locale];
  const typed = plain(query).split(" ").filter(Boolean);
  const asked = typed.flatMap((w, i) => (w === "kaeso" && i === 0 ? [w] : (w.match(RUNS) ?? []).filter((run) => !empty.has(run))));
  return [...new Set((asked.length ? asked : typed.flatMap((w) => w.match(RUNS) ?? [])).map(stem))];
}

// Chinese sets no spaces, so there the empty words are cut out of a phrase, once the phrase itself has found too little:
// "应用的密钥" is a heading as it stands.
function bare(word: string, locale: Locale): string {
  if (!CJK.test(word)) return word;
  const left = [...SEARCH_WORDS[locale].empty].filter((e) => CJK.test(e)).reduce((text, e) => text.replaceAll(e, ""), word);
  return left || word;
}

// What else the pages call a word a reader typed. A key that ends in * stands for every word that starts with it; the words
// themselves are matched whole ("change", not "changelog").
function others(t: string, words: SearchWords["same"]): string[] {
  return Object.entries(words).flatMap(([typed, said]) => {
    if (CJK.test(typed)) return t.includes(typed) ? said.map((w) => t.replace(typed, w)) : [];
    return (typed.endsWith("*") ? t.startsWith(typed.slice(0, -1)) : t === stem(typed)) ? [...said] : [];
  });
}

// A Latin word matches at the start of a word ("limit" in "limits", not in "unlimited"); Chinese has no
// spaces between words, so it matches anywhere.
function at(hay: string, t: string): number {
  if (!LATIN_WORD.test(t)) return hay.indexOf(t);
  for (let i = hay.indexOf(t); i >= 0; i = hay.indexOf(t, i + 1)) if (i === 0 || !LETTER.test(hay[i - 1] ?? "")) return i;
  return -1;
}
function whole(hay: string, w: string): number {
  if (CJK.test(w)) return hay.indexOf(w);
  for (let i = hay.indexOf(w); i >= 0; i = hay.indexOf(w, i + 1)) {
    const end = i + w.length;
    const after = hay[end] === "s" ? hay[end + 1] : hay[end];
    if (!LETTER.test(hay[i - 1] ?? "") && !LETTER.test(after ?? "")) return i;
  }
  return -1;
}
interface Term {
  word: string;
  same: string[];
  near: string[];
}
const typedIn = (hay: string, t: Term) => at(hay, t.word) >= 0;
const named = (hay: string, t: Term) => typedIn(hay, t) || t.same.some((w) => whole(hay, w) >= 0);
const found = (hay: string, t: Term) => named(hay, t) || t.near.some((w) => whole(hay, w) >= 0);
type Match = (text: string, ts: Term[]) => boolean;
const holds: Match = (text, ts) => {
  const hay = text.toLowerCase();
  return ts.every((t) => found(hay, t));
};
// Every word, one of them at least by its own name: "Change your password" for "reset password", not for "reset" alone.
const anchored: Match = (text, ts) => holds(text, ts) && ts.some((t) => named(text.toLowerCase(), t));
const asTyped: Match = (text, ts) => {
  const hay = text.toLowerCase();
  return ts.every((t) => typedIn(hay, t));
};
const spelled = (ts: Term[]) => ts.flatMap((t) => [t.word, ...t.same, ...t.near]);
const everything = (e: SearchEntry) => [e.title, e.description, ...e.sections.map((x) => `${x.label} ${x.text} ${x.more}`)].join(" ");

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
const roughly: Match = (text, ts) => {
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

const texts = new WeakMap<SearchEntry[], string[]>();
function lowered(entries: SearchEntry[]): string[] {
  let hays = texts.get(entries);
  if (!hays) texts.set(entries, (hays = entries.map((e) => everything(e).toLowerCase())));
  return hays;
}

type How = "typed" | "meant" | "rough";

// "typed": only pages that hold every word as it was typed, wherever; what else a word is called then only says which of
// them is about it. "meant": every page that holds the words or what else they are called. "rough": with a typo.
function rank(entries: SearchEntry[], query: string, ts: Term[], how: How): Found {
  const q = plain(query);
  const match = { typed: anchored, meant: holds, rough: roughly }[how];
  const part = how === "typed" ? named : found;
  const alone = ts.length === 1 ? spelled(ts) : [];
  const close = (name: string) => {
    const label = plain(name);
    if (label === q) return 100;
    return (alone.includes(stem(label)) ? 50 : 0) + (q.includes(" ") && label.includes(q) ? 20 : 0);
  };
  const starts = (name: string) => name.startsWith(ts[0]?.word ?? "");
  const less = (label: string) => (how === "rough" || asTyped(label, ts) ? 0 : LITERAL);
  const hays = lowered(entries);
  const pages: Hit[] = [];
  const headings: Hit[] = [];
  const text: Hit[] = [];
  entries.forEach((e, order) => {
    const hay = hays[order] ?? "";
    if (how === "typed" && !ts.every((t) => typedIn(hay, t))) return;
    const title = e.title.toLowerCase();
    const titled = match(e.title, ts);
    const described = !titled && match(e.description, ts);
    // A title or heading that holds some of the words, whose text holds the rest, is found too, below full matches.
    const inTitle = ts.filter((t) => part(title, t)).length;
    const apart = how !== "rough" && inTitle > 0 && !titled && !described && ts.every((t) => found(hay, t));
    if (titled) pages.push(pageHit(e, 100 + close(title) + (starts(title) ? 10 : 0) - less(title), order));
    else if (described) pages.push(pageHit(e, 40 - less(e.description), order));
    else if (apart) pages.push(pageHit(e, 30 + 10 * inTitle, order));
    for (const s of e.sections) {
      const label = s.label.toLowerCase();
      const inLabel = ts.filter((t) => part(label, t)).length;
      const all = `${s.label} ${s.text} ${s.more}`;
      if (s.label && match(s.label, ts)) {
        const score = 70 + close(label) + (s.level === 2 ? 5 : 0) + (starts(label) ? 5 : 0) - less(label);
        headings.push(sectionHit("heading", e, s, ts, score, order));
      } else if (how !== "rough" && s.label && inLabel > 0 && holds(all, ts)) {
        headings.push(sectionHit("heading", e, s, ts, 40 + 5 * inLabel, order));
      } else if (how !== "rough" && (how === "typed" ? asTyped : holds)(`${e.title} ${all}`, ts) && ts.some((t) => holds(`${s.text} ${s.more}`, [t]))) {
        if (!s.id && (titled || described)) continue;
        const body = s.text.toLowerCase();
        const count = ts.reduce((n, t) => n + (found(body, t) ? body.split(t.word).length - 1 : 0), 0);
        text.push(sectionHit("text", e, s, ts, 10 + Math.min(count, 10) + (holds(s.text, ts) ? 5 : 0), order));
      }
    }
  });
  return { pages, headings, text };
}

// Chinese has no spaces between words: a phrase nothing holds is looked for in pairs of characters.
const pairs = (t: Term): Term[] =>
  CJK.test(t.word) && t.word.length > 2 ? Array.from({ length: t.word.length - 1 }, (_, i) => ({ word: t.word.slice(i, i + 2), same: [], near: [] })) : [t];

// When no page holds every word, the ones that hold the most, a rare word counting for more than a common one. What was
// asked in Latin and in Chinese letters needs both: "Helm" and one pair of "部署方式".
function closest(entries: SearchEntry[], asked: Term[]): Found {
  const ts = asked.flatMap(pairs);
  const pages: Hit[] = [];
  const headings: Hit[] = [];
  if (ts.length < 2) return { pages, headings, text: [] };
  const wide = ts.filter((t) => CJK.test(t.word));
  const latin = wide.length ? ts.filter((t) => !CJK.test(t.word)) : [];
  const both = (hay: string) => !latin.length || (latin.every((t) => found(hay, t)) && wide.some((t) => found(hay, t)));
  const hays = lowered(entries);
  const weights = ts.map((t) => {
    const n = hays.filter((hay) => found(hay, t)).length;
    return n > 0 ? Math.log(1 + entries.length / n) : 0;
  });
  const sum = (worth: (t: Term) => number) => ts.reduce((n, t, i) => n + (weights[i] ?? 0) * worth(t), 0);
  entries.forEach((e, order) => {
    if (!both(hays[order] ?? "")) return;
    const title = e.title.toLowerCase();
    const description = e.description.toLowerCase();
    const score = sum((t) => (found(title, t) ? 3 : found(description, t) ? 1 : 0));
    if (score > 0) pages.push(pageHit(e, score, order));
    for (const s of e.sections) {
      const label = s.label.toLowerCase();
      const body = `${s.text} ${s.more}`.toLowerCase();
      if (!s.label || !ts.some((t) => found(label, t)) || !both(`${title} ${label} ${body}`)) continue;
      headings.push(
        sectionHit(
          "heading",
          e,
          s,
          ts,
          sum((t) => (found(label, t) ? 3 : found(body, t) || found(title, t) ? 1 : 0)),
          order,
        ),
      );
    }
  });
  const best = Math.max(0, ...pages.map((h) => h.score), ...headings.map((h) => h.score));
  const near = (h: Hit) => h.score >= best * 0.6;
  return { pages: pages.filter(near), headings: headings.filter(near), text: [] };
}

const empty = (r: Found) => !r.pages.length && !r.headings.length && !r.text.length;
const best = (a: Hit, b: Hit) => b.score - a.score || a.order - b.order;
const guide = (h: Hit) => !CONTRIBUTORS.test(h.path);

// In every group the guides come first, each hit once and no page more than three times.
function shown(rounds: Found[], related: Found[], ts: Term[]): Results {
  const taken = new Set<string>();
  const group = (hits: Hit[], max: number) => {
    const per = new Map<string, number>();
    return [...hits.filter(guide), ...hits.filter((h) => !guide(h))]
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
  const of = (kind: keyof Found) => rounds.flatMap((r) => r[kind].sort(best));
  const pages = group(of("pages"), PAGES);
  const headings = group(of("headings"), HEADINGS);
  const text = group(of("text"), TEXT);
  const rest = related.flatMap((r) => [...r.pages.sort(best), ...r.headings.sort(best)]);
  return { terms: spelled(ts), pages, headings, text, related: group(rest, RELATED) };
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

// First what holds the words as they were typed: pages by title or description, then headings, then sections by their
// text. Only when nothing does, the words the pages use instead, then the same allowing one typo in each longer word of
// titles and headings, then what comes closest. When little was found, those stand apart, after everything else.
export function search(entries: SearchEntry[], query: string, locale: Locale = "en"): Results {
  const { same, near } = SEARCH_WORDS[locale];
  // In a Chinese phrase only a part is said differently, so the rest of it is there as it was typed.
  const alone = (word: string) => !CJK.test(word) || word in near;
  const known = (words: string[]) =>
    words.map((word): Term => {
      const close = others(word, near);
      return alone(word) ? { word, same: others(word, same), near: close } : { word, same: [...others(word, same), ...close], near: [] };
    });
  const words = terms(query, locale);
  const shorter = [...new Set(words.map((w) => bare(w, locale)))];
  const asked = shorter.join(" ") === words.join(" ") ? [known(words)] : [known(words), known(shorter)];
  const ts = asked.flat();
  const last = asked[asked.length - 1] ?? [];
  const few = (rounds: Found[]) => rounds.flatMap((r) => [...r.pages, ...r.headings, ...r.text]).filter(guide).length < FEW;
  const run = (how: How) => {
    const rounds: Found[] = [];
    for (const t of asked) if (few(rounds)) rounds.push(rank(entries, query, t, how));
    return rounds;
  };
  const typed = run("typed");
  const meant = run("meant");
  // What says it in another word in its name is told whatever was found: the page "安装" for "Docker部署", the heading
  // "更改密码" for "重置密码".
  const about = meant.map((r) => ({
    pages: r.pages.filter((h) => ts.some((t) => found(h.label.toLowerCase(), t))),
    headings: r.headings.filter((h) => asked.some((t) => anchored(h.label, t))),
    text: [],
  }));
  if (!few(typed)) return shown(typed, about, ts);
  if (!typed.every(empty)) return shown(typed, [...meant, closest(entries, last)], ts);
  if (!few(meant)) return shown(meant, [], ts);
  const rough = meant.every(empty) ? [rank(entries, query, asked[0] ?? [], "rough")] : meant;
  const rest = closest(entries, last);
  return rough.every(empty) ? shown([rest], [], ts) : shown(rough, [rest], ts);
}
