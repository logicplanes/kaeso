import type { ReactNode } from "react";
import { Empty, EmptyPlace } from "./empty.js";

/** A page's list draws four, two on each side of the message. */
export const GHOSTS = [0, 1, 2, 3];

/** How faint the nth of them is: the two above the message as drawn, those below fading out. */
export const ghostOpacity = (i: number) => (i < 2 ? 1 : (GHOSTS.length - i) / (GHOSTS.length - 1));

const worded = (message: ReactNode) => (typeof message === "string" ? <Empty title={message} /> : message);

/**
 * The faint, still rows of a page's list or table that has none, with its message after the first two: the place reads as
 * itself, and its first real row lands where the first faint one was. The rows below fade out; none of them pulse, so
 * they can't be taken for loading.
 */
export function ghostAround(rows: ReactNode[], message: ReactNode) {
  return (
    <>
      {rows.slice(0, 2)}
      <EmptyPlace value="ghost">{worded(message)}</EmptyPlace>
      {rows.slice(2)}
    </>
  );
}

/** In a card the message is its one row: faint rows would make an empty section louder than a full one. */
export const cardRow = (message: ReactNode) => <EmptyPlace value="row">{worded(message)}</EmptyPlace>;
