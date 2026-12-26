export interface Findable {
  label: string;
  hint?: string | undefined;
  keywords?: readonly string[] | undefined;
}

/** From where to where a word stands in the label. */
export type Mark = readonly [start: number, end: number];

interface Field {
  text: string;
  /** Where each word of the text starts. */
  starts: number[];
  /** The first letter of each word: `rl` for Request logs. */
  initials: string;
  /** The text without what parts its words, and each letter's place in it: `gpt5` finds GPT-5. */
  compact: string;
  places: number[];
  /** Which letters it has, one bit each. */
  letters: number;
}
interface Prepared {
  label: Field;
  others: { field: Field; weight: number }[];
  /** The last search it didn't fit: whatever is typed after that doesn't fit it either. */
  missed?: string | undefined;
}

const LETTER = /[\p{L}\p{N}]/u;
// Chinese writes no spaces, so a word may start at any of its characters.
const UNSPACED = /[\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}]/u;
const PLAIN = /^[\0-\x7f]*$/;

// What an accent leaves behind a letter. A Korean syllable parts into letters instead, and has to stay whole.
const ACCENTED = /^.\p{M}+$/u;

/** One letter for each of the text's, small and without accents, so a place in the one is a place in the other. */
function fold(text: string): string {
  if (PLAIN.test(text)) return text.toLowerCase();
  let out = "";
  for (let i = 0; i < text.length; i++) {
    const char = text[i]!;
    const parts = char.normalize("NFD");
    out += char === "ß" ? "s" : (ACCENTED.test(parts) ? parts[0]! : char).toLowerCase()[0]!;
  }
  return out;
}

function lettersOf(text: string): number {
  let bits = 0;
  for (let i = 0; i < text.length; i++) bits |= 1 << (text.charCodeAt(i) & 31);
  return bits;
}
function count(bits: number): number {
  let n = 0;
  for (let left = bits; left; left &= left - 1) n += 1;
  return n;
}

function fieldOf(source: string): Field {
  const text = fold(source);
  const starts: number[] = [];
  const places: number[] = [];
  let initials = "";
  let compact = "";
  let inWord = false;
  for (let i = 0; i < text.length; i++) {
    const char = text[i]!;
    const letter = (char >= "a" && char <= "z") || (char >= "0" && char <= "9") || (char > "\x7f" && LETTER.test(char));
    if (letter) {
      if (!inWord || (char > "\x7f" && UNSPACED.test(char))) {
        starts.push(i);
        initials += char;
      }
      compact += char;
      places.push(i);
    }
    inWord = letter;
  }
  return { text, starts, initials, compact, places, letters: lettersOf(text) };
}

// Thousands of entries are asked at every letter: each one's texts are read once.
const known = new WeakMap<Findable, Prepared>();
function prepare(item: Findable): Prepared {
  let found = known.get(item);
  if (!found) {
    found = {
      label: fieldOf(item.label),
      others: [...(item.keywords ?? []).map((k) => ({ field: fieldOf(k), weight: 0.6 })), ...(item.hint ? [{ field: fieldOf(item.hint), weight: 0.4 }] : [])],
    };
    known.set(item, found);
  }
  return found;
}

export interface Search {
  /** What was typed, for a label that is just that. */
  whole: string;
  words: Word[];
}
interface Word {
  text: string;
  letters: number;
}
export function searchFor(query: string): Search {
  const whole = fold(query.trim());
  return {
    whole,
    words: whole
      .split(/\s+/)
      .filter(Boolean)
      .map((text) => ({ text, letters: lettersOf(text) })),
  };
}

const startsWord = (field: Field, at: number) => field.starts.includes(at);

/** Where a word stands in a text, at the start of one of its words if it does anywhere; -1 where it doesn't. */
function placeOf(word: string, field: Field): number {
  const first = field.text.indexOf(word);
  for (let at = first; at > 0; at = field.text.indexOf(word, at + 1)) if (startsWord(field, at)) return at;
  return first;
}

/** Where a word written without what parts its words begins, at the start of one: `gpt5` in GPT-5. */
function joinedPlace(word: string, field: Field): number {
  if (field.compact.length === field.text.length) return -1;
  for (let at = field.compact.indexOf(word); at >= 0; at = field.compact.indexOf(word, at + 1)) if (startsWord(field, field.places[at]!)) return at;
  return -1;
}

/** What a word is worth that stands inside another one, and how long it has to be to count inside what else people call a thing. */
const INSIDE = 45;
const TELLING = 4;

function wordIn({ text: word, letters }: Word, field: Field): number {
  // Most entries lack one of the letters, which is told without looking for the word.
  if (letters & ~field.letters) return 0;
  const at = placeOf(word, field);
  if (at === 0) return field.text.length === word.length ? 100 : 82;
  if (at > 0) return startsWord(field, at) ? 80 : INSIDE;
  if (word.length > 1 && field.initials.startsWith(word)) return 70;
  return joinedPlace(word, field) >= 0 ? 65 : 0;
}

