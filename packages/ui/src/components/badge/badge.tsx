import { forwardRef, type HTMLAttributes, type ReactNode } from "react";
import { cn } from "../../utils/cn.js";
import { figures } from "../../utils/figures.js";
import { TruncatedText } from "../text/truncated.js";

export const KAESO_BADGE_VARIANTS = {
  tone: {
    neutral: { classes: "bg-fill-2 mark-fill text-fg-secondary", description: "What kind it is, or whose (default)" },
    success: { classes: "bg-success-tint text-success-text", description: "It worked, or it is on" },
    warning: { classes: "bg-warning-tint text-warning-text", description: "Look at it soon" },
    danger: { classes: "bg-danger-tint text-danger-text", description: "It failed, or it is lost" },
    info: { classes: "bg-info-tint text-info-text", description: "News: new, planned or running" },
    /** @deprecated The next minor release removes it; `neutral` for a word, `Text` for a figure. */
    outline: { classes: "bg-transparent text-fg-secondary shadow-ring", description: "Deprecated: goes with the next minor release. A ring only" },
    /** @deprecated The next minor release removes it; `info` for what is new. */
    ink: { classes: "bg-ink text-on-ink", description: "Deprecated: goes with the next minor release. Inverted" },
  },
} as const;
export const KAESO_BADGE_DEFAULT_VARIANTS = { tone: "neutral" } as const;

export interface BadgeProps extends HTMLAttributes<HTMLSpanElement> {
  tone?: keyof typeof KAESO_BADGE_VARIANTS.tone | undefined;
  shrink?: boolean | undefined;
  hint?: ReactNode | undefined;
  children: ReactNode;
}

export const Badge = forwardRef<HTMLSpanElement, BadgeProps>(function Badge({ tone = "neutral", shrink = false, className, children, ...props }, ref) {
  return (
    <TruncatedText
      ref={ref}
      {...(shrink ? { "data-badge-shrink": "" } : {})}
      className={cn(
        "inline-block h-22 max-w-full min-w-0 rounded-code px-8 py-3 align-middle text-caption font-medium focus-ring-inset",
        shrink ? "shrink" : "shrink-0",
        figures(children),
        "forced-colors:outline forced-colors:-outline-offset-1",
        KAESO_BADGE_VARIANTS.tone[tone].classes,
        className,
      )}
      {...props}
    >
      {children}
    </TruncatedText>
  );
});
Badge.displayName = "Badge";
