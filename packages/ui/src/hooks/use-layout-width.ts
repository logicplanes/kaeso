import { useLayoutEffect, useState, type RefObject } from "react";
import { observeResize } from "../utils/observe-resize.js";

function layoutWidth(el: HTMLElement): number | null {
  if (!el.getClientRects().length) return null;
  const cs = getComputedStyle(el);
  const w = parseFloat(cs.width);
  return cs.boxSizing === "border-box" && Number.isFinite(w) ? w : el.offsetWidth;
}

export function useLayoutWidth(ref: RefObject<HTMLElement | null>, enabled = true): number | null {
  const [width, setWidth] = useState<number | null>(null);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!enabled || !el) return;
    const measure = () => {
      const next = layoutWidth(el);
      if (next !== null) setWidth(next);
    };
    measure();
    return observeResize([el], measure);
  }, [ref, enabled]);
  return width;
}

export function anchorWidthStyle(width: number | null): Record<string, string> | undefined {
  return width === null ? undefined : { "--k-anchor-width": `${width}px` };
}

/** A list under its field: as wide as the field, and at most ten rows and a half, so the half one says that it goes on; six
    and a half in a dialog, where it lies over what comes next, unless a row is two or three lines high there: of roles with their
    sentences that would be two. */
export function listStyle(width: number | null, inDialog: boolean, sentences = false): Record<string, string> {
  return { ...anchorWidthStyle(width), maxHeight: `min(var(--available-height), ${inDialog && !sentences ? 223 : 351}px)` };
}
