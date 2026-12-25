import { lazy, Suspense, useState, type ReactNode } from "react";
import { Button, CellInset, DashboardCell, icons, Legend, MetricTabs, Readout, Segmented, Skeleton } from "@logicplanes/kaeso-ui";
import { formatNumber, formatTokens } from "@logicplanes/kaeso-ui/format";
import { partialBuckets } from "~/format/buckets";
import { dayFormat, dayLabel, shiftDay, utcDay } from "~/format/period";
import { t } from "~/i18n";
import { totals } from "~/kaeso/usage-panels";
import { useBar, usePhone } from "~/shell/use-phone";
import type { Home } from "./home";
import { WINDOWS, type HomeMetric, type Window } from "./home-search";
import { periodButton } from "./period-button";
import { cacheHit, forecast, formatWith, METRICS, metricTotal, PREVIOUS, runningTotal } from "./metrics";

// The trends draw only once their numbers arrive, so their chart code loads beside the data instead of with the page.
const Sparkline = lazy(() => import("@logicplanes/kaeso-ui/charts/sparkline").then((m) => ({ default: m.Sparkline })));
const TimeseriesChart = lazy(() => import("@logicplanes/kaeso-ui/charts/timeseries").then((m) => ({ default: m.TimeseriesChart })));

const monthName = dayFormat({ month: "long" });
const CHART_HEIGHT = 220;
const TREND_HEIGHT = 48;

// A count in full while it is short enough to read at a glance.
const short = (n: number) => (n < 100_000 ? formatNumber(n) : formatTokens(n));

const PeriodMenu = lazy(() => import("./period-menu").then((m) => ({ default: m.PeriodMenu })));

export function PeriodSwitch({ home }: { home: Home }) {
  // Held here, so a press before the menu's code is in, or as it arrives, opens it all the same.
  const [open, setOpen] = useState(false);
  if (useBar())
    return (
      <Suspense fallback={periodButton(home, () => setOpen(true))}>
        <PeriodMenu home={home} open={open} onOpenChange={setOpen} />
      </Suspense>
    );
  return (
    <Segmented
      aria-label={t("kaeso.home.window", "Days shown")}
      size="sm"
      value={home.window}
      onValueChange={(v) => home.setWindow(v as Window)}
      options={(Object.keys(WINDOWS) as Window[]).map((w) => ({ value: w, label: t("kaeso.home.days", "{count}d", { count: WINDOWS[w] }) }))}
    />
  );
}

function HomeTabs({ home }: { home: Home }) {
  const phone = usePhone();
  const { now, rows, money } = home;
  const s = totals(rows);
  const ids: HomeMetric[] = ["requests", "tokens", ...(home.showCost ? (["cost"] as const) : []), "errors"];
  // Half a phone has room for ten figures at most, and a figure cut short would read as another one.
  const amount = (id: HomeMetric) => {
    if (phone && id === "requests" && s.requests >= 10_000_000) return formatTokens(s.requests);
    if (id === "cost") return phone && Number(s.cost ?? 0) >= 100_000 ? money.format(s.cost ?? "0", { decimals: 0 }) : money.period(s.cost ?? "0");
    return METRICS[id].format(metricTotal(id, rows), money);
  };
  const { before } = home;
  const span = (a: string, b: string) => t("kaeso.home.span", "{from} to {to}", { from: dayLabel(a), to: dayLabel(b) });
  // Today still runs, so it and the day it would be held against stay out of every change.
  const compares = t("kaeso.home.changeAbout", "{days} against {before}: whole days only, without today", {
    days: span(home.from, shiftDay(home.today, -1)),
    before: span(before.from, shiftDay(before.to, -1)),
  });
  const detail: Partial<Record<HomeMetric, string>> = {
    ...(s.unpriced ? { cost: t("kaeso.home.unpriced", "{count} without a price", { count: short(s.unpriced) }) } : {}),
    ...(s.errors ? { errors: t("kaeso.home.failed", "{count} failed", { count: short(s.errors) }) } : {}),
  };
  return (
    <MetricTabs
      figures
      aria-label={t("kaeso.overview.metric", "Metric to chart")}
      controls="home-chart"
      loading={now.isPending}
      value={home.metric}
      onValueChange={(v) => home.setMetric(v as HomeMetric)}
      items={ids.map((id) => {
        const label = METRICS[id].label();
        if (now.isLoadingError) return { id, label, value: "—" };
        const c = home.changeOf(id);
        const about = c !== undefined ? compares : home.tooNew && s.requests ? t("kaeso.home.tooNew", "Too new to compare") : undefined;
        const change = c === undefined ? {} : { change: { value: c, better: METRICS[id].better, ...(id === "errors" ? { unit: "points" as const } : {}) } };
        return { id, label, value: amount(id), detail: detail[id], about, ...change };
      })}
    />
  );
}

