import { forwardRef } from "react";
import { FilterField, type FilterFieldProps } from "../sidebar/sidebar-filter.js";

// A component of its own, so an app loads it with the area whose pages it filters and not with the rail.
export const KAESO_APP_SIDEBAR_FILTER_VARIANTS = {
  size: { md: { classes: "gap-8 pl-8", description: "As wide as the panel's rows, its icon on their line (default)" } },
} as const;
export const KAESO_APP_SIDEBAR_FILTER_DEFAULT_VARIANTS = { size: "md" } as const;

export type AppSidebarFilterProps = Omit<FilterFieldProps, "className">;

export const AppSidebarFilter = forwardRef<HTMLInputElement, AppSidebarFilterProps>(function AppSidebarFilter(props, ref) {
  return (
    <div className="shrink-0 px-8 pb-8">
      <FilterField ref={ref} {...props} className={KAESO_APP_SIDEBAR_FILTER_VARIANTS.size.md.classes} />
    </div>
  );
});
AppSidebarFilter.displayName = "AppSidebarFilter";
