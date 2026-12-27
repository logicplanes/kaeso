import { nearness } from "./search";

export interface IconEntry {
  name: string;
  /** What it stands for, in the page's language. */
  says: string;
  /** Where Kaeso shows it, in the page's language. */
  where: string;
  /** What other sets and people call it. */
  also: string[];
  /** What it stands for in every language, for the search alone. */
  means: string[];
}
export interface IconGroup {
  title: string;
  icons: IconEntry[];
}

const same = (text: string) => text;

/** The groups with the icons a query finds, the nearest first; everything as it stands without one. */
export function findIcons(groups: IconGroup[], query: string): IconGroup[] {
  if (!query.trim()) return groups;
  const found = groups
    .map((group) => {
      const near = group.icons
        .map((icon) => ({
          icon,
          at: nearness(icon.name, { parts: [], props: [], description: icon.where, examples: [] }, [...icon.also, ...icon.means], query, same),
        }))
        .filter((x): x is { icon: IconEntry; at: number } => x.at !== null)
        .sort((a, b) => a.at - b.at);
      return { title: group.title, icons: near.map((x) => x.icon), at: near[0]?.at ?? Infinity };
    })
    .filter((group) => group.icons.length > 0);
  return found.sort((a, b) => a.at - b.at).map(({ title, icons }) => ({ title, icons }));
}
