import { forwardRef, type HTMLAttributes, type KeyboardEvent, type ReactNode } from "react";
import { useCompact } from "../../hooks/use-phone.js";
import { cn } from "../../utils/cn.js";
import { useGutterPadded, useInset } from "../../utils/inset.js";
import { arrowFocus } from "../../utils/arrow-focus.js";
import { useUiText } from "../../i18n/context.js";

export const KAESO_FILTER_ROW_VARIANTS = {
  size: {
    md: {
      classes: "px-gutter py-8",
      description: "Under a page header on an edge-to-edge page: the gutter at its sides, 48px tall on one line like a toolbar",
    },
    inset: {
      classes: "pt-16 pb-16",
      description: "In a settings column: 24px under the header (with the column's 8px), 16px above the list or table (chosen automatically)",
    },
  },
} as const;
export const KAESO_FILTER_ROW_DEFAULT_VARIANTS = { size: "md" } as const;

export interface FilterRowProps extends Omit<HTMLAttributes<HTMLDivElement>, "children"> {
  tabs?: ReactNode | undefined;
  children?: ReactNode | undefined;
  filtersLabel?: string | undefined;
  size?: keyof typeof KAESO_FILTER_ROW_VARIANTS.size | undefined;
}

export const FilterRow = forwardRef<HTMLDivElement, FilterRowProps>(function FilterRow(
  { tabs, children, filtersLabel, size: sizeProp, className, ...props },
  ref,
) {
  const inset = useInset();
  const phone = useCompact();
  // On a phone a settings page's lists and their controls run to its edges, so its own padding is theirs.
  const padded = useGutterPadded() && phone;
  const t = useUiText();
  const size = sizeProp ?? (inset || padded ? "inset" : "md");
  return (
    <div
      ref={ref}
      className={cn("flex min-w-0 shrink-0 flex-wrap items-center justify-between gap-x-16 gap-y-12", KAESO_FILTER_ROW_VARIANTS.size[size].classes, className)}
      {...props}
    >
      {tabs && <div className="flex max-w-full min-w-0">{tabs}</div>}
      {children && (
        <div
          role="toolbar"
          aria-label={filtersLabel ?? t("filterRow.filters", "Filters")}
          aria-orientation="horizontal"
          className="phone-controls-soft flex max-w-full min-w-0 flex-wrap items-center gap-8 max-sm:w-full"
          onKeyDown={(e: KeyboardEvent<HTMLDivElement>) => arrowFocus(e, { byItem: true })}
        >
          {children}
        </div>
      )}
    </div>
  );
});
FilterRow.displayName = "FilterRow";
