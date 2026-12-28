import { forwardRef, type ReactNode } from "react";
import { cn } from "../../utils/cn.js";
import { useUiText } from "../../i18n/context.js";
import { useFormatters } from "../../i18n/formatters.js";
import { MeterGauge } from "./gauge.js";
import { meterColor, meterState } from "./state.js";
import { TruncatedText } from "../text/truncated.js";
import { Tooltip } from "../tooltip/tooltip.js";

export const KAESO_METER_VARIANTS = {
  tone: {
    auto: {
      classes: "",
      description:
        "Series 1 until 80%, amber (series 2) after, danger at the limit, or still amber where the limit only alerts; the bar alone carries the color, and the value steps up to the text color (default)",
    },
    neutral: { classes: "bg-fg-secondary forced-line", description: "A plain share, where more is neither good nor bad" },
  },
  shape: {
    bar: { classes: "", description: "A 6px bar under its label and value, cut square like a plate (default)" },
    gauge: { classes: "w-180", description: "Deprecated: a 180px half circle with the value in its middle" },
  },
} as const;
export const KAESO_METER_DEFAULT_VARIANTS = { tone: "auto", shape: "bar" } as const;

export interface MeterProps {
  value: number;
  label?: ReactNode | undefined;
  valueLabel?: ReactNode | undefined;
  valueText?: string | undefined;
  caption?: ReactNode | undefined;
  thresholds?: number[] | undefined;
  hard?: boolean | undefined;
  tone?: keyof typeof KAESO_METER_VARIANTS.tone | undefined;
  /** @deprecated The next minor release removes it with the `gauge`; the bar says the same in less room. */
  shape?: keyof typeof KAESO_METER_VARIANTS.shape | undefined;
  leading?: ReactNode | undefined;
  trailing?: ReactNode | undefined;
  "aria-label"?: string | undefined;
  className?: string | undefined;
}

function BarHead({
  label,
  valueLabel,
  leading,
  trailing,
  strong,
}: Pick<MeterProps, "label" | "valueLabel" | "leading" | "trailing"> & { strong?: boolean | undefined }) {
  if (!label && !valueLabel) return null;
  return (
    <div className="flex items-baseline justify-between gap-12">
      <span className="flex min-w-0 items-center gap-8 text-body font-medium text-fg">
        {leading}
        {/* What isn't plain text cuts itself off, and keeps the room a finger needs around a link. */}
        {typeof label === "string" ? <TruncatedText className="min-w-0">{label}</TruncatedText> : label}
        {trailing}
      </span>
      {valueLabel && <span className={cn("shrink-0 text-body tabular", strong ? "text-fg" : "text-fg-secondary")}>{valueLabel}</span>}
    </div>
  );
}

