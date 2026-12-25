import { useState } from "react";
import { useLate } from "./use-late";

// Two changes within this are one change to the eye.
const MOMENT = 300;

/**
 * What a page shows after someone chose something else: the page changes as a whole. The choice before stays, under its own
 * name, until all of the new one is in or the moment is over. What isn't in by then loads in its place, so no figure ever
 * stands under another period's name.
 */
export function useHeld<T>(chosen: T, waiting: boolean): T {
  const [last, setLast] = useState(chosen);
  const waits = waiting && last !== chosen;
  const late = useLate(waits, MOMENT);
  const shown = waits && !late ? last : chosen;
  if (shown !== last) setLast(shown);
  return shown;
}
