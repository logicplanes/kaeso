import { createContext, forwardRef, useContext, type ReactNode } from "react";
import { useLinkComponent } from "../../utils/link-provider.js";
import { icons } from "../../icons/vocabulary.js";
import { Icon } from "../icon/icon.js";
import { cn } from "../../utils/cn.js";
import { figures } from "../../utils/figures.js";
import { RaisedContent } from "../../utils/inset.js";
import { Skeleton } from "../skeleton/skeleton.js";
import { Delta } from "../stat/delta.js";
import { SwapValue, textOf } from "./swap-value.js";
import { LeadAlone } from "./lead-alone.js";

export const KAESO_DASHBOARD_VARIANTS = {
  surface: {
    grid: {
      classes:
        "grid gap-1 overflow-hidden rounded-group bg-line shadow-xs forced-line foot:gap-32 foot:overflow-visible foot:rounded-none foot:bg-transparent foot:shadow-none",
      description: "Cells on one raised surface with 12px corners, split by hairlines; on a phone without the surface, 32px apart (default)",
    },
    cards: {
      classes: "grid gap-12 foot:gap-32",
      description:
        "Each cell a surface of its own, 12px apart, for parts that don't read as one table; on a phone the cells give up their surface and side padding, so their content runs from margin to margin, 32px apart",
    },
  },
} as const;
export const KAESO_DASHBOARD_DEFAULT_VARIANTS = { surface: "grid" } as const;

export interface Change {
  value: number;
  better?: "up" | "down" | "none" | undefined;
  unit?: "percent" | "points" | undefined;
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

/** The line over what a cell holds: its name, a link where there is more, and its actions. A cell draws one itself; a second one names a chart under a figure. */
export const CellHeader = forwardRef<
  HTMLElement,
  { title?: ReactNode | undefined; href?: string | undefined; actions?: ReactNode | undefined; sub?: boolean | undefined }
>(function CellHeader({ title, href, actions, sub }, ref) {
  const Link = useLinkComponent();
  const Heading = `h${useContext(HeadingLevel) + Number(!!sub)}` as "h3";
  return (
    // A title is never cut: one too long for its cell wraps, beside other cells too, rather than lose its end.
    <header
      ref={ref}
      className={cn(
        "flex min-w-0 items-start justify-between gap-12",
        sub && "mt-12",
        actions ? "pr-0" : "pr-12",
        href ? "pl-8" : "pl-12",
        href ? "foot:-ml-4 foot:pl-0" : "foot:pl-0",
      )}
    >
      {title &&
        (href ? (
          <Heading className="min-w-0">
            <Link
              href={href}
              className="group relative inline-flex max-w-full items-center gap-2 rounded-cell px-4 py-2 text-body font-medium text-fg transition-control tap-target focus-ring"
            >
              <span className="min-w-0 wrap-break-word">
                {title}
                <Icon
                  icon={icons.chevronRight}
                  size="xs"
                  className="ml-2 inline-block align-middle text-fg-secondary transition-control group-hover:translate-x-1 group-hover:text-fg"
                />
              </span>
            </Link>
          </Heading>
        ) : (
          <Heading className="min-w-0 py-2 text-body font-medium wrap-break-word text-fg">{title}</Heading>
        ))}
      {actions && <div className="flex h-24 shrink-0 items-center gap-4 foot:phone-ends-flush">{actions}</div>}
    </header>
  );
});
CellHeader.displayName = "CellHeader";

export const DashboardCell = forwardRef<
  HTMLElement,
  {
    title?: ReactNode | undefined;
    href?: string | undefined;
    actions?: ReactNode | undefined;
    lead?: ReactNode | undefined;
    children?: ReactNode | undefined;
    className?: string | undefined;
  }
>(function DashboardCell({ title, href, actions, lead, children, className }, ref) {
  const card = useContext(CardCells);
  // Figures alone end the cell, so nothing is kept free under them, and in a card its edge is their rule.
  const alone = lead !== undefined && !title && !actions && !children;
  return (
    <section
      ref={ref}
      className={cn(
        "flex min-w-0 flex-col bg-raised px-8 foot:bg-transparent foot:p-0",
        !alone && "pt-16 pb-20",
        lead !== undefined && !alone && "pt-0",
        card && "rounded-group shadow-xs forced-line foot:rounded-none foot:shadow-none",
        className,
      )}
    >
      {lead !== undefined && (
        <div className={cn("min-w-0", !alone && "mb-12")}>
          <LeadAlone.Provider value={alone && card}>{lead}</LeadAlone.Provider>
        </div>
      )}
      {(title || actions) && <CellHeader title={title} href={href} actions={actions} />}
      {!alone && (
        <div className={cn("flex min-w-0 flex-1 flex-col", (title || actions) && "mt-6")}>
          <RaisedContent>{children}</RaisedContent>
        </div>
      )}
    </section>
  );
});
DashboardCell.displayName = "DashboardCell";

export const CellInset = forwardRef<HTMLDivElement, { children: ReactNode; grow?: boolean | undefined }>(function CellInset({ children, grow }, ref) {
  return (
    <div ref={ref} className={cn("min-w-0 px-12 foot:px-0", grow && "flex flex-1 flex-col")}>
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
    <div ref={ref} className="flex min-w-0 flex-col px-12 foot:px-0">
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
            {change && <Delta {...change} />}
            {detail && <span className="truncate text-small text-fg-tertiary">{detail}</span>}
          </>
        )}
      </span>
    </div>
  );
});
Readout.displayName = "Readout";
