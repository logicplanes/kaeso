import { forwardRef, type Ref } from "react";
import { cn } from "../../utils/cn.js";
import { useLinkComponent } from "../../utils/link-provider.js";
import { Tooltip } from "../tooltip/tooltip.js";
import { Icon } from "../icon/icon.js";
import { icons } from "../../icons/vocabulary.js";
import { useSidebarLayout } from "./sidebar.js";

const ringTone = (value: number) => (value >= 1 ? "var(--k-danger)" : value >= 0.8 ? "var(--k-viz-2)" : "var(--k-viz-1)");

export interface SidebarMeterProps {
  /** The share used, 0 to 1; 1 and more is over. */
  value: number;
  /** What is measured, such as "December budget". */
  label: string;
  /** The value as shown, such as "36%". */
  valueLabel: string;
  /** The value as a screen reader says it, such as "$32.40 of $90.00". */
  valueText: string;
  /** Where the row leads, such as the limits page. */
  href?: string | undefined;
  className?: string | undefined;
  "data-force"?: string | undefined;
}

/** One compact pill for a sidebar's foot: a ring of the share used, what it measures, the percentage and, as a link, a chevron, in a full-radius hairline. Its own module, so an app can load it after the first page. */
export const SidebarMeter = forwardRef<HTMLElement, SidebarMeterProps>(function SidebarMeter(
  { value, label, valueLabel, valueText, href, className, "data-force": force },
  ref,
) {
  const { rail } = useSidebarLayout();
  const LinkComp = useLinkComponent();
  const share = Number.isFinite(value) ? Math.max(0, Math.min(1, value)) : 0;
  const ring = (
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
  );
  const classes = cn(
    "group/meter flex min-w-0 items-center gap-10 rounded-pill text-body text-fg shadow-ring transition-control",
    href && "cursor-pointer press-scale hover:bg-fill-1 active:bg-fill-2 focus-ring-inset",
    rail ? "mx-auto size-40 justify-center px-0" : "h-32 w-full pr-10 pl-10",
    className,
  );
  const inner = (
    <>
      {ring}
      {rail ? (
        <span className="sr-only">{`${label}, ${valueText}`}</span>
      ) : (
        <>
          <span className="min-w-0 flex-1 truncate">{label}</span>
          <span aria-hidden className="shrink-0 tabular text-fg-secondary">
            {valueLabel}
          </span>
          <span className="sr-only">{valueText}</span>
          {href && <Icon icon={icons.chevronRight} size="xs" className="shrink-0 text-fg-tertiary transition-control group-hover/meter:text-fg-secondary" />}
        </>
      )}
    </>
  );
  const common = { className: classes, ...(force ? { "data-force": force } : {}) };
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
    <Tooltip content={rail ? `${label}: ${valueLabel}` : valueText} side={rail ? "right" : "top"}>
      {el}
    </Tooltip>
  );
});
SidebarMeter.displayName = "SidebarMeter";