/** The period's figures, and the chosen one by day against the days before; `unused` says what to do where there are none. */
export function HomeChart({ home, unused }: { home: Home; unused: (text: string) => ReactNode }) {
  const [view, setView] = useState<"chart" | "table">("chart");
  const phone = usePhone();
  const { now, metric, money, compared } = home;
  const m = METRICS[metric];
  // The legend and the chart name the same line.
  const previous = { id: `${metric}-before`, label: t("kaeso.home.before", "Previous {days} days", { days: home.count }), color: PREVIOUS, dashed: true };
  const at = (day: string) => new Date(`${day}T00:00:00Z`);
  const series = [
    {
      id: metric as string,
      label: t("kaeso.overview.thisPeriod", "This period"),
      color: m.color,
      points: home.days.map((d) => ({ t: at(d.day), v: m.of(d.row) })),
    },
    ...(compared ? [{ ...previous, points: home.days.map((d, i) => ({ t: at(d.day), v: m.of(home.earlier[i]?.row) })) }] : []),
  ];
  const empty = !home.loading && !now.isLoadingError && home.rows.length === 0 && !compared;
  const nothing = t("kaeso.usage.noRequests", "No requests in this period");
  const other = view === "chart" ? t("kaeso.home.viewTable", "View as table") : t("kaeso.home.viewChart", "View as chart");
  return (
    <DashboardCell
      className="col-span-full"
      lead={<HomeTabs home={home} />}
      title={t("kaeso.home.byDay", "Per day, UTC")}
      href={home.link({ metric })}
      actions={
        <>
          {compared && <Legend items={[previous]} />}
          <Button
            size="sm"
            variant="quiet"
            icon={view === "chart" ? icons.list : icons.chart}
            aria-label={other}
            disabled={empty || home.loading || now.isLoadingError}
            onClick={() => setView(view === "chart" ? "table" : "chart")}
          />
        </>
      }
    >
      <CellInset grow>
        <div id="home-chart" className="mt-8">
          <Suspense fallback={<Skeleton shape="chart" />}>
            <TimeseriesChart
              aria-label={m.label()}
              series={series}
              kind="area"
              height={CHART_HEIGHT}
              hideLegend
              view={view}
              axis={phone ? "inside" : "beside"}
              shares={false}
              formatValue={formatWith(metric, money)}
              {...(metric === "requests" ? { formatAxis: short } : {})}
              loading={home.loading}
              error={now.isLoadingError && t("kaeso.usage.chartFailed", "Couldn't load this chart")}
              onRetry={() => void now.refetch()}
              empty={empty}
              emptyText={home.idle ? <Suspense fallback={null}>{unused(nothing)}</Suspense> : nothing}
              timeZone="UTC"
              tickAt="points"
              formatTime={(time: Date) => dayLabel(utcDay(time))}
              partial={partialBuckets(home.from, home.today, "day", home.today)}
            />
          </Suspense>
        </div>
      </CellInset>
    </DashboardCell>
  );
}

interface Trend {
  label: string;
  color: string;
  values: number[];
  days: string[];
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
      <Suspense fallback={<Skeleton shape="trend" />}>
        <Sparkline
          values={loading || failed ? [] : trend.values}
          fluid
          height={below ?? TREND_HEIGHT}
          color={trend.color}
          labels={loading || failed ? [] : trend.days.map(dayLabel)}
          seriesLabel={title}
          formatValue={trend.format}
          aria-label={trend.label}
        />
      </Suspense>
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
          ? "flex min-w-0 flex-col gap-12 max-sm:gap-32 sm:flex-row @dashboard-3:flex-col"
          : "flex min-w-0 flex-col gap-12 max-sm:gap-32 sm:flex-row @dashboard-3:contents"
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
        }}
      />
    </div>
  );
}
