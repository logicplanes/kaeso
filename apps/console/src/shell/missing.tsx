import type { ComponentProps } from "react";
import { Late } from "./late";
import { lazyReady } from "./lazy-ready";

const Part = lazyReady(() => import("./missing-part").then((m) => m.MissingPart));

/** Brings what says that a part is missing while the connection is still there; the shell calls it once the page stands. */
export const preloadMissing = Part.preload;

/** `MissingPart` without its code, which hardly anyone sees and no first load should carry. */
export const Missing = (props: ComponentProps<typeof Part>) => (
  <Late>
    <Part {...props} />
  </Late>
);
