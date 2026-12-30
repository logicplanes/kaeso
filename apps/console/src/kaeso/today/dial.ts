import type { OverviewToday, OverviewUsed } from "~/api/generated/types";
import { timeIn } from "~/format/clock";

/** What a day is counted in. */
export type Figure = "requests" | "cost" | "errors" | "tokens";
export const QUARTERS = 96;
const QUARTER = 15 * 60_000;

export const amount = (used: OverviewUsed, figure: Figure): number => (figure === "cost" ? Number(used.cost ?? 0) : used[figure]);

/** A figure's quarter hours: what was, how much of it failed, and what a usual day has. */
export interface Dial {
  was: readonly number[];
  bad: readonly number[];
  usual: readonly number[];
  /** A height the drawing never magnifies beyond: three failures stay three small ones. */
  least: number;
  total: number;
  /** What a usual day has by now, or nothing where too few days are known. */
  usually: number | undefined;
  /** Whether the usual day can be drawn, not only said. */
  drawn: boolean;
}

/** What the clocks show on a day of the install: one has ninety-six quarter hours, or four fewer or more when the clocks change. */
export interface Clock {
  /** The time at the beginning of each quarter hour, and after the last at the day's end. */
  times: readonly string[];
  /** How far the day is, in quarters of an hour. */
  now: number;
  /** That moment. */
  time: string;
}

export function clockOf({ starts_at, ends_at }: Pick<OverviewToday, "starts_at" | "ends_at">, at: string, zone: string): Clock {
  const [start, end] = [Date.parse(starts_at), Date.parse(ends_at)];
  const time = timeIn(zone);
  return {
    times: Array.from({ length: (end - start) / QUARTER + 1 }, (_, i) => time(start + i * QUARTER)),
    now: Math.min((Date.parse(at) - start) / QUARTER, (end - start) / QUARTER - 1e-6),
    time: time(Date.parse(at)),
  };
}

/** The quarter hours at which the clocks show midnight, six, noon and six, or the first later time where they skip it. */
export const marksOf = ({ times }: Clock): { at: number; hour: string }[] =>
  [0, 6, 12, 18].map((h) => {
    const at = times.findIndex((t) => Number(t.slice(0, 2)) >= h);
    return { at, hour: times[at]!.slice(0, 2) };
  });

export const highest = (x: Dial): number => Math.max(...x.was, ...x.usual, x.least, 1e-9);

export function dialOf({ so_far, quarters, usual, starts_at, ends_at }: OverviewToday, figure: Figure): Dial {
  const length = (Date.parse(ends_at) - Date.parse(starts_at)) / QUARTER;
  const all = <T>(of: (i: number) => T) => Array.from({ length }, (_, i) => of(i));
  const of = (list: readonly OverviewUsed[] | undefined, f: Figure) => all((i) => (list?.[i] ? amount(list[i], f) : 0));
  const usualDay = usual?.quarters?.length ? usual.quarters : undefined;
  return {
    was: of(quarters, figure),
    // Only requests fail one by one; a cost has none that could be told apart.
    bad: figure === "requests" || figure === "errors" ? of(quarters, "errors") : all(() => 0),
    usual: of(usualDay, figure),
    least: figure === "errors" ? Math.max(...of(usualDay ?? quarters, "requests")) / 4 : 0,
    total: amount(so_far, figure),
    usually: usual ? amount(usual.by_now, figure) : undefined,
    drawn: !!usualDay,
  };
}

/** The same day with an hour a stroke. */
export function byHour(x: Dial): Dial {
  const four = (values: readonly number[]) =>
    Array.from({ length: Math.ceil(values.length / 4) }, (_, h) => values.slice(h * 4, h * 4 + 4).reduce((a, v) => a + v, 0));
  return { ...x, least: x.least * 4, was: four(x.was), bad: four(x.bad), usual: four(x.usual) };
}

/** Where a stroke of so many stands on a circle, midnight on top. */
export function polar(center: number, radius: number, i: number, n = QUARTERS): readonly [number, number] {
  const angle = (i / n) * 2 * Math.PI - Math.PI / 2;
  return [center + radius * Math.cos(angle), center + radius * Math.sin(angle)];
}

/** The usual day as one closed line, barely smoothed, between the inner radius and the edge. */
export function usualLine(center: number, inner: number, x: Dial): string {
  const n = x.usual.length;
  const max = highest(x);
  const smooth = (i: number) => [-1, 0, 1].reduce((a, k) => a + x.usual[(i + k + n) % n]!, 0) / 3;
  const points = x.usual.map((_, i) =>
    polar(center, inner + (smooth(i) / max) * (center - inner), i + 0.5, n)
      .map((v) => v.toFixed(1))
      .join(" "),
  );
  return `M${points.join("L")}Z`;
}

/** The room the time beside the hand takes, of a dial whose edge is 1: that of five figures on the smallest dial there is. */
const TIME = { width: 0.27, height: 0.11, gap: 0.045 };
const CLEAR = 0.02;

