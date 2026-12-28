import { forwardRef } from "react";
import { KAESO_TOOLBAR_VARIANTS, Toolbar, type ToolbarProps } from "../toolbar/toolbar.js";

/** @deprecated The next minor release removes it with `FilterRow`; use `KAESO_TOOLBAR_VARIANTS`. */
export const KAESO_FILTER_ROW_VARIANTS = { size: KAESO_TOOLBAR_VARIANTS.size } as const;
/** @deprecated The next minor release removes it with `FilterRow`; use `KAESO_TOOLBAR_DEFAULT_VARIANTS`. */
export const KAESO_FILTER_ROW_DEFAULT_VARIANTS = { size: "md" } as const;

/** @deprecated The next minor release removes it with `FilterRow`; use `ToolbarProps`. */
export interface FilterRowProps extends Omit<ToolbarProps, "aria-label" | "end" | "overflow"> {
  "aria-label"?: string | undefined;
  filtersLabel?: string | undefined;
}

/** @deprecated The next minor release removes it; `Toolbar` takes the same `tabs`, filters and `action`, and its name as `aria-label`. */
export const FilterRow = forwardRef<HTMLDivElement, FilterRowProps>(function FilterRow({ filtersLabel, "aria-label": label = filtersLabel, ...props }, ref) {
  return <Toolbar ref={ref} aria-label={label} {...props} />;
});
FilterRow.displayName = "FilterRow";
