import { useCallback, useLayoutEffect, useState, type AnimationEvent, type RefObject } from "react";

const reduced = () => typeof window === "undefined" || !!window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;

interface Turn {
  index: number;
  /** The page before, while it fades out over the one that takes its place. */
  leaving: number | null;
  enter: "forward" | "back" | null;
}

/** How the `pages` of a dialog take each other's place: which one still leaves, and from which side the one at `index` comes. */
export function useTurn(index: number, pages: RefObject<(HTMLElement | null)[]>): Omit<Turn, "index"> & { gone: (e: AnimationEvent) => void } {
  const [turn, setTurn] = useState<Turn>({ index, leaving: null, enter: null });
  let now = turn;
  if (turn.index !== index) {
    now = reduced() ? { index, leaving: null, enter: null } : { index, leaving: turn.index, enter: index > turn.index ? "forward" : "back" };
    setTurn(now);
  }
  const done = useCallback(() => setTurn((t) => ({ ...t, leaving: null })), []);
  const gone = useCallback((e: AnimationEvent) => void (e.target === e.currentTarget && done()), [done]);
  const { leaving } = now;
  useLayoutEffect(() => {
    if (leaving !== null && !pages.current[leaving]?.getAnimations?.().length) done();
  }, [leaving, pages, done]);
  return { leaving: now.leaving, enter: now.enter, gone };
}