/** In what else people call a thing, nobody sees why a few letters inside a word fit: "log" isn't about a catalogue. */
function aside(word: Word, field: Field): number {
  const fits = wordIn(word, field);
  return fits === INSIDE && word.text.length < TELLING ? 0 : fits;
}

/** How well an entry fits what was typed; 0 where a word of it is nowhere. */
export function scoreOf(item: Findable, search: Search): number {
  const entry = prepare(item);
  if (entry.missed && search.whole.startsWith(entry.missed)) return 0;
  const { label, others } = entry;
  let total = 0;
  for (const word of search.words) {
    let best = wordIn(word, label);
    if (best < 60) for (const { field, weight } of others) best = Math.max(best, aside(word, field) * weight);
    if (best === 0) {
      // A last word too short to count may still come to fit with its next letter.
      if ((search.words.at(-1)?.text.length ?? 0) >= TELLING) entry.missed = search.whole;
      return 0;
    }
    total += best;
  }
  return (label.text === search.whole ? 100 : 0) + total / Math.max(1, search.words.length);
}

/** How many letters a word of this length may have wrong. */
const allowed = (word: string) => (word.length < 4 ? 0 : word.length < 8 ? 1 : 2);

// Three rows of a table no longer than a word and what may be wrong in it, used again for every word: thousands are compared.
const LONGEST = 48;
let above = new Uint8Array(LONGEST);
let last = new Uint8Array(LONGEST);
let row = new Uint8Array(LONGEST);

/** The fewest letters to change, add, leave out or swap to make `word` the beginning of what stands at `at`; `most + 1` for any more. */
function distance(word: string, text: string, at: number, most: number): number {
  const width = Math.min(text.length - at, word.length + most);
  for (let j = 0; j <= width; j++) last[j] = j;
  for (let i = 1; i <= word.length; i++) {
    const letter = word.charCodeAt(i - 1);
    row[0] = i;
    let least = i;
    for (let j = 1; j <= width; j++) {
      const other = text.charCodeAt(at + j - 1);
      let n = Math.min(last[j]! + 1, row[j - 1]! + 1, last[j - 1]! + (letter === other ? 0 : 1));
      if (i > 1 && j > 1 && letter === text.charCodeAt(at + j - 2) && word.charCodeAt(i - 2) === other) n = Math.min(n, above[j - 2]! + 1);
      row[j] = n;
      if (n < least) least = n;
    }
    if (least > most) return most + 1;
    [above, last, row] = [last, row, above];
  }
  let best = most + 1;
  for (let j = 0; j <= width; j++) best = Math.min(best, last[j]!);
  return best;
}

function nearIn({ text: word, letters }: Word, field: Field): { off: number; at: number } | undefined {
  const most = word.length > LONGEST - 4 ? 0 : allowed(word);
  if (!most || count(letters & ~field.letters) > most) return undefined;
  let best: { off: number; at: number } | undefined;
  for (const at of field.starts) {
    // Hardly anyone mistypes how a word begins, and never more than its first letter.
    if (field.text[at] !== word[0] && field.text[at] !== word[1] && field.text[at + 1] !== word[0] && field.text[at + 1] !== word[1]) continue;
    const off = distance(word, field.text, at, most);
    if (off <= most && (!best || off < best.off)) best = { off, at };
  }
  return best;
}

/** The same for what was mistyped, asked only when nothing fits as it was typed. */
export function nearScoreOf(item: Findable, search: Search): number {
  const { label, others } = prepare(item);
  let total = 0;
  for (const word of search.words) {
    let best = wordIn(word, label);
    for (const { field, weight } of others) best = Math.max(best, aside(word, field) * weight);
    if (best === 0) {
      const near = nearIn(word, label);
      best = near ? 40 - near.off * 10 : 0;
      for (const { field, weight } of others) {
        const other = nearIn(word, field);
        if (other) best = Math.max(best, (40 - other.off * 10) * weight);
      }
    }
    if (best === 0) return 0;
    total += best;
  }
  return total / Math.max(1, search.words.length);
}

/** What a search found in a label, in order and without overlaps. */
export function marksIn(item: Findable, search: Search): Mark[] {
  const { label } = prepare(item);
  const found: [number, number][] = [];
  for (const { text: word } of search.words) {
    const at = placeOf(word, label);
    if (at >= 0) found.push([at, at + word.length]);
    else if (word.length > 1 && label.initials.startsWith(word)) for (let i = 0; i < word.length; i++) found.push([label.starts[i]!, label.starts[i]! + 1]);
    else {
      const joined = joinedPlace(word, label);
      if (joined >= 0) found.push([label.places[joined]!, label.places[joined + word.length - 1]! + 1]);
    }
  }
  found.sort((a, b) => a[0] - b[0]);
  const marks: [number, number][] = [];
  for (const [start, end] of found) {
    const last = marks.at(-1);
    if (last && start <= last[1]) last[1] = Math.max(last[1], end);
    else marks.push([start, end]);
  }
  return marks;
}