/** Where the time stands beside a hand that ends at `end`: to the right of it before noon, to the left after. */
export function timeAt(end: number, now: number, n = QUARTERS): { x: number; y: number; from: number; to: number; top: number; bottom: number } {
  const [x, y] = polar(0, end + TIME.gap, now, n);
  const left = now > n / 2;
  return { x, y, from: left ? x - TIME.width : x, to: left ? x : x + TIME.width, top: y - TIME.height / 2, bottom: y + TIME.height / 2 };
}

/** Where the hand ends, of a dial whose edge is 1: over the strokes beside it, and so far out that the time beside it lies on none, nor on the usual day's line. */
export function handAt(x: Dial, now: number, inner: number): number {
  const n = x.was.length;
  const max = highest(x);
  const out = (i: number) => inner + (Math.max(x.usual[i]!, x.was[i]!) / max) * (1 - inner);
  // The strokes and the line that joins their ends, as points close enough to each other that the time can't stand between them.
  const drawn = x.was.flatMap((_, i) => {
    const [here, next] = [out(i), out((i + 1) % n)];
    return [0, 0.25, 0.5, 0.75].flatMap((part) => {
      const end = here + (next - here) * part;
      return [0, 0.06, 0.12, 0.18].filter((back) => !part || !back).map((back) => polar(0, end - back, i + 0.5 + part, n));
    });
  });
  const q = Math.floor(now);
  const least = Math.max(x.usual[q]!, x.usual[(q + n - 1) % n]!, x.drawn ? 0 : x.was[(q + n - 1) % n]!) / max;
  for (let end = inner + least * (1 - inner) + 0.12; ; end += 0.01) {
    const time = timeAt(end, now, n);
    if (end > 1.4 || !drawn.some(([px, py]) => px > time.from - CLEAR && px < time.to + CLEAR && py > time.top - CLEAR && py < time.bottom + CLEAR)) return end;
  }
}

/** The least a stroke is long: that of a quarter hour without any is a dot. */
const DOT = 0.04;

/** How far a drawing reaches from its middle, of a dial whose edge is 1: every stroke's end, and with it that of the usual day's line. */
export function outlineOf(x: Dial, inner: number): (readonly [number, number])[] {
  const max = highest(x);
  return x.was.map((v, i) => polar(0, inner + Math.max((Math.max(v, x.usual[i]!) / max) * (1 - inner), DOT), i + 0.5, x.was.length));
}

export interface Fit {
  /** Its longest stroke ends where the room does, instead of the ring standing in the middle. */
  end?: boolean;
  /** How far the ring may stand over or under the middle, so that the drawing has the same room above and below. */
  lean?: number;
  /** The outline that has it, if not all of the drawing: the usual day's stays where it is while today grows. */
  level?: readonly (readonly [number, number])[] | undefined;
  /** What stays free. */
  taken?: (x: number, y: number) => boolean;
}

/** Where a dial of this outline stands in its room, as large as that allows: a day is no circle, and has most of its use on one side. */
export function fitted(
  outline: readonly (readonly [number, number])[],
  width: number,
  height: number,
  { end = false, lean = Infinity, level = outline, taken }: Fit = {},
): { size: number; left: number; top: number } {
  const [xs, ys] = [outline.map((p) => p[0]), outline.map((p) => p[1])];
  const [r, t, b] = [Math.max(0, ...xs), Math.min(0, ...ys), Math.max(0, ...ys)];
  const downs = level.map((p) => p[1]);
  const more = (Math.min(0, ...downs) + Math.max(0, ...downs)) / 2;
  const place = (radius: number) => [end ? width - r * radius : width / 2, height / 2 - Math.max(-lean, Math.min(lean, more * radius))] as const;
  const fits = (radius: number) => {
    const [x, y] = place(radius);
    return outline.every(([px, py]) => {
      const [at, down] = [x + px * radius, y + py * radius];
      return at > -0.5 && at < width + 0.5 && down > -0.5 && down < height + 0.5 && !taken?.(at, down);
    });
  };
  let radius = Math.max(1, Math.floor(height / (b - t)));
  while (radius > 1 && !fits(radius)) radius--;
  const [x, y] = place(radius);
  return { size: radius * 2, left: Math.round(x - radius), top: Math.round(y - radius) };
}

/** Which quarter hour a pointer is on, from the dial's middle; nothing in its hole or outside. */
export function quarterUnder(dx: number, dy: number, inner: number, outer: number, n = QUARTERS): number | undefined {
  const r = Math.hypot(dx, dy);
  if (r < inner * 0.7 || r > outer + 14) return undefined;
  return Math.floor((((Math.atan2(dy, dx) + Math.PI / 2 + 2 * Math.PI) % (2 * Math.PI)) / (2 * Math.PI)) * n) % n;
}
