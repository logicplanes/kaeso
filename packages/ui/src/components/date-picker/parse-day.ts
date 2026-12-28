import { parseISODate } from "../../format/index.js";

const plain = (word: string) => word.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

function monthNamed(word: string, locale: string): number {
  for (const language of [locale, "en"]) {
    const name = new Intl.DateTimeFormat(language, { month: "long", timeZone: "UTC" });
    for (let month = 0; month < 12; month++) if (plain(name.format(Date.UTC(2026, month, 1))).startsWith(plain(word))) return month + 1;
  }
  return 0;
}

/** A day as people write or paste it: 2026-10-12, 20261012, 12.10.2026, 12 Oct 2026. 10/12/2026 is October in one country and December in
    another, so it is none; 25/12/2026 can only be one day. */
export function parseDay(text: string, locale: string): Date | null {
  const numbers = text.match(/\d+/g) ?? [];
  const of = (year = "", month: string | number = "", day = "") => parseISODate(`${year}-${String(month).padStart(2, "0")}-${day.padStart(2, "0")}`);
  const [a = "", b = "", c = ""] = numbers;
  if (numbers.length === 1 && a.length === 8) return of(a.slice(0, 4), a.slice(4, 6), a.slice(6));
  const word = text.match(/\p{L}{3,}/u)?.[0];
  if (numbers.length === 2 && word) return a.length === 4 ? of(a, monthNamed(word, locale), b) : of(b, monthNamed(word, locale), a);
  if (numbers.length !== 3 || word) return null;
  if (a.length === 4) return of(a, b, c);
  if (/^\s*\d+\.\s*\d+\./.test(text) || Number(a) > 12 || a === b) return of(c, b, a);
  return Number(b) > 12 ? of(c, a, b) : null;
}
