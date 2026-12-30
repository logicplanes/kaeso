import { createContext, forwardRef, useContext, type ReactNode } from "react";
import { cn } from "../../utils/cn.js";
import { useGutterPadded, useInset, useRaised } from "../../utils/inset.js";
import { Icon, type IconData } from "../icon/icon.js";

export const KAESO_EMPTY_VARIANTS = {
  size: {
    lg: {
      classes: "min-h-full py-32",
      description: "A page with nothing in it: centred, two fifths of the way down the page under its header (default)",
    },
    md: { classes: "min-h-full py-24", description: "A whole sheet or a dialog step: centred, two fifths of the way down" },
    card: { classes: "min-h-240 py-24", description: "Where a settings page's list would be: a card, as tall on every page" },
    sm: { classes: "py-16", description: "Where a chart or another picture would be: centred in its room" },
    compact: { classes: "py-8", description: "A section, a card or a cell: one quiet line where its rows would be, with what is about the line at its end" },
  },
  tone: {
    neutral: { classes: "", description: "Something is absent: nothing yet, nothing matches, nothing to see (default)" },
    error: { classes: "", description: "Something couldn't load: what happened and a way to try again, announced as an alert" },
  },
} as const;
export const KAESO_EMPTY_DEFAULT_VARIANTS = { size: "lg", tone: "neutral" } as const;

type Size = keyof typeof KAESO_EMPTY_VARIANTS.size;
/** A card's words stand as a sheet's do. */
type Centred = Exclude<Size, "compact" | "card">;
const GAP: Record<Centred, string> = { lg: "gap-20", md: "gap-16", sm: "gap-12" };
const TITLE: Record<Centred, string> = {
  lg: "text-title font-semibold",
  md: "text-title-sm font-semibold",
  sm: "text-body font-medium",
};
const TEXT: Record<Centred, string> = { lg: "gap-8", md: "gap-6", sm: "gap-2" };

/** What the list or table around the message makes of it: words between a page's faint rows (`ghost`), or a card's one row (`row`). */
export const EmptyPlace = createContext<"ghost" | "row" | undefined>(undefined);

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
  const raised = useRaised();
  const padded = useGutterPadded();
  const place = useContext(EmptyPlace);
  const size = place === "ghost" ? "md" : place === "row" && asked !== "card" ? "compact" : asked;
  const error = tone === "error";
  const framed = size === "card" && !place;
  const alert = error ? { role: "alert" } : {};
  if (size === "compact")
    return (
      <div
        ref={ref}
        {...alert}
        className={cn(
          "flex flex-wrap items-center gap-x-16 gap-y-8",
          inset ? "min-h-48 px-20 py-10" : KAESO_EMPTY_VARIANTS.size.compact.classes,
          inset && !place && !raised && "rounded-group bg-raised shadow-xs",
          !inset && !padded && !raised && "px-gutter",
          className,
        )}
      >
        <div className="min-w-0 flex-1 basis-160 wrap-anywhere">
          <p className={cn("text-body text-pretty", description || error ? "text-fg" : "text-fg-secondary")}>{title}</p>
          {description && <p className="text-small text-pretty text-fg-secondary">{description}</p>}
        </div>
        {actions && (
          <div data-line-end="" className="flex flex-wrap items-center gap-8">
            {actions}
          </div>
        )}
        {children && <div className="basis-full">{children}</div>}
      </div>
    );
  const like = size === "card" ? "md" : size;
  return (
    <div
      ref={ref}
      {...alert}
      data-framed={framed ? "" : undefined}
      className={cn(
        "flex flex-col items-center text-center",
        size === "card" ? "justify-center" : "optical-centre",
        place === "ghost" ? "py-24" : KAESO_EMPTY_VARIANTS.size[size].classes,
        framed && "rounded-group bg-raised shadow-xs",
        inset ? "px-20" : !padded && "px-gutter",
        className,
      )}
    >
      <div className={cn("flex max-w-full flex-col items-center", GAP[like])}>
        {icon && place !== "ghost" && size !== "sm" && (
          <span aria-hidden className={cn("flex", error ? "text-danger-text" : "text-fg-tertiary")}>
            <Icon icon={icon} size={size === "lg" ? "xl" : "lg"} />
          </span>
        )}
        <div className={cn("flex max-w-400 flex-col items-center text-balance wrap-anywhere", TEXT[like])}>
          <h2 className={cn("text-fg", TITLE[like])}>{title}</h2>
          {description && <p className={cn("text-fg-secondary", size === "sm" ? "text-small" : "text-body")}>{description}</p>}
        </div>
        {actions && <div className="flex flex-wrap items-center justify-center gap-x-16 gap-y-8">{actions}</div>}
        {children}
      </div>
    </div>
  );
});
Empty.displayName = "Empty";
