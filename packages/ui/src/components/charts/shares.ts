import { plainFormatters, type Formatters } from "../../format/index.js";

const written = (percent: number, share: number, { formatPercent }: Formatters): string => {
  if (percent === 0 && share > 0) return `<${formatPercent(0.01, 0)}`;
  if (percent === 100 && share < 1) return `>${formatPercent(0.99, 0)}`;
  return formatPercent(percent / 100, 0);
};

/** One share of a sum in whole percents; one that isn't nothing never reads 0%, and one that isn't everything never 100%. */
export function shareLabel(value: number, sum: number, f: Formatters = plainFormatters()): string {
  const share = sum ? value / sum : 0;
  return share > 1 ? f.formatPercent(share, 0) : written(Math.round(share * 100), share, f);
}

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
