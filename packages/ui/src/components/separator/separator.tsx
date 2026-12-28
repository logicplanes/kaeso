import { forwardRef, type HTMLAttributes, type ReactNode } from "react";
import { cn } from "../../utils/cn.js";

export const KAESO_SEPARATOR_VARIANTS = {
  orientation: {
    horizontal: { classes: "h-1 w-full", description: "A 1px line across" },
    vertical: { classes: "w-1 self-stretch", description: "A 1px line down" },
  },
  tone: {
    subtle: { classes: "bg-line-subtle", description: "Between the parts of one thing (default)" },
    default: { classes: "bg-line", description: "Between regions that tone and space cannot separate" },
    /** @deprecated The next minor release removes it; `default` is the line between regions. */
    strong: { classes: "bg-line-strong", description: "Deprecated: goes with the next minor release. Darker than `default`" },
    marker: { classes: "bg-fg-tertiary", description: "A list item's short hairline marker, as kaeso.app's articles draw it" },
    ink: {
      classes: "bg-fg",
      description: "A quotation's rule: kaeso.app's blockquote stands behind a line in the text colour, 2px wide when vertical",
    },
  },
} as const;
export const KAESO_SEPARATOR_DEFAULT_VARIANTS = { orientation: "horizontal", tone: "subtle" } as const;

export interface SeparatorProps extends HTMLAttributes<HTMLDivElement> {
  orientation?: keyof typeof KAESO_SEPARATOR_VARIANTS.orientation | undefined;
  tone?: keyof typeof KAESO_SEPARATOR_VARIANTS.tone | undefined;
  label?: ReactNode | undefined;
}

export const Separator = forwardRef<HTMLDivElement, SeparatorProps>(function Separator(
  { orientation = "horizontal", tone = "subtle", label, className, ...props },
  ref,
) {
  if (label && orientation === "horizontal") {
    const line = cn("h-1 min-w-20 flex-1 forced-line", KAESO_SEPARATOR_VARIANTS.tone[tone].classes);
    return (
      <div ref={ref} className={cn("flex w-full items-center gap-12", className)} {...props}>
        <span role="separator" aria-orientation="horizontal" className={line} />
        <span className="min-w-0 text-center text-small text-pretty wrap-anywhere text-fg-secondary">{label}</span>
        <span aria-hidden className={line} />
      </div>
    );
  }
  return (
    <div
      ref={ref}
      role="separator"
      aria-orientation={orientation}
      // A mark on a quotation or a list item: it parts nothing, so nothing is read out.
      aria-hidden={tone === "ink" || tone === "marker" || undefined}
      className={cn(
        "shrink-0 forced-line",
        KAESO_SEPARATOR_VARIANTS.orientation[orientation].classes,
        tone === "ink" && orientation === "vertical" && "w-2",
        KAESO_SEPARATOR_VARIANTS.tone[tone].classes,
        className,
      )}
      {...props}
    />
  );
});
Separator.displayName = "Separator";
