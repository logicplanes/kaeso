import { forwardRef, type CSSProperties, type HTMLAttributes } from "react";
import { cn } from "@logicplanes/taso/utils";

const BADGE = {
  20: { classes: "size-10", px: 10 },
  24: { classes: "size-12", px: 12 },
  28: { classes: "size-14", px: 14 },
  32: { classes: "size-14", px: 14 },
  40: { classes: "size-18", px: 18 },
} as const;

// The agent's icon as one filled shape with larger eyes: at 10px its lines would run together.
const HEAD =
  "M.7 9.75a7.3 7.3 0 0 1 14.6 0v1.45a4.4 4.4 0 0 1-4.4 4.4H5.1a4.4 4.4 0 0 1-4.4-4.4zM5.5 8.5a1.15 1.15 0 1 0 0 2.3 1.15 1.15 0 0 0 0-2.3zM10.5 8.5a1.15 1.15 0 1 0 0 2.3 1.15 1.15 0 0 0 0-2.3z";

export const AgentBadge = forwardRef<HTMLSpanElement, HTMLAttributes<HTMLSpanElement> & { size: keyof typeof BADGE }>(function AgentBadge(
  { size, className, children, ...props },
  ref,
) {
  const badge = BADGE[size];
  const centre = `${size - badge.px / 2}px`;
  return (
    <span ref={ref} {...props} className={cn("relative inline-flex shrink-0", className)}>
      <span
        className="flex cutout rounded-pill"
        style={{ "--k-cut-x-ltr": centre, "--k-cut-x-rtl": `${badge.px / 2}px`, "--k-cut-y": centre, "--k-cut-r": `${badge.px / 2 + 1}px` } as CSSProperties}
      >
        {children}
      </span>
      <svg viewBox="0 0 16 16" aria-hidden focusable="false" data-agent-badge="" className={cn("absolute end-0 bottom-0", badge.classes)}>
        <path d={HEAD} fill="currentColor" fillRule="evenodd" />
        <path d="M8 3.5V1.3" stroke="currentColor" strokeWidth={2.4} strokeLinecap="round" />
      </svg>
    </span>
  );
});
AgentBadge.displayName = "Avatar";
