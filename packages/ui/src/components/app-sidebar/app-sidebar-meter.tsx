import { forwardRef, type Ref } from "react";
import { cn } from "../../utils/cn.js";
import { useLinkComponent } from "../../utils/link-provider.js";
import { Tooltip } from "../tooltip/tooltip.js";

const ringTone = (value: number) => (value >= 1 ? "var(--k-danger)" : value >= 0.8 ? "var(--k-viz-2)" : "var(--k-viz-1)");

export interface AppSidebarMeterProps {
  /** The share used, 0 to 1; 1 and more is over. */
  value: number;
  /** What is measured, such as "December budget". */
  label: string;
  /** The value as shown in the tooltip, such as "36%". */
  valueLabel: string;
  /** The value as a screen reader says it, with the amounts, such as "36%, $32.40 of $90.00". */
  valueText: string;
  /** Where it leads, such as the limits page. */
  href?: string | undefined;
  className?: string | undefined;
  "data-force"?: string | undefined;
}

/** A share of a limit in the rail, such as the month's spend against its budget: a 16px ring in a 32px circle, what it measures and the share in its tooltip. The ring turns amber from 80% and red at 100%. A module of its own, so an app can load it after the first page. */
export const AppSidebarMeter = forwardRef<HTMLElement, AppSidebarMeterProps>(function AppSidebarMeter(
  { value, label, valueLabel, valueText, href, className, "data-force": force },
  ref,
) {
  const LinkComp = useLinkComponent();
  const share = Number.isFinite(value) ? Math.max(0, Math.min(1, value)) : 0;
  const inner = (
    <>
      <svg aria-hidden width={16} height={16} viewBox="0 0 16 16" className="block shrink-0 -rotate-90 data-mark">
        <circle cx={8} cy={8} r={6} fill="none" stroke="var(--k-fill-3)" strokeWidth={2.5} />
        {share > 0 && (
          <circle
            cx={8}
            cy={8}
            r={6}
            fill="none"
            stroke={ringTone(value)}
            strokeWidth={2.5}
            pathLength={100}
            strokeDasharray={`${Math.max(1, share * 100)} 100`}
            strokeLinecap="butt"
          />
        )}
      </svg>
      <span className="sr-only">{`${label}, ${valueText}`}</span>
    </>
  );
  const common = {
    className: cn(
      "relative inline-flex size-32 shrink-0 items-center justify-center rounded-pill transition-control",
      href && "cursor-pointer press-scale tap-target hover:bg-fill-2 active:bg-fill-3 focus-ring",
      className,
    ),
    ...(force ? { "data-force": force } : {}),
  };
  const el = href ? (
    <LinkComp ref={ref as Ref<HTMLAnchorElement>} href={href} {...common}>
      {inner}
    </LinkComp>
  ) : (
    <div ref={ref as Ref<HTMLDivElement>} {...common}>
      {inner}
    </div>
  );
  return (
    <Tooltip content={`${label} ${valueLabel}`} side="right">
      {el}
    </Tooltip>
  );
});
AppSidebarMeter.displayName = "AppSidebarMeter";
