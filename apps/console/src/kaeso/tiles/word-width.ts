import { useEffect, useMemo, useState, useSyncExternalStore } from "react";
import { textWidth } from "~/format/text-width";

type Measure = (words: string, size?: number) => number;

let pen: CanvasRenderingContext2D | null | undefined;
const known = new Map<string, number>();
/** What was told before the typeface was there, so with room to spare. */
const early = new Map<string, { text: string; size: number }>();
let told = 0;

const families = () => getComputedStyle(document.body).fontFamily;
// Its own alone: the names after it are the device's, and asking for one the device doesn't have fails at once.
const own = () => `500 14px ${families().split(",")[0] ?? ""}`;
const typeIsIn = () => !("fonts" in document) || document.fonts.check(own());
// What the device draws until then is hardly ever further from it.
const ROOM = 1.06;

function measured(by: CanvasRenderingContext2D, text: string, size: number): number {
  by.font = `500 ${size}px ${families()}`;
  return Math.ceil(by.measureText(text).width) + 1;
}

/**
 * How wide words are in the interface's own type, medium weight; an estimate where nothing can be drawn. Until that type is there
 * they get a little room to spare and keep it, so that what was laid out by them stays where it is as the type arrives.
 */
export const wide: Measure = (words, size = 14) => {
  if (pen === undefined) pen = document.createElement("canvas").getContext("2d");
  if (!pen) return textWidth(words) * (size / 14);
  // Every digit takes the widest one's room, as the figures are tabular.
  const text = words.replace(/\d/g, "0");
  const key = `${size} ${text}`;
  const found = known.get(key);
  if (found !== undefined) return found;
  const there = typeIsIn();
  const width = there ? measured(pen, text, size) : Math.ceil(measured(pen, text, size) * ROOM);
  known.set(key, width);
  if (!there) early.set(key, { text, size });
  return width;
};

// Only words that are wider than the room they got are told anew.
function arrived(): void {
  if (!pen || !typeIsIn()) return;
  for (const [key, { text, size }] of early) {
    const width = measured(pen, text, size);
    if (width <= (known.get(key) ?? 0)) continue;
    known.set(key, width);
    told++;
  }
  early.clear();
}

const subscribe = (tell: () => void) => {
  if (!("fonts" in document)) return () => {};
  const heard = () => {
    arrived();
    tell();
  };
  document.fonts.addEventListener("loadingdone", heard);
  return () => document.fonts.removeEventListener("loadingdone", heard);
};
const toldSoFar = () => told;

const measuredWith =
  (_told: number): Measure =>
  (words, size) =>
    wide(words, size);

/** The same, as a new function once words turn out wider than they were told, so what was cut by them is cut again. */
export function useWordWidth(): Measure {
  const state = useSyncExternalStore(subscribe, toldSoFar);
  return useMemo(() => measuredWith(state), [state]);
}

/** Whether the interface's typeface is there, in which text breaks its lines elsewhere than in the device's own; asked for at once. */
export function useTypeIn(): boolean {
  const [there, setThere] = useState(typeIsIn);
  useEffect(() => {
    if (there) return;
    let here = true;
    const done = () => here && setThere(true);
    document.fonts.load(own()).then(done, done);
    return () => {
      here = false;
    };
  }, [there]);
  return there;
}
