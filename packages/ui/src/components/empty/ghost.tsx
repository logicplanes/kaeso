import type { ReactNode } from "react";
import { InGhost } from "./empty.js";

/**
 * The faint, still rows of a list or table that has none, with its message after the first two: the place reads as
 * itself, and its first real row lands where the first faint one was. The rows below fade out; none of them pulse, so
 * they can't be taken for loading.
 */
export function ghostAround(rows: ReactNode[], message: ReactNode) {
  return (
    <>
      {rows.slice(0, 2)}
      <InGhost.Provider value>{message}</InGhost.Provider>
      {rows.slice(2)}
    </>
  );
}

/** How faint the nth of a ghost's rows is: the two above its message as drawn, those below fading out. */
export const ghostOpacity = (i: number, count: number) => (i < 2 ? 1 : (count - i) / (count - 1));
