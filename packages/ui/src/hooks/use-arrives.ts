import { useLayoutEffect, useState } from "react";

/** `open` for a layer that may be put into the page already open: closed until it is there, so it opens as one that was there
    before and its first place is painted. A starting style alone runs from when it is worked out, and in WebKit most of the way
    was over before the first frame. */
export function useArrives(open: boolean): boolean;
export function useArrives(open: boolean | undefined): boolean | undefined;
export function useArrives(open: boolean | undefined): boolean | undefined {
  const [here, setHere] = useState(false);
  useLayoutEffect(() => setHere(true), []);
  return open && here;
}
