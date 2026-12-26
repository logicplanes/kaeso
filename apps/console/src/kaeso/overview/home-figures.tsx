import { type ReactNode } from "react";
import { CellInset, DashboardCell, Readout, Skeleton } from "@logicplanes/kaeso-ui";
import { formatTokens } from "@logicplanes/kaeso-ui/format";
import { dayFormat, dayLabel } from "~/format/period";
import { t } from "~/i18n";
import { Late } from "~/shell/late";
import { lazyReady } from "~/shell/lazy-ready";
import { totals } from "~/kaeso/usage-panels";
import { usePhone } from "~/shell/use-phone";
import type { Home } from "./home";
import { cacheHit, forecast, formatWith, METRICS, runningTotal } from "./metrics";

// The trends draw only once their numbers arrive, so their chart code loads beside the data instead of with the page.
const Sparkline = lazyReady(() => import("@logicplanes/kaeso-ui/charts/sparkline").then((m) => m.Sparkline));

const monthName = dayFormat({ month: "long" });
const TREND_HEIGHT = 48;

interface Trend {
  label: string;
  color: string;
  values: number[];
  days: string[];
  fromZero?: boolean | undefined;
  format: (v: number) => string;
}

/** How the figures stand beside a list of so many rows, so that a row of cells ends together. */
export interface FiguresLayout {
  /** One above the other beside the list, or each in a column of its own. */
  side: "stack" | "row";
  /** The height of a line under its figure; without one the line stands beside it. */
  below?: number | undefined;
}

function FigureCell({
  title,
  href,
  value,
  detail,
  state,
  trend,
  below,
  children,
}: {
  title: string;
  href: string;
  value: string;
  detail?: string | undefined;
  state: "loading" | "failed" | "ready";
  trend: Trend;
  below: number | undefined;
  children?: ReactNode;
}) {
  const loading = state === "loading";
  const failed = state === "failed";
  const line = (
    <CellInset>
      <Late fallback={<Skeleton shape="trend" />}>
        <Sparkline
          values={loading || failed ? [] : trend.values}
          fluid
          height={below ?? TREND_HEIGHT}
          color={trend.color}
          labels={loading || failed ? [] : trend.days.map(dayLabel)}
          seriesLabel={title}
          formatValue={trend.format}
          fromZero={trend.fromZero}
          aria-label={trend.label}
        />
      </Late>
    </CellInset>
  );
  const readout = <Readout value={failed ? "—" : value} detail={failed ? t("kaeso.usage.tileFailed", "Couldn't load") : detail} loading={loading} />;
  return (
    <DashboardCell className="min-w-0 flex-1" title={title} href={href}>
      {below ? (
        <>
          {readout}
          {children || <div className="mt-12">{line}</div>}
        </>
      ) : (
        <>
          {/* The line gives way to a long amount, never the amount to the line. */}
          <div className="flex items-end justify-between">
            <div className="min-w-0 shrink-0">{readout}</div>
            <div className="max-w-2/5 min-w-0 flex-1">{line}</div>
          </div>
          {children}
        </>
      )}
    </DashboardCell>
  );
}

/** What the month costs so far and how much the cache saves, beside the page's main list. */
export function HomeFigures({ home, layout, monthExtra }: { home: Home; layout: FiguresLayout; monthExtra?: ReactNode }) {
  const { month, money, today, monthDays } = home;
  const below = usePhone() ? undefined : layout.below;
  const spent = totals(monthDays.flatMap((d) => (d.row ? [d.row] : []))).cost ?? "0";
  const ahead = month.data ? forecast(month.data, home.monthFrom, today) : undefined;
  const hit = cacheHit(home.rows);
  const cached = home.rows.reduce((a, r) => a + r.cache_read_tokens, 0);
  const name = monthName(today);
  // Added up day by day, the line climbs to the figure beside it, and a day still running never looks like a fall.
  const climbed = runningTotal(monthDays.map((d) => METRICS.cost.of(d.row)));
  return (
    <div
      className={
        layout.side === "stack"
          ? "flex min-w-0 flex-col gap-12 foot:gap-32 sm:flex-row @dashboard-3:flex-col"
          : "flex min-w-0 flex-col gap-12 foot:gap-32 sm:flex-row @dashboard-3:contents"
      }
    >
      {home.showCost && (
        <FigureCell
          title={t("kaeso.home.monthSpend", "{month} spend", { month: name })}
          href={home.monthLink}
          value={money.period(spent)}
          // A month whose last days were quiet would seem to end below what it already cost.
          detail={
            ahead && ahead.projected > ahead.soFar
              ? t("project.home.onPace", "On pace for {amount}", { amount: money.period(ahead.projected.toFixed(2)) })
              : undefined
          }
          state={month.isPending ? "loading" : month.isLoadingError ? "failed" : "ready"}
          below={below}
          trend={{
            label: t("kaeso.home.spendTrend", "Spend so far in {month}, day by day", { month: name }),
            color: METRICS.cost.color,
            values: climbed,
            days: monthDays.map((d) => d.day),
            format: formatWith("cost", money),
          }}
        >
          {monthExtra && (
            <CellInset>
              <div className="mt-12">{monthExtra}</div>
            </CellInset>
          )}
        </FigureCell>
      )}
      <FigureCell
        title={METRICS.cache.label()}
        href={home.link({ view: "efficiency" })}
        value={hit === null ? "—" : METRICS.cache.format(hit, money)}
        detail={
          hit === null
            ? home.rows.length
              ? t("kaeso.home.noInput", "No input tokens in this period")
              : t("kaeso.usage.noRequests", "No requests in this period")
            : t("kaeso.home.cacheRead", "{tokens} read from cache", { tokens: formatTokens(cached) })
        }
        state={home.now.isPending ? "loading" : home.now.isLoadingError ? "failed" : "ready"}
        below={below}
        trend={{
          label: t("kaeso.home.perDay", "{metric} per day", { metric: METRICS.cache.label() }),
          color: METRICS.cache.color,
          values: home.days.map((d) => METRICS.cache.of(d.row)),
          days: home.days.map((d) => d.day),
          format: formatWith("cache", money),
          fromZero: true,
        }}
      />
    </div>
  );
}
