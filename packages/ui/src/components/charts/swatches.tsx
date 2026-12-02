import { swatches } from "@logicplanes/kaeso-tokens";

type Rgb = readonly [number, number, number];

const hexRgb = (hex: string): Rgb => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)) as unknown as Rgb;

function oklab([r, g, b]: Rgb): Rgb {
  const lin = (c: number) => ((c /= 255) <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
  const [R, G, B] = [lin(r), lin(g), lin(b)];
  const l = Math.cbrt(0.4122214708 * R + 0.5363325363 * G + 0.0514459929 * B);
  const m = Math.cbrt(0.2119034982 * R + 0.6806995451 * G + 0.1073969566 * B);
  const s = Math.cbrt(0.0883024619 * R + 0.2817188376 * G + 0.6299787005 * B);
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  ];
}

/**
 * The swatches closest to a colour given as sRGB 0–255, such as a picture's, nearest first, as indexes into `SWATCHES`
 * (compared with light mode's values); an empty list for a colour too grey to resemble any. Hue counts more than
 * lightness. An entry of its own, so pages that only paint swatches don't load the token tables.
 */
export function nearestSwatches(rgb: Rgb): number[] {
  const [L, a, b] = oklab(rgb);
  if (Math.hypot(a, b) < 0.03) return [];
  const away = swatches.map((s) => {
    const [l2, a2, b2] = oklab(hexRgb(s.light));
    return 0.4 * Math.abs(L - l2) + Math.hypot(a - a2, b - b2);
  });
  return swatches.map((_, i) => i).sort((x, y) => away[x]! - away[y]!);
}
