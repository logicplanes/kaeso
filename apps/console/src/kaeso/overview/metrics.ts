import { formatPercent } from "@logicplanes/kaeso-ui/format";

/** A share in whole percents; one that isn't nothing but rounds to it reads "<1%", and one that isn't everything ">99%". */
export function formatShare(share: number): string {
  if (share > 0 && share < 0.005) return `<${formatPercent(0.01, 0)}`;
  if (share < 1 && share >= 0.995) return `>${formatPercent(0.99, 0)}`;
  return formatPercent(share, 0);
}

/** A rate to a tenth of a percent, such as failed requests; some never read 0%, and not quite all never 100%. */
export function formatRate(rate: number): string {
  if (rate > 0 && rate < 0.0005) return `<${formatPercent(0.001)}`;
  if (rate < 1 && rate >= 0.9995) return `>${formatPercent(0.999)}`;
  return formatPercent(rate);
}
