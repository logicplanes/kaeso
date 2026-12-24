import { createContext, forwardRef, useContext, type ReactNode } from "react";
import { useLinkComponent } from "../../utils/link-provider.js";
import { icons } from "../../icons/vocabulary.js";
import { Icon } from "../icon/icon.js";
import { cn } from "../../utils/cn.js";
import { figures } from "../../utils/figures.js";
import { Skeleton } from "../skeleton/skeleton.js";
import { Delta } from "../stat/delta.js";
import { SwapValue, textOf } from "./swap-value.js";

export const KAESO_DASHBOARD_VARIANTS = {
  surface: {
    grid: {
      classes: "grid gap-1 overflow-hidden rounded-group bg-line shadow-xs forced-line",
      description: "Cells on one raised surface with 12px corners, split by hairlines (default)",
    },
    cards: {
      classes: "grid gap-12",
      description: "Each cell a surface of its own, 12px apart, for parts that don't read as one table",
    },
  },
} as const;
export const KAESO_DASHBOARD_DEFAULT_VARIANTS = { surface: "grid" } as const;

export interface Change {
  value: number;
  better?: "up" | "down" | "none" | undefined;
}

// By the dashboard's own width (the container around its grid), not the window's: beside an open sidebar or in a narrow
// app window, it keeps one column until every column has room for a title and a note.
const COLS: Record<number, string> = {
  2: "@dashboard-2:grid-cols-2",
  3: "@dashboard-3:grid-cols-3",
  4: "@dashboard-4:grid-cols-4",
  5: "@dashboard-5:grid-cols-5",
  6: "@dashboard-6:grid-cols-6",
  12: "@dashboard-12:grid-cols-12",
};

const HeadingLevel = createContext<2 | 3>(3);
const CardCells = createContext(false);

export const Dashboard = forwardRef<
  HTMLDivElement,
  {
    children: ReactNode;
    columns?: 2 | 3 | 4 | 5 | 6 | 12 | undefined;
    wideColumns?: 2 | 3 | 4 | 6 | 12 | undefined;
    surface?: keyof typeof KAESO_DASHBOARD_VARIANTS.surface | undefined;
    busy?: boolean | undefined;
    headingLevel?: 2 | 3 | undefined;
    "aria-label"?: string | undefined;
    className?: string | undefined;
  }
>(function Dashboard({ children, columns = 12, wideColumns, surface = "grid", busy, headingLevel = 3, "aria-label": ariaLabel, className }, ref) {
  return (
    <HeadingLevel.Provider value={headingLevel}>
      <CardCells.Provider value={surface === "cards"}>
        <div className="@container min-w-0">
          <div
            ref={ref}
            role="group"
            aria-label={ariaLabel}
            aria-busy={busy || undefined}
            className={cn(
              KAESO_DASHBOARD_VARIANTS.surface[surface].classes,
              "busy-dim grid-cols-1",
              COLS[columns],
              wideColumns && COLS[wideColumns],
              className,
            )}
          >
            {children}
          </div>
        </div>
      </CardCells.Provider>
    </HeadingLevel.Provider>
  );
});
Dashboard.displayName = "Dashboard";

export const DashboardCell = forwardRef<
  HTMLElement,
  {
    title?: ReactNode | undefined;
    href?: string | undefined;
    actions?: ReactNode | undefined;
    children?: ReactNode | undefined;
    className?: string | undefined;
  }
>(function DashboardCell({ title, href, actions, children, className }, ref) {
  const Link = useLinkComponent();
  const Heading = useContext(HeadingLevel) === 2 ? "h2" : "h3";
  const card = useContext(CardCells);
  return (
    <section ref={ref} className={cn("flex min-w-0 flex-col bg-raised px-8 pt-16 pb-20", card && "rounded-group shadow-xs forced-line", className)}>
      {(title || actions) && (
        // A title is never cut: one too long for its cell wraps, beside other cells too, rather than lose its end.
        <header className={cn("flex min-w-0 items-start justify-between gap-12", actions ? "pr-0" : "pr-12", href ? "pl-8" : "pl-12")}>
          {title &&
            (href ? (
              <Heading className="min-w-0">
                <Link
                  href={href}
                  className="group relative inline-flex max-w-full items-center gap-2 rounded-cell px-4 py-3 text-small font-medium text-fg-secondary transition-control tap-target hover:text-fg focus-ring"
                >
                  <span className="min-w-0 wrap-break-word">
                    {title}
                    <Icon icon={icons.chevronRight} size="xs" className="ml-2 inline-block align-middle transition-control group-hover:translate-x-1" />
                  </span>
                </Link>
              </Heading>
            ) : (
              <Heading className="min-w-0 py-3 text-small font-medium wrap-break-word text-fg-secondary">{title}</Heading>
            ))}
          {actions && <div className="flex h-24 shrink-0 items-center gap-4">{actions}</div>}
        </header>
      )}
      <div className={cn("flex min-w-0 flex-1 flex-col", (title || actions) && "mt-6")}>{children}</div>
    </section>
  );
});
DashboardCell.displayName = "DashboardCell";

export const CellInset = forwardRef<HTMLDivElement, { children: ReactNode; grow?: boolean | undefined }>(function CellInset({ children, grow }, ref) {
  return (
    <div ref={ref} className={cn("min-w-0 px-12", grow && "flex flex-1 flex-col")}>
      {children}
    </div>
  );
});
CellInset.displayName = "CellInset";

export interface ReadoutProps {
  label?: ReactNode | undefined;
  value: ReactNode;
  unit?: ReactNode | undefined;
  change?: Change | undefined;
  detail?: ReactNode | undefined;
  size?: keyof typeof KAESO_READOUT_VARIANTS.size | undefined;
  loading?: boolean | undefined;
}

export const KAESO_READOUT_VARIANTS = {
  size: {
    md: { classes: "text-metric", description: "28/32 medium and tight: the cell's main number (default)" },
    sm: { classes: "text-title", description: "20/26 medium: a number beside another, under a small label" },
  },
} as const;
export const KAESO_READOUT_DEFAULT_VARIANTS = { size: "md" } as const;

export const Readout = forwardRef<HTMLDivElement, ReadoutProps>(function Readout({ label, value, unit, change, detail, size = "md", loading }, ref) {
  const md = size === "md";
  const text = textOf(value);
  return (
    <div ref={ref} className="flex min-w-0 flex-col px-12">
      {label && <span className="truncate text-small text-fg-tertiary">{label}</span>}
      <span className={cn("flex min-w-0 items-center", md ? "h-34" : "mt-2 h-28")}>
        {loading ? (
          <Skeleton shape="line" className={md ? "h-20 w-96" : "w-64"} />
        ) : (
          <span className="flex min-w-0 items-baseline gap-6">
            <SwapValue text={text} className={cn("truncate font-medium text-fg", figures(value), KAESO_READOUT_VARIANTS.size[size].classes)}>
              {value}
            </SwapValue>
            {unit && <span className="truncate text-small text-fg-secondary">{unit}</span>}
          </span>
        )}
      </span>
      {/* Always there, so a readout is as tall loading as with its note, and a note that comes with the data moves nothing. */}
      <span className="mt-2 flex h-20 min-w-0 items-center gap-6">
        {loading ? (
          <Skeleton shape="line" className={md ? "w-120" : "w-96"} />
        ) : (
          <>
            {change && <Delta value={change.value} better={change.better ?? "up"} />}
            {detail && <span className="truncate text-small text-fg-tertiary">{detail}</span>}
          </>
        )}
      </span>
    </div>
  );
});
Readout.displayName = "Readout";
