import type { Locale } from "./text";

const MEGA = 1_000_000;
const GIGA = 1_000_000_000;

// Docker and the disks people buy count in powers of ten.
export function size(bytes: number, locale: Locale): string {
  const large = bytes >= GIGA;
  return new Intl.NumberFormat(locale, {
    style: "unit",
    unit: large ? "gigabyte" : "megabyte",
    maximumFractionDigits: large ? 1 : 0,
  }).format(bytes / (large ? GIGA : MEGA));
}
