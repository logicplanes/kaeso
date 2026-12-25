import { lazy, useState, type ReactNode } from "react";
import { Button, CellInset, DashboardCell, icons, Legend, MetricTabs, Segmented, Skeleton, Text } from "@logicplanes/kaeso-ui";
import { formatNumber, formatTokens } from "@logicplanes/kaeso-ui/format";
import { partialBuckets } from "~/format/buckets";
import { dayLabel, shiftDay, utcDay } from "~/format/period";
import { t } from "~/i18n";
import { totals } from "~/kaeso/usage-panels";
import { Late } from "~/shell/late";
import { useBar, usePhone } from "~/shell/use-phone";
import type { Home } from "./home";
import { WINDOWS, type HomeMetric, type Window } from "./home-search";
import { periodButton } from "./period-button";
import { formatWith, METRICS, metricTotal, PREVIOUS } from "./metrics";

// The chart draws only once its numbers arrive, so its code loads beside the data instead of with the page.
const TimeseriesChart = lazy(() => import("@logicplanes/kaeso-ui/charts/timeseries").then((m) => ({ default: m.TimeseriesChart })));

const CHART_HEIGHT = 220;

// A count in full while it is short enough to read at a glance.
const short = (n: number) => (n < 100_000 ? formatNumber(n) : formatTokens(n));

const PeriodMenu = lazy(() => import("./period-menu").then((m) => ({ default: m.PeriodMenu })));

export function PeriodSwitch({ home }: { home: Home }) {
  // Held here, so a press before the menu's code is in, or as it arrives, opens it all the same.
  const [open, setOpen] = useState(false);
  if (useBar())
    return (
      <Late
        fallback={periodButton(home, () => setOpen(true))}
        failed={periodButton(home, () => setOpen(true))}
        resetKey={String(open)}
        onFail={() => setOpen(false)}
      >
        <PeriodMenu home={home} open={open} onOpenChange={setOpen} />
      </Late>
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
  const cost = s.cost ?? "0";
  const ids: HomeMetric[] = ["requests", "tokens", ...(home.showCost ? (["cost"] as const) : []), "errors"];
  // Half a phone has room for ten figures at most, and a figure cut short would read as another one.
  const amount = (id: HomeMetric) => {
    if (phone && id === "requests" && s.requests >= 10_000_000) return formatTokens(s.requests);
    if (id === "cost") return phone && Number(cost) >= 100_000 ? money.format(cost, { decimals: 0 }) : money.period(cost);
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
          <Late
            fallback={<Skeleton shape="chart" />}
            failed={
              <Text as="p" tone="secondary" className="grid place-items-center text-center" style={{ minHeight: CHART_HEIGHT }}>
                {t("kaeso.usage.chartFailed", "Couldn't load this chart")}
              </Text>
            }
          >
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
              emptyText={home.idle ? <Late>{unused(nothing)}</Late> : nothing}
              timeZone="UTC"
              tickAt="points"
              formatTime={(time: Date) => dayLabel(utcDay(time))}
              partial={partialBuckets(home.from, home.today, "day", home.today)}
            />
          </Late>
        </div>
      </CellInset>
    </DashboardCell>
  );
}
