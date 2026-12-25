import { lazy, useState, type ReactNode } from "react";
import { Button, CellInset, DashboardCell, icons, Legend, Segmented, Skeleton, Text } from "@logicplanes/kaeso-ui";
import { partialBuckets } from "~/format/buckets";
import { dayLabel, utcDay } from "~/format/period";
import { previousDays } from "~/format/previous";
import { t } from "~/i18n";
import { Late } from "~/shell/late";
import { useBar, usePhone } from "~/shell/use-phone";
import { Figures, short } from "./figures";
import type { Home } from "./home";
import { WINDOWS, type HomeMetric, type Window } from "./home-search";
import { periodButton } from "./period-button";
import { formatWith, METRICS, PREVIOUS } from "./metrics";

// The chart draws only once its numbers arrive, so its code loads beside the data instead of with the page.
const TimeseriesChart = lazy(() => import("@logicplanes/kaeso-ui/charts/timeseries").then((m) => ({ default: m.TimeseriesChart })));

const CHART_HEIGHT = 220;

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

/** The period's figures, and the chosen one by day against the days before; `unused` says what to do where there are none. */
export function HomeChart({ home, unused }: { home: Home; unused: (text: string) => ReactNode }) {
  const [view, setView] = useState<"chart" | "table">("chart");
  const phone = usePhone();
  const { now, metric, money, compared } = home;
  const m = METRICS[metric];
  // The legend and the chart name the same line.
  const previous = { id: `${metric}-before`, label: previousDays(home.count), color: PREVIOUS, dashed: true };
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
      lead={
        <Figures
          ids={["requests", "tokens", ...(home.showCost ? (["cost"] as const) : []), "errors"] satisfies HomeMetric[]}
          rows={home.rows}
          money={money}
          against={home.against}
          loading={now.isPending}
          failed={now.isLoadingError}
          controls="home-chart"
          value={metric}
          onChange={home.setMetric}
        />
      }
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
              <Text as="p" tone="secondary" className="my-96 text-center">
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
              // Without its days it is a plain plate: they would be drawn as zero.
              empty={home.loading || empty}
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
