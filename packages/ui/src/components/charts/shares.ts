import { plainFormatters, type Formatters } from "../../format/index.js";
import { englishText, type UiText } from "../../i18n/context.js";
import type { Slice } from "./share-bar.js";

const written = (percent: number, share: number, { formatPercent }: Formatters): string => {
  if (percent === 0 && share > 0) return `<${formatPercent(0.01, 0)}`;
  if (percent === 100 && share < 1) return `>${formatPercent(0.99, 0)}`;
  return formatPercent(percent / 100, 0);
};

/** One share, from 0 to 1, in whole percents: a little is never written as nothing, nor nearly all as everything. */
export const shareText = (share: number, f: Formatters): string => written(Math.round(share * 100), share, f);

/** The shares of all of a list's values in whole percents that add up to 100, however each would round by itself. */
export function wholeShares(values: number[], f: Formatters = plainFormatters()): string[] {
  const sum = values.reduce((a, v) => a + v, 0);
  if (!sum) return values.map(() => f.formatPercent(0, 0));
  const exact = values.map((v) => (v / sum) * 100);
  const floors = exact.map(Math.floor);
  let left = 100 - floors.reduce((a, v) => a + v, 0);
  const order = exact.map((e, i) => ({ i, r: e - Math.floor(e) })).sort((a, b) => b.r - a.r);
  for (const { i } of order) {
    if (left <= 0) break;
    floors[i] = (floors[i] ?? 0) + 1;
    left--;
  }
  return floors.map((percent, i) => written(percent, (values[i] ?? 0) / sum, f));
}

export function groupSmall(slices: Slice[], min = 0.02, t: UiText = englishText): Slice[] {
  const total = slices.reduce((a, s) => a + s.value, 0) || 1;
  const small = slices.filter((s) => s.value > 0 && s.value / total < min);
  const big = slices.filter((s) => s.value / total >= min);
  if (small.length < 2) return [...big, ...small].sort((a, b) => slices.indexOf(a) - slices.indexOf(b));
  const rest = small.reduce((a, s) => a + s.value, 0);
  return [
    ...big,
    {
      id: "__other",
      label: t("donut.other", "Other"),
      value: rest,
      color: "var(--k-text-tertiary)",
    },
  ];
}
