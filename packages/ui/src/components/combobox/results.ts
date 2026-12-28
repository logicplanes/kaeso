import type { ReactNode } from "react";
import { scoreOf, searchFor, type Findable, type Search } from "../command-palette/find.js";
import type { ComboboxOption } from "./combobox.js";

const SHOWN_AT_MOST = 100;

export interface Results {
  shown: ComboboxOption[];
  /** How many more fit than a list shows. */
  hidden: number;
  /** What was typed, to mark it in the rows; nothing while every option shows. */
  search: Search | null;
}

const textOf = (node: ReactNode) => (typeof node === "string" || typeof node === "number" ? String(node) : undefined);

const read = new WeakMap<ComboboxOption, Findable>();
function findable(option: ComboboxOption): Findable {
  let known = read.get(option);
  if (!known) {
    const note = textOf(option.meta);
    known = { label: option.label, hint: textOf(option.description), keywords: note ? [note] : [] };
    read.set(option, known);
  }
  return known;
}

/**
 * The options that fit what was typed, the best first: by everything a row says, as the search window finds things, and by the
 * value, which nobody sees, only when no row says it. Without a search all in their order, the chosen one always among them.
 */
export function resultsOf(options: ComboboxOption[], query: string, chosen: ComboboxOption | null): Results {
  if (!query.trim()) {
    const first = options.slice(0, SHOWN_AT_MOST);
    const shown = chosen && options.indexOf(chosen) >= SHOWN_AT_MOST ? [chosen, ...first.slice(0, -1)] : first;
    return { shown, hidden: options.length - shown.length, search: null };
  }
  const search = searchFor(query);
  const scored = options.map((option) => ({ option, score: scoreOf(findable(option), search) })).filter(({ score }) => score > 0);
  const value = query.trim().toLowerCase();
  const fits = scored.length
    ? scored.sort((a, b) => b.score - a.score).map(({ option }) => option)
    : options.filter((o) => o.value.toLowerCase().includes(value));
  return { shown: fits.slice(0, SHOWN_AT_MOST), hidden: Math.max(0, fits.length - SHOWN_AT_MOST), search };
}
