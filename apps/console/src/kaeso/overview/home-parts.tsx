import { lazy, Suspense, useState, type ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import { CellInset, Dashboard, DashboardCell, Legend, MetricTabs, Readout, Segmented, Skeleton, Text, type Change } from "@logicplanes/kaeso-ui";
import { formatNumber } from "@logicplanes/kaeso-ui/format";
import { orgUsageQuery, projectUsageQuery } from "~/api/queries/usage";
import { partialBuckets } from "~/format/buckets";
import { dayFormat, dayLabel, shiftDay, utcDay } from "~/format/period";
import { t } from "~/i18n";
import { useOrgMoney } from "~/kaeso/org-money";
import { byBucket, totals } from "~/kaeso/usage-panels";
import { cacheHit, change, forecast, forecastFrom, formatWith, METRICS, metricTotal, type MetricId } from "./metrics";
import { PREVIOUS } from "./parts";

// The trends draw only once their numbers arrive, so their chart code loads beside the data instead of with the page.
const Sparkline = lazy(() => import("@logicplanes/kaeso-ui/charts/sparkline").then((m) => ({ default: m.Sparkline })));
const TimeseriesChart = lazy(() => import("@logicplanes/kaeso-ui/charts/timeseries").then((m) => ({ default: m.TimeseriesChart })));

const monthName = dayFormat({ month: "long" });

type Window = "7d" | "14d" | "30d";
const WINDOW_DAYS: Record<Window, number> = { "7d": 7, "14d": 14, "30d": 30 };
const CHART_HEIGHT = 260;

function TrendCell({
  className,
  title,
  href,
  value,
  change,
  detail,
  trend,
  labels,
  format,
  color,
  loading,
}: {
  className: string;
  title: string;
  href: string;
  value: string;
  change: Change | undefined;
  detail?: string | undefined;
  trend: number[];
  labels: string[];
  format: (v: number) => string;
  color: string;
  loading: boolean;
}) {
  return (
    <DashboardCell className={className} title={title} href={href}>
      <Readout value={value} {...(change ? { change } : {})} {...(detail ? { detail } : {})} loading={loading} />
      {/* The line sits under its number rather than at the cell's foot: the month cell's extra often comes after the first
          frame and grows the row, which would slide every line in it down. The plate keeps the line's height meanwhile. */}
      <CellInset>
        <div className="mt-16">
          {loading ? (
            <Skeleton shape="trend" />
          ) : (
            trend.length > 1 && (
              <Suspense fallback={<Skeleton shape="trend" />}>
                <Sparkline
                  values={trend}
                  fluid
                  height={48}
                  color={color}
                  labels={labels}
                  seriesLabel={title}
                  formatValue={format}
                  aria-label={t("kaeso.home.perDay", "{metric} per day", { metric: title })}
                />
              </Suspense>
            )
          )}
        </div>
      </CellInset>
    </DashboardCell>
  );
}

export function HomeMetrics({
  org,
  project,
  canUsage,
  showCost,
  analytics,
  monthExtra,
}: {
  org: string;
  project?: string | undefined;
  canUsage: boolean;
  showCost: boolean;
  analytics: string;
  monthExtra?: ReactNode;
}) {
  const [range, setRange] = useState<Window>("14d");
  const [metric, setMetric] = useState<MetricId>("requests");
  const today = utcDay(new Date());
  const days = WINDOW_DAYS[range];
  const from = shiftDay(today, -(days - 1));
  const before = { from: shiftDay(from, -days), to: shiftDay(from, -1) };
  const monthStart = `${today.slice(0, 8)}01`;
  const money = useOrgMoney(org);
  const usage = (f: string, to: string) => (project ? projectUsageQuery(org, project, f, to, "day") : orgUsageQuery(org, f, to, "day"));
  const now = useQuery({ ...usage(from, today), enabled: canUsage, placeholderData: (p) => p, refetchInterval: 60_000 });
  const prev = useQuery({ ...usage(before.from, before.to), enabled: canUsage, placeholderData: (p) => p });
  const monthFrom = forecastFrom(today);
  const month = useQuery({ ...usage(monthFrom, today), enabled: canUsage && showCost, refetchInterval: 60_000 });
  if (!canUsage) return null;
  const daily = byBucket(now.data ?? [], from, today);
  const earlier = byBucket(prev.data ?? [], before.from, before.to);
  const labels = daily.map((d) => dayLabel(d.day));
  const all = now.data ?? [];
  const was = prev.data ?? [];
  const delta = (id: MetricId) => (was.some((r) => r.requests > 0) ? change(metricTotal(id, all), metricTotal(id, was)) : undefined);
  const ch = (id: MetricId) => {
    const c = delta(id);
    return c === undefined ? undefined : { value: c, better: METRICS[id].better };
  };
  const vs = t("kaeso.home.vsBefore", "vs. the {days} days before", { days });
  const window = range === "14d" ? "30d" : range;
  const link = (metric?: MetricId) => `${analytics}?period=${window}${metric ? `&metric=${metric}` : ""}`;
  const loading = now.isPending;
  const s = totals(all);
  const hit = cacheHit(all);
  const spent = totals((month.data ?? []).filter((r) => r.key >= monthStart)).cost ?? "0";
  const ahead = month.data ? forecast(month.data, monthFrom, today) : undefined;
  const m = METRICS[metric];
  const compared = was.some((r) => r.requests > 0);
  const ids: MetricId[] = ["requests", "tokens", ...(showCost ? (["cost"] as const) : []), "errors"];
  const amounts: Partial<Record<MetricId, { label: string; value: string; detail?: string }>> = {
    requests: { label: METRICS.requests.label(), value: formatNumber(s.requests) },
    tokens: { label: METRICS.tokens.label(), value: METRICS.tokens.format(s.tokens, money) },
    cost: {
      label: METRICS.cost.label(),
      value: money.period(s.cost ?? "0"),
      ...(s.unpriced ? { detail: t("kaeso.usage.unpriced", "{count, plural, one {# request} other {# requests}} unknown", { count: s.unpriced }) } : {}),
    },
    errors: {
      label: METRICS.errors.label(),
      value: METRICS.errors.format(metricTotal("errors", all), money),
      detail: t("kaeso.home.failedCount", "{count, plural, one {# request} other {{formatted} requests}} failed", {
        count: s.errors,
        formatted: formatNumber(s.errors),
      }),
    },
  };
  const series = [
    {
      id: metric,
      label: t("kaeso.overview.thisPeriod", "This period"),
      color: m.color,
      points: daily.map((d) => ({ t: new Date(`${d.day}T00:00:00Z`), v: m.of(d.row) })),
    },
    ...(compared
      ? [
          {
            id: `${metric}-before`,
            label: vs,
            color: PREVIOUS,
            dashed: true,
            points: daily.map((d, i) => ({ t: new Date(`${d.day}T00:00:00Z`), v: m.of(earlier[i]?.row) })),
          },
        ]
      : []),
  ];
  return (
    <>
      <div className="mb-12 flex items-center justify-between gap-12">
        <Text as="h2" variant="title-sm">
          {t("kaeso.home.activity", "Activity")}
        </Text>
        <Segmented
          aria-label={t("kaeso.home.window", "Days shown")}
          size="sm"
          value={range}
          onValueChange={(v) => setRange(v as Window)}
          options={(["7d", "14d", "30d"] as const).map((w) => ({ value: w, label: t("kaeso.home.days", "{count}d", { count: WINDOW_DAYS[w] }) }))}
        />
      </div>
      <Dashboard aria-label={t("kaeso.home.activity", "Activity")} columns={2} busy={now.isPlaceholderData}>
        <MetricTabs
          aria-label={t("kaeso.overview.metric", "Metric to chart")}
          controls="home-chart"
          loading={loading}
          value={metric}
          onValueChange={(v) => setMetric(v as MetricId)}
          items={ids.map((id) => {
            const { label = "", value = "", detail } = amounts[id] ?? {};
            const moved = ch(id);
            return { id, label, value, ...(moved ? { change: moved } : {}), detail: detail ?? (moved ? vs : undefined) };
          })}
        />
        <DashboardCell className="col-span-full" title={t("kaeso.home.perDay", "{metric} per day", { metric: m.label() })} href={link(metric)}>
          <CellInset grow>
            <div>
              {compared ? (
                <Legend
                  items={[
                    { id: "now", label: t("kaeso.overview.thisPeriod", "This period"), color: m.color },
                    { id: "before", label: vs, color: PREVIOUS, dashed: true },
                  ]}
                />
              ) : (
                <Text variant="small" aria-hidden>
                  {"\u00a0"}
                </Text>
              )}
            </div>
            <div id="home-chart" className="mt-12">
              <Suspense fallback={<Skeleton shape="chart" />}>
                <TimeseriesChart
                  aria-label={m.label()}
                  series={series}
                  kind="area"
                  height={CHART_HEIGHT}
                  hideLegend
                  shares={false}
                  formatValue={formatWith(metric, money)}
                  loading={loading}
                  error={now.isError && t("kaeso.usage.chartFailed", "Couldn't load this chart")}
                  onRetry={() => void now.refetch()}
                  empty={!now.isPending && all.length === 0}
                  emptyText={t("kaeso.usage.noRequests", "No requests in this period")}
                  timeZone="UTC"
                  tickAt="points"
                  formatTime={(time: Date) => dayLabel(utcDay(time))}
                  partial={partialBuckets(from, today, "day", today)}
                />
              </Suspense>
            </div>
          </CellInset>
        </DashboardCell>
        {showCost && (
          <DashboardCell
            className="@dashboard-2:col-span-1"
            title={t("kaeso.home.monthSpend", "{month} spend", { month: monthName(monthStart) })}
            href={link("cost")}
          >
            <Readout
              value={money.period(spent)}
              {...(ahead ? { detail: t("project.home.onPace", "On pace for {amount}", { amount: money.period(ahead.projected.toFixed(2)) }) } : {})}
              loading={month.isPending}
            />
            {monthExtra && (
              <CellInset>
                <div className="mt-16">{monthExtra}</div>
              </CellInset>
            )}
          </DashboardCell>
        )}
        <TrendCell
          className={showCost ? "@dashboard-2:col-span-1" : "col-span-full"}
          title={METRICS.cache.label()}
          href={link()}
          value={hit === null ? "—" : METRICS.cache.format(hit, money)}
          change={ch("cache")}
          detail={ch("cache") ? vs : undefined}
          trend={daily.map((d) => METRICS.cache.of(d.row))}
          labels={labels}
          format={formatWith("cache", money)}
          color={METRICS.cache.color}
          loading={loading}
        />
      </Dashboard>
    </>
  );
}
