import { forwardRef, type ReactNode } from "react";
import { cn } from "../../utils/cn.js";
import { devWarn } from "../../utils/dev.js";
import { Icon, type IconData } from "../icon/icon.js";
import { TruncatedText } from "../text/truncated.js";

// What needs a look is heavier than what doesn't: a state never leads its row, so only these two are medium.
export const KAESO_STATUS_VARIANTS = {
  tone: {
    success: {
      classes: "text-success-text",
      description: "It is up, or it worked, where that was in doubt; in a list the state its rows should have is neutral",
    },
    warning: { classes: "font-medium text-warning-text", description: "Look at it soon: signed out, expiring, degraded" },
    danger: { classes: "font-medium text-danger-text", description: "It failed, or it is down" },
    info: { classes: "text-info-text", description: "It is under way: waiting, running, updating" },
    neutral: { classes: "text-fg-secondary", description: "As it should be among others of its kind, or off on purpose (default)" },
  },
} as const;
export const KAESO_STATUS_DEFAULT_VARIANTS = { tone: "neutral" } as const;

export interface StatusProps {
  tone?: keyof typeof KAESO_STATUS_VARIANTS.tone | undefined;
  children?: ReactNode | undefined;
  size?: "sm" | "md" | undefined;
  icon?: IconData | undefined;
  hint?: ReactNode | undefined;
  wrap?: boolean | undefined;
  className?: string | undefined;
}

export const Status = forwardRef<HTMLSpanElement, StatusProps>(function Status(
  { tone = "neutral", children, size = "md", icon, hint, wrap = false, className },
  ref,
) {
  if (children === undefined || children === null || children === "")
    devWarn("Status: a status is a word in its color; pass the word as children (it renders nothing without one).");
  return (
    <span
      ref={ref}
      className={cn(
        "inline-flex max-w-full shrink-0 items-center gap-6",
        size === "md" ? "text-body" : "text-small",
        KAESO_STATUS_VARIANTS.tone[tone].classes,
        className,
      )}
    >
      {icon && <Icon icon={icon} size={size === "sm" ? "xs" : "sm"} />}
      <TruncatedText hint={hint} wrap={wrap} className={cn(wrap && "min-w-0 wrap-break-word")}>
        {children}
      </TruncatedText>
    </span>
  );
});
Status.displayName = "Status";
