import { forwardRef, type HTMLAttributes } from "react";
import { cn } from "../../utils/cn.js";
import { KAESO_SPINNER_VARIANTS, Spinner, useDelayedLoading } from "./loader.js";
import { useUiText } from "../../i18n/context.js";

export const KAESO_LOADER_VARIANTS = {
  size: KAESO_SPINNER_VARIANTS.size,
  tone: {
    secondary: { classes: "text-fg-secondary", description: "Secondary text (default)" },
    tertiary: { classes: "text-fg-tertiary", description: "Tertiary text, the quietest: a page loading" },
    current: { classes: "", description: "The text color around it" },
  },
} as const;
export const KAESO_LOADER_DEFAULT_VARIANTS = { size: "sm", tone: "secondary" } as const;

export type LoaderSize = keyof typeof KAESO_LOADER_VARIANTS.size;
/** @deprecated The next minor release removes it with `tone`. */
export type LoaderTone = keyof typeof KAESO_LOADER_VARIANTS.tone;

export interface LoaderProps extends HTMLAttributes<HTMLSpanElement> {
  size?: LoaderSize | undefined;
  /** @deprecated The next minor release removes it; leave it out, a loader has the color of secondary text. */
  tone?: LoaderTone | undefined;
  label?: string | undefined;
  hideLabel?: boolean | undefined;
  loading?: boolean | undefined;
  delay?: boolean | number | undefined;
  minDuration?: number | undefined;
}

export const Loader = forwardRef<HTMLSpanElement, LoaderProps>(function Loader(
  { size = "sm", tone, label, hideLabel, loading = true, delay, minDuration, className, ...props },
  ref,
) {
  const t = useUiText();
  const shown = useDelayedLoading(loading, delay === false ? 0 : delay === true ? undefined : delay, minDuration ?? (delay === false ? 0 : undefined));
  const words = label && !hideLabel;
  // Beside words it stands on their first line, however many follow; the two large ones are taller than a line.
  const onLine = words && size !== "lg" && size !== "xl";
  return (
    <span
      ref={ref}
      role="status"
      className={cn("inline-flex max-w-full text-body", KAESO_LOADER_VARIANTS.tone[tone ?? "secondary"].classes, className)}
      {...props}
    >
      <span aria-hidden className={cn("flex min-w-0 gap-8", !onLine && "items-center", !shown ? "invisible" : delay !== false && "show-gently")}>
        {onLine ? (
          <span className="flex h-lh shrink-0 items-center">
            <Spinner size={size} />
          </span>
        ) : (
          <Spinner size={size} />
        )}
        {words && <span className="min-w-0 wrap-break-word">{label}</span>}
      </span>
      <span className="sr-only">{shown ? (label ?? t("loader.loading", "Loading")) : ""}</span>
    </span>
  );
});
Loader.displayName = "Loader";
