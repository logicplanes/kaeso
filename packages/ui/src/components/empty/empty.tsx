import { forwardRef, type ReactNode } from "react";
import { cn } from "../../utils/cn.js";
import { useGutterPadded, useInset } from "../../utils/inset.js";
import { Icon, type IconData } from "../icon/icon.js";

export const KAESO_EMPTY_VARIANTS = {
  size: {
    lg: {
      classes: "items-start pt-40 pb-48 gap-20 text-start",
      description: "A page with nothing in it: hung from the page's gutter, under its header (default)",
    },
    md: { classes: "items-start py-32 gap-16 text-start", description: "A section of a page or a dialog step: hung from the section's gutter" },
    sm: { classes: "items-start py-16 gap-12 text-start", description: "A card, a dashboard cell or a sheet: at the top, on the card's text edge" },
    compact: { classes: "items-center py-32 gap-8 text-center", description: "Inside tables and lists: one short statement, centered in the row" },
  },
  tone: {
    neutral: { classes: "", description: "Something is absent: nothing yet, nothing matches, nothing to see (default)" },
    error: { classes: "", description: "Something couldn't load: what happened and a way to try again, announced as an alert" },
  },
} as const;
export const KAESO_EMPTY_DEFAULT_VARIANTS = { size: "lg", tone: "neutral" } as const;

type Size = keyof typeof KAESO_EMPTY_VARIANTS.size;
const TITLE: Record<Size, string> = { lg: "text-title", md: "text-title-sm", sm: "text-body font-medium", compact: "text-body font-medium" };
const TEXT: Record<Size, string> = { lg: "gap-8", md: "gap-6", sm: "gap-2", compact: "items-center gap-2" };
const DESCRIPTION: Record<Size, string> = { lg: "max-w-44ch text-body-lg", md: "max-w-44ch text-body", sm: "text-small", compact: "max-w-44ch text-small" };
const MARK: Record<Size, string> = { lg: "size-40", md: "size-36", sm: "", compact: "" };
const ACTIONS: Record<Size, string> = { lg: "gap-x-16 gap-y-8", md: "gap-x-16 gap-y-8", sm: "gap-x-12 gap-y-8", compact: "justify-center gap-8" };

export interface EmptyProps {
  title: ReactNode;
  description?: ReactNode | undefined;
  actions?: ReactNode | undefined;
  icon?: IconData | undefined;
  size?: Size | undefined;
  tone?: keyof typeof KAESO_EMPTY_VARIANTS.tone | undefined;
  children?: ReactNode | undefined;
  className?: string | undefined;
}

export const Empty = forwardRef<HTMLDivElement, EmptyProps>(function Empty(
  { title, description, actions, icon, size = "lg", tone = "neutral", children, className },
  ref,
) {
  const inset = useInset();
  const padded = useGutterPadded();
  const error = tone === "error";
  const marked = !!icon && (size === "lg" || size === "md");
  return (
    <div
      ref={ref}
      {...(error ? { role: "alert" } : {})}
      className={cn("flex flex-col", KAESO_EMPTY_VARIANTS.size[size].classes, inset ? "px-20" : !padded && "px-gutter", className)}
    >
      {marked && (
        <span
          aria-hidden
          className={cn("flex shrink-0 items-center justify-center rounded-cell-lg bg-fill-1", MARK[size], error ? "text-danger-text" : "text-fg-secondary")}
        >
          <Icon icon={icon} size="lg" />
        </span>
      )}
      <div className={cn("flex flex-col", TEXT[size])}>
        <h2 className={cn("font-semibold text-balance text-fg", TITLE[size])}>{title}</h2>
        {description && <p className={cn("text-pretty text-fg-secondary", DESCRIPTION[size])}>{description}</p>}
      </div>
      {actions && <div className={cn("flex flex-wrap items-center", ACTIONS[size])}>{actions}</div>}
      {children}
    </div>
  );
});
Empty.displayName = "Empty";