export const Meter = forwardRef<HTMLDivElement, MeterProps>(function Meter(
  {
    value: given,
    label,
    valueLabel,
    valueText,
    caption,
    thresholds,
    hard = true,
    tone = "auto",
    shape = "bar",
    leading,
    trailing,
    className,
    "aria-label": ariaLabel,
  },
  ref,
) {
  const t = useUiText();
  const { formatPercent } = useFormatters();
  const name = ariaLabel ?? (typeof label === "string" ? label : undefined);
  if (shape === "gauge") {
    return (
      <MeterGauge
        ref={ref}
        value={given}
        label={label}
        valueLabel={valueLabel}
        valueText={valueText}
        className={className}
        {...(thresholds ? { thresholds } : {})}
        {...(name ? { "aria-label": name } : {})}
      />
    );
  }
  const known = Number.isFinite(given);
  const value = known ? Math.max(0, given) : 0;
  const now = Math.round(value * 100);
  const state = tone === "auto" ? meterState(value) : "under";
  const alerts = [...new Set(thresholds)].sort((a, b) => a - b);
  // A gap for each alert parts the track; the bar runs over those it has passed, so only the ones still to come show.
  const ends = [...alerts.filter((alert) => alert > 0 && alert < 1), 1];
  const said = [
    valueText ?? (typeof valueLabel === "string" ? valueLabel : known ? formatPercent(value, 0) : t("meter.noData", "No data")),
    state === "reached" ? t("meter.overLimit", "limit reached") : state === "near" ? t("meter.nearLimit", "near the limit") : "",
  ];
  const bar = (
    <div
      role="meter"
      aria-valuemin={0}
      aria-valuemax={Math.max(100, now)}
      aria-valuenow={now}
      aria-valuetext={said.filter(Boolean).join(", ")}
      aria-label={name}
      // Six pixels are little to point at.
      {...(alerts.length > 0 ? { className: "-my-8 py-8" } : {})}
    >
      <div className="relative flex h-6 gap-2 overflow-hidden rounded-bar">
        {ends.map((end, i) => (
          <span key={end} className="bar-track forced-colors:outline forced-colors:-outline-offset-1" style={{ flex: `${end - (ends[i - 1] ?? 0)} 0 0` }} />
        ))}
        <span
          className={cn(
            "absolute inset-y-0 width-motion",
            value > 0 && "min-w-2",
            tone === "auto" ? cn("data-mark", meterColor(value, hard)) : KAESO_METER_VARIANTS.tone.neutral.classes,
          )}
          style={{ width: `${Math.min(1, value) * 100}%` }}
        />
      </div>
    </div>
  );
  return (
    <div ref={ref} className={cn("flex flex-col gap-8", className)}>
      <BarHead label={label} valueLabel={valueLabel} leading={leading} trailing={trailing} strong={state !== "under"} />
      {alerts.length > 0 ? (
        <Tooltip
          content={t("meter.alertsAt", "Alerts at {list}", {
            list: alerts.map((alert) => formatPercent(alert, 0)).join(t("meter.listSeparator", ", ")),
          })}
        >
          {bar}
        </Tooltip>
      ) : (
        bar
      )}
      {caption && <span className={cn("text-small", state === "reached" ? "text-fg" : "text-fg-secondary")}>{caption}</span>}
    </div>
  );
});
Meter.displayName = "Meter";

export const KAESO_PROGRESS_VARIANTS = {
  kind: {
    determinate: { classes: "", description: "A 6px bar with a known amount, cut square like a plate" },
    indeterminate: { classes: "", description: "The same bar with a piece running along it, while the amount isn't known" },
  },
} as const;
export const KAESO_PROGRESS_DEFAULT_VARIANTS = { kind: "determinate" } as const;

export interface ProgressProps {
  value?: number | undefined;
  label?: ReactNode | undefined;
  valueLabel?: ReactNode | undefined;
  "aria-label"?: string | undefined;
  className?: string | undefined;
}

export const Progress = forwardRef<HTMLDivElement, ProgressProps>(function Progress({ value, label, valueLabel, className, "aria-label": ariaLabel }, ref) {
  const done = value === undefined ? undefined : Math.max(0, Math.min(1, value));
  return (
    <div ref={ref} className={cn("flex w-full flex-col gap-8", className)}>
      <BarHead label={label} valueLabel={valueLabel} />
      <div
        role="progressbar"
        aria-label={ariaLabel ?? (typeof label === "string" ? label : undefined)}
        aria-valuemin={0}
        aria-valuemax={100}
        {...(done !== undefined ? { "aria-valuenow": Math.round(done * 100) } : {})}
        {...(typeof valueLabel === "string" ? { "aria-valuetext": valueLabel } : {})}
        className="relative h-6 overflow-hidden rounded-bar bar-track forced-colors:outline forced-colors:-outline-offset-1"
      >
        {done === undefined ? (
          <span className="absolute inset-y-0 w-1/3 animate-indeterminate bg-fg-secondary forced-line" />
        ) : (
          <span className="block h-full bg-fg-secondary width-motion forced-line" style={{ width: `${done * 100}%` }} />
        )}
      </div>
    </div>
  );
});
Progress.displayName = "Progress";
