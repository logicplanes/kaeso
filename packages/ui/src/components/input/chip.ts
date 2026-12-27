import { cn } from "../../utils/cn.js";
import { KAESO_TAG_VARIANTS } from "../tag/tag.js";
import type { InputSize } from "./sizes.js";

/** A field that holds chips: itself, the row the text typed stands in, and that text's start while there is none. */
export const CHIP_FIELD: Record<InputSize, { field: string; row: string; empty: string }> = {
  sm: { field: "min-h-32 p-4", row: "h-24", empty: "px-8" },
  md: { field: "min-h-36 p-4", row: "h-28", empty: "px-12" },
  lg: { field: "min-h-40 p-6", row: "h-28", empty: "px-12" },
  xl: { field: "min-h-48 p-8 text-body-lg", row: "h-32", empty: "px-14" },
};

/** A chip's rows stand further apart under a finger, so a cross doesn't reach into the chip over it. */
export const CHIP_ROWS = "flex-wrap gap-4 coarse:gap-y-12";

/** One of several values in a field: ringed while it can be taken out, filled where it only stands there. */
export const chipClass = (size: InputSize, fixed: boolean) =>
  cn(
    "inline-flex max-w-full min-w-0 items-center rounded-pill font-medium whitespace-nowrap",
    KAESO_TAG_VARIANTS.size[size === "sm" ? "sm" : "md"].classes,
    KAESO_TAG_VARIANTS.variant[fixed ? "soft" : "raised"].classes,
    fixed ? "forced-colors:outline forced-colors:-outline-offset-1" : "pe-2",
  );

/** A chip's cross. A finger gets the chip's end and the full height, never the name beside it. */
export const chipCross = (size: InputSize) =>
  cn(
    "relative inline-flex shrink-0 items-center justify-center rounded-pill text-fg-tertiary transition-control chip-tap coarse:w-32 hover:bg-fill-2 hover:text-fg",
    size === "sm" ? "size-20" : "size-24",
  );
