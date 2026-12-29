import { useMemo, useSyncExternalStore } from "react";
import { textWidth } from "~/format/text-width";

type Measure = (words: string, size?: number) => number;

let pen: CanvasRenderingContext2D | null | undefined;
const known = new Map<string, number>();

/** How wide words are in the interface's own type, medium weight; an estimate where nothing can be drawn. */
export const wide: Measure = (words, size = 14) => {
  if (pen === undefined) pen = document.createElement("canvas").getContext("2d");
  if (!pen) return textWidth(words) * (size / 14);
  // Every digit takes the widest one's room, as the figures are tabular.
  const text = words.replace(/\d/g, "0");
  const key = `${size} ${text}`;
  const found = known.get(key);
  if (found !== undefined) return found;
  pen.font = `500 ${size}px ${getComputedStyle(document.body).fontFamily}`;
  const width = Math.ceil(pen.measureText(text).width) + 1;
  if (document.fonts.status === "loaded") known.set(key, width);
  return width;
};

const subscribe = (tell: () => void) => {
  if (!("fonts" in document)) return () => {};
  document.fonts.addEventListener("loadingdone", tell);
  return () => document.fonts.removeEventListener("loadingdone", tell);
};
const loaded = () => ("fonts" in document ? document.fonts.status : "loaded");

const measuredWith =
  (_typeface: string): Measure =>
  (words, size) =>
    wide(words, size);

/** The same, as a new function once the typeface has arrived, so what was cut by it is cut again. */
export function useWordWidth(): Measure {
  const state = useSyncExternalStore(subscribe, loaded);
  return useMemo(() => measuredWith(state), [state]);
}
