import type { CommandGroup, CommandItem } from "./command-palette.js";
import { marksIn, nearScoreOf, scoreOf, searchFor, type Mark, type Search } from "./find.js";

export interface Section {
  id: string;
  label?: string | undefined;
  loading?: boolean | undefined;
  items: readonly CommandItem[];
}

export interface Results {
  query: string;
  search: Search;
  sections: Section[];
}

/** A page's groups, and under a search also everything on the pages below it, which a person needn't open first. */
export function sectionsOf(groups: readonly CommandGroup[], deep: boolean, path = "", from?: string): Section[] {
  return groups.flatMap((group, i) => {
    const id = `${path}${i}`;
    // Not by its label, which may count the matches: a new one would replace every row, also under a click.
    const own: Section = { id, label: group.label ?? from, loading: group.loading, items: group.items };
    if (!deep) return [own];
    return [own, ...group.items.flatMap((item) => (item.children ? sectionsOf(item.children, true, `${id}/${item.id}/`, item.label) : []))];
  });
}

/** The known ones where they stood, the new ones after them: nothing moves that someone may be about to press. */
function steady<T>(next: readonly T[], before: readonly T[], key: (t: T) => string): T[] {
  const place = new Map(before.map((t, i) => [key(t), i]));
  const placeOf = (t: T) => place.get(key(t)) ?? Infinity;
  return [...next].sort((a, b) => {
    const [x, y] = [placeOf(a), placeOf(b)];
    return x === y ? 0 : x - y;
  });
}

function ranked(sections: readonly Section[], search: Search, score: (item: CommandItem, search: Search) => number): Section[] {
  return sections
    .map((section) => {
      const found: { item: CommandItem; score: number }[] = [];
      let best = -Infinity;
      section.items.forEach((item, i) => {
        const n = score(item, search);
        // Of two that fit alike, the one its group names first; a hit that is a little better, far down the group, doesn't pass it.
        if (n > 0) found.push({ item, score: n - Math.min(10, i / 4) });
        if (n > 0) best = Math.max(best, n);
      });
      found.sort((a, b) => b.score - a.score);
      return { section: { ...section, items: found.map((f) => f.item) }, best };
    })
    .sort((a, b) => Number(!!a.section.loading) - Number(!!b.section.loading) || (b.best === a.best ? 0 : b.best - a.best))
    .map((r) => r.section);
}

/**
 * What a search finds: the group with the best hit first, the best hit first in each, and a group that still loads after those that
 * don't, so what it brings moves nothing. `before` is what the same search found with less loaded.
 */
export function resultsOf(sections: readonly Section[], query: string, before?: Results): Results {
  const search = searchFor(query);
  if (!search.words.length) return { query, search, sections: sections.filter((s) => s.items.length > 0 || s.loading) };
  let found = ranked(sections, search, scoreOf);
  // While more may arrive that fits as it was typed, nothing that only comes near is offered: it would go again under someone's hand.
  if (found.every((s) => s.items.length === 0 && !s.loading)) found = ranked(sections, search, nearScoreOf);
  if (before?.query === query) {
    const known = new Map(before.sections.map((s) => [s.id, s.items]));
    found = steady(
      found.map((s) => ({ ...s, items: steady(s.items, known.get(s.id) ?? [], (item) => item.id) })),
      before.sections,
      (s) => s.id,
    );
  }
  return { query, search, sections: found.filter((s) => s.items.length > 0) };
}

export const marksOf = (item: CommandItem, { search }: Results): Mark[] => (search.words.length ? marksIn(item, search) : []);

/** What the command palette finds for a query, best first, for a search with a look of its own; everything on nested pages is found, too. */
export function findCommands(groups: readonly CommandGroup[], query: string): CommandGroup[] {
  return resultsOf(sectionsOf(groups, query.trim() !== ""), query.trim()).sections.map(({ label, loading, items }) => ({ label, loading, items: [...items] }));
}
