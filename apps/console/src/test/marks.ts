import { readFileSync } from "node:fs";
import { join } from "node:path";

const { marks } = JSON.parse(readFileSync(join(import.meta.dirname, "../../../../packages/ui/brand-assets.json"), "utf8")) as {
  marks: { id: string; shownFor: { provider?: string[] }; files: { dark?: object } }[];
};
const markOf = (provider: string) => marks.find(({ shownFor }) => shownFor.provider?.includes(provider));

/** What a provider's tile holds: its owner's picture, or Kaeso's icon once that owner's marks are taken out. */
export const drawnFor = (provider: string): string => {
  const mark = markOf(provider);
  return mark ? `img[src*="/brands/${mark.id}"]` : "svg";
};

/** How many pictures a provider's mark is made of: one, or its versions for light and for dark, or none once it is taken out. */
export const picturesOf = (provider: string): number => {
  const mark = markOf(provider);
  return mark ? (mark.files.dark ? 2 : 1) : 0;
};
