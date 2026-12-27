import { AXIS, labelWidth, TICK_GAP } from "./core.js";

export const finite = (values: readonly number[]): number[] => values.filter(Number.isFinite);

export const hasPoints = (values: readonly number[]): boolean => values.some(Number.isFinite);

const STEPS = [1, 2, 2.5, 5, 10];
/** Where a low plot has room for two lines at most, these too, or half of it would stay empty. */
const LOW_STEPS = [...STEPS, 1.5, 3, 4, 6];
const LINES = 3;
const MOST = 8;
// How much an axis of half as much again as its values weighs against one line more or less.
const WASTE = 8;

/**
 * An axis that ends on its outermost lines, so no value stands above the highest one: about three steps of 1, 2, 2.5 or 5,
 * whose labels differ and stand apart, with as little empty room over the values as those allow.
 */
export function valueAxis(values: readonly number[], label: (v: number) => string, length = Infinity): { lo: number; hi: number; ticks: number[] } {
  const all = finite(values);
  const min = Math.min(0, ...all);
  const max = Math.max(0, ...all);
  const range = max - min;
  if (!range) return { lo: 0, hi: 1, ticks: [0] };
  const whole = all.every(Number.isInteger);
  let best: { lo: number; hi: number; ticks: number[]; score: number } | undefined;
  const magnitude = Math.floor(Math.log10(range));
  for (const power of [magnitude - 1, magnitude])
    for (const base of length < LINES * TICK_GAP ? LOW_STEPS : STEPS) {
      const step = Number(`${base}e${power}`);
      if (whole && !Number.isInteger(step)) continue;
      const from = Math.floor(min / step + 1e-9);
      const to = Math.ceil(max / step - 1e-9);
      const count = to - from;
      if (count > MOST || (count > 1 && length / count < TICK_GAP)) continue;
      const ticks = Array.from({ length: count + 1 }, (_, i) => Number(((from + i) * step).toPrecision(12)) || 0);
      if (new Set(ticks.map(label)).size < ticks.length) continue;
      const score = Math.abs(count - LINES) + ([1, 2, 5, 10].includes(base) ? 0 : 0.5) + WASTE * ((count * step) / range - 1);
      if (!best || score < best.score) best = { lo: ticks[0]!, hi: ticks[count]!, ticks, score };
    }
  return best ?? { lo: min, hi: max, ticks: label(min) === label(max) ? [min] : [min, max] };
}

export function axisRoom(
  labels: readonly string[],
  { gap = 12, min = 52, max = Infinity }: { gap?: number | undefined; min?: number | undefined; max?: number | undefined } = {},
): number {
  const widest = Math.max(0, ...labels.map(labelWidth));
  return Math.round(Math.min(max, Math.max(min, gap + widest + 4)));
}

export function fitLabel(label: string, room: number, fontSize: number = AXIS.label.fontSize): string {
  const scale = fontSize / AXIS.label.fontSize;
  if (labelWidth(label) * scale <= room) return label;
  const chars = [...label];
  let out = "";
  for (const ch of chars) {
    if (labelWidth(`${out}${ch}…`) * scale > room) break;
    out += ch;
  }
  return `${out.trimEnd()}…`;
}
