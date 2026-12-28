import { forwardRef, type SVGAttributes } from "react";
import { cn } from "../../utils/cn.js";

export const KAESO_SPINNER_VARIANTS = {
  size: {
    xs: { classes: "size-14", description: "14px: beside small text, in xs controls" },
    sm: { classes: "size-16", description: "16px: beside words, in controls (default)" },
    md: { classes: "size-20", description: "20px: in xl controls" },
    lg: { classes: "size-24", description: "24px: alone, for a page or an area" },
    /** @deprecated The next minor release removes it; `lg` is for a page. */
    xl: { classes: "size-32", description: "Deprecated: goes with the next minor release. 32px; `lg` is for a page" },
  },
} as const;
export const KAESO_SPINNER_DEFAULT_VARIANTS = { size: "sm" } as const;

export type SpinnerSize = keyof typeof KAESO_SPINNER_VARIANTS.size;

export interface SpinnerProps extends Omit<SVGAttributes<SVGSVGElement>, "children"> {
  size?: SpinnerSize | undefined;
  /** @deprecated The next minor release removes it; a spinner on its own is a `Loader`, which screen readers hear. */
  label?: string | undefined;
}

export const Spinner = forwardRef<SVGSVGElement, SpinnerProps>(function Spinner({ size = "sm", label, className, ...props }, ref) {
  return (
    <svg
      ref={ref}
      viewBox="0 0 16 16"
      className={cn("k-spinner shrink-0", KAESO_SPINNER_VARIANTS.size[size].classes, className)}
      {...(label ? { role: "status", "aria-label": label } : { "aria-hidden": true })}
      {...props}
    >
      <path className="k-spinner-route" d="M9.931 2.056A6.25 6.25 0 0 1 14.113 9.299" />
      <path className="k-spinner-route" d="M9.931 2.056A6.25 6.25 0 0 1 14.113 9.299" />
      <path className="k-spinner-route" d="M9.931 2.056A6.25 6.25 0 0 1 14.113 9.299" />
    </svg>
  );
});
Spinner.displayName = "Spinner";

export { useDelayedLoading } from "../../hooks/use-delayed-loading.js";
