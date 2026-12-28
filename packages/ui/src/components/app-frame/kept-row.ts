import { useLayoutEffect, type RefObject } from "react";

/** The widths of the window at which a page takes another shape: a phone's, one beside the sidebar's rail, one beside the sidebar. */
const SHAPES = [640, 768, 1024];
const shapeOf = () => SHAPES.filter((width) => window.innerWidth >= width).length;
const ROWS = "[data-row], [data-row-index]";

/** Where a row stands in its list: a phone's list has no head row, so the rows' own numbers count, not the grid's. */
const placeOf = (row: Element) => row.getAttribute("data-index") ?? row.getAttribute("data-row-index");

interface Kept {
  row: HTMLElement;
  place: string | null;
  at: number;
}

/** The row somebody reads at the top of a scrolled page; at the page's own top there is none to keep. */
function rowAtTop(body: HTMLElement): Kept | null {
  if (body.scrollTop <= 0) return null;
  const top = body.getBoundingClientRect().top;
  for (const row of body.querySelectorAll<HTMLElement>(ROWS)) {
    const box = row.getBoundingClientRect();
    if (box.height > 0 && box.bottom > top + 1) return { row, place: placeOf(row), at: box.top - top };
  }
  return null;
}

function putBack(body: HTMLElement, { row, place, at }: Kept) {
  const now = row.isConnected ? row : [...body.querySelectorAll<HTMLElement>(ROWS)].find((other) => placeOf(other) === place);
  if (now) body.scrollTop += now.getBoundingClientRect().top - body.getBoundingClientRect().top - at;
}

/**
 * Keeps a list on its row when a turned tablet or a resized window gives the page another shape: the filters move into the
 * page or out of it and every row gets another height, in several steps, and what the browser holds on to by itself on the way
 * may be another row.
 */
export function useKeptRow(body: RefObject<HTMLElement | null>): void {
  useLayoutEffect(() => {
    let shape = shapeOf();
    let frame = 0;
    // The window says that it is resized before any part of the page hears of its new shape, and paints after all of them.
    const onResize = () => {
      const next = shapeOf();
      if (next === shape) return;
      shape = next;
      const kept = body.current && rowAtTop(body.current);
      cancelAnimationFrame(frame);
      if (!kept) return;
      const put = (again: number) => {
        frame = requestAnimationFrame(() => {
          if (body.current) putBack(body.current, kept);
          if (again) put(again - 1);
        });
      };
      put(1);
    };
    window.addEventListener("resize", onResize, { capture: true });
    return () => {
      window.removeEventListener("resize", onResize, { capture: true });
      cancelAnimationFrame(frame);
    };
  }, [body]);
}
