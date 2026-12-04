import { createContext, forwardRef, useContext, type ReactNode } from "react";
import { cn } from "../../utils/cn.js";
import { useGutterPadded, useInset } from "../../utils/inset.js";
import { Icon, type IconData } from "../icon/icon.js";

export const KAESO_EMPTY_VARIANTS = {
  size: {
    lg: {
      classes: "min-h-full py-32",
      description: "A page with nothing in it: centred, two fifths of the way down the page under its header (default)",
    },
    md: { classes: "min-h-full py-24", description: "A section, a sheet or a dialog step: centred, two fifths of the way down a sheet" },
    sm: { classes: "py-16", description: "A card, a dashboard cell or a sheet's tab: centred in it" },
    compact: { classes: "py-32", description: "Inside tables and lists: one short statement, centred in the row" },
  },
  tone: {
    neutral: { classes: "", description: "Something is absent: nothing yet, nothing matches, nothing to see (default)" },
    error: { classes: "", description: "Something couldn't load: what happened and a way to try again, announced as an alert" },
  },
} as const;
export const KAESO_EMPTY_DEFAULT_VARIANTS = { size: "lg", tone: "neutral" } as const;

type Size = keyof typeof KAESO_EMPTY_VARIANTS.size;
const GAP: Record<Size, string> = { lg: "gap-20", md: "gap-16", sm: "gap-12", compact: "gap-8" };
const TITLE: Record<Size, string> = { lg: "text-title", md: "text-title-sm", sm: "text-body font-medium", compact: "text-body font-medium" };
const TEXT: Record<Size, string> = { lg: "gap-8", md: "gap-6", sm: "gap-2", compact: "gap-2" };
const DESCRIPTION: Record<Size, string> = { lg: "text-body", md: "text-body", sm: "text-small", compact: "text-small" };

/** Inside a list or table's faint rows (`Ghost`): the message keeps a section's size and no icon. */
export const InGhost = createContext(false);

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
  { title, description, actions, icon, size: asked = "lg", tone = "neutral", children, className },
  ref,
) {
  const inset = useInset();
  const padded = useGutterPadded();
  const ghost = useContext(InGhost);
  const size = ghost ? "md" : asked;
  const error = tone === "error";
  return (
    <div
      ref={ref}
      {...(error ? { role: "alert" } : {})}
      className={cn(
        "flex flex-col items-center text-center optical-centre",
        ghost ? "py-24" : KAESO_EMPTY_VARIANTS.size[size].classes,
        inset ? "px-20" : !padded && "px-gutter",
        className,
      )}
    >
      <div className={cn("flex flex-col items-center", GAP[size])}>
        {icon && !ghost && (size === "lg" || size === "md") && (
          <span aria-hidden className={cn("flex", error ? "text-danger-text" : "text-fg-tertiary")}>
            <Icon icon={icon} size={size === "lg" ? "xl" : "lg"} />
          </span>
        )}
        <div className={cn("flex flex-col items-center", TEXT[size])}>
          <h2 className={cn("font-semibold text-balance text-fg", TITLE[size])}>{title}</h2>
          {description && <p className={cn("max-w-400 text-pretty text-fg-secondary", DESCRIPTION[size])}>{description}</p>}
        </div>
        {actions && <div className={cn("flex flex-wrap items-center justify-center", size === "compact" ? "gap-8" : "gap-x-16 gap-y-8")}>{actions}</div>}
        {children}
      </div>
    </div>
  );
});
Empty.displayName = "Empty";
