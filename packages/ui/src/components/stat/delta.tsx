import { forwardRef } from "react";
import { cn } from "@logicplanes/taso/utils";
import { RollingNumber } from "./rolling-number.js";
import { type UiText, useLocale, useUiText } from "@logicplanes/taso/i18n";

export const KAESO_DELTA_VARIANTS = {
  tone: {
    better: { classes: "text-success-text", description: "The change goes the way people want" },
    worse: { classes: "text-danger-text", description: "The change goes the wrong way" },
    flat: { classes: "text-fg-secondary", description: "No change, or a change with no better side" },
  },
} as const;
export const KAESO_DELTA_DEFAULT_VARIANTS = {} as const;

export function deltaLabel(v: number, t: UiText, locale: string): string {
  const pct = Math.abs(v) * 100;
  const digits = pct >= 10 || pct === 0 ? 0 : 1;
  const shown = new Intl.NumberFormat(locale === "en" ? "en-US" : locale, {
    minimumFractionDigits: digits,
    maximumFractionDigits: digits,
    useGrouping: false,
  }).format(digits ? Number(pct.toFixed(1)) : Math.round(pct));
  // Only what fell to nothing fell by 100%.
  const most = v < 0 && v > -1 && Math.round(pct) === 100;
  return `${v > 0 ? "↑" : v < 0 ? "↓" : ""}${t("statTile.percent", "{value}%", { value: most ? ">99" : shown })}`;
}

/** A share's change in percentage points: "↓0.03 pt" where 0.63% became 0.6%. */
export function pointsLabel(v: number, t: UiText, locale: string): string {
  const points = Math.abs(v) * 100;
  const shown = new Intl.NumberFormat(locale === "en" ? "en-US" : locale, { maximumFractionDigits: points >= 1 ? 1 : 2, useGrouping: false }).format(points);
  return `${v > 0 ? "↑" : v < 0 ? "↓" : ""}${t("statTile.points", "{value} pt", { value: shown })}`;
}

/** A change as `Delta` writes it, for a sentence or a tooltip. */
export const changeLabel = ({ value, unit }: { value: number; unit?: "percent" | "points" | undefined }, t: UiText, locale: string) =>
  (unit === "points" ? pointsLabel : deltaLabel)(value, t, locale);

export interface DeltaProps {
  /** The change as a share: 0.16 for 16% more, -0.04 for 4% less. With `unit="points"`, the difference of two shares. */
  value: number;
  /** `points` writes the change of a share, such as an error rate, in percentage points; a percentage of a percentage is misread. */
  unit?: "percent" | "points" | undefined;
  /** Which direction is good; `none` when neither is, so the change reads as neutral. */
  better?: "up" | "down" | "none" | undefined;
  className?: string | undefined;
}

/** A change written as text, "↑16%", in green or red only when one direction is better, and said in words for screen readers. */
export const Delta = forwardRef<HTMLSpanElement, DeltaProps>(function Delta({ value, unit = "percent", better = "up", className }, ref) {
  const t = useUiText();
  const locale = useLocale();
  const good = value === 0 || !Number.isFinite(value) || better === "none" ? undefined : value > 0 === (better === "up");
  const tone = good === undefined ? "flat" : good ? "better" : "worse";
  return (
    <span
      ref={ref}
      className={cn("inline-flex shrink-0 items-center text-small font-medium whitespace-nowrap tabular", KAESO_DELTA_VARIANTS.tone[tone].classes, className)}
    >
      <RollingNumber value={changeLabel({ value, unit }, t, locale)} />
      {good !== undefined && <span className="sr-only"> {good ? t("statTile.better", "better") : t("statTile.worse", "worse")}</span>}
    </span>
  );
});
Delta.displayName = "Delta";
