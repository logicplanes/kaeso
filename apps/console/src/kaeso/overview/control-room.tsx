import { useState } from "react";
import { Button, CellInset, Dashboard, DashboardCell, Legend, MetricTabs, RankList, Section, Skeleton, Text } from "@logicplanes/kaeso-ui";
import { formatLocale, formatNumber } from "@logicplanes/kaeso-ui/format";
import { bucketLabel, spansYears } from "~/format/buckets";
import { utcDay } from "~/format/period";
import { t } from "~/i18n";
import { tRich } from "~/i18n/rich";
import { projectPath } from "~/shell/pages";
import type { Overview } from "./data";
import { change, METRICS, metricTotal, type MetricId } from "./metrics";
import { DayContext, hourLabel, MetricChart, PREVIOUS, rank, tabRange, useOpenRow, type Ranked } from "./parts";
import { RatesNote } from "~/kaeso/rates-note";

const TOP = 5;
// German nouns keep their capital inside a sentence.
const inSentence = (label: string) => (formatLocale().startsWith("de") ? label : label.toLowerCase());

const changeOf = (o: Overview, id: MetricId) => {
  if (!o.prevRows) return undefined;
  const c = change(metricTotal(id, o.rows), metricTotal(id, o.prevRows));
  return c === undefined ? undefined : { value: c, better: METRICS[id].better };
};

const perBucket = (o: Overview, metric: string) =>
  t("kaeso.overview.perBucket", "{metric} per {granularity, select, hour {hour} week {week} month {month} other {day}}, UTC", {
    metric,
    granularity: o.step ?? o.g,
  });

/** What a normal bucket looks like and where the highest one is, so one spike reads as a spike. */
function shape(o: Overview, metric: MetricId): string | undefined {
  const m = METRICS[metric];
  const points = o.points.map((p) => ({ at: p.t, v: m.of(p.row) }));
  const peak = points.reduce<(typeof points)[number] | undefined>((a, p) => (p.v > (a?.v ?? 0) ? p : a), undefined);
  if (points.length < 3 || !peak) return undefined;
  const when = o.step ? hourLabel(peak.at) : bucketLabel(utcDay(peak.at), o.g, spansYears(o.from, o.to, o.g));
  if (metric === "errors") return t("kaeso.overview.highest", "Highest: {value}, {when}", { value: m.format(peak.v, o.money), when });
  const whole = o.live ? points.slice(0, -1) : points;
  const average = whole.reduce((a, p) => a + p.v, 0) / whole.length;
  return t(
    "kaeso.overview.typical",
    "{average} per {granularity, select, hour {hour} week {week} month {month} other {day}} on average; highest {value}, {when}",
    { average: m.format(metric === "cost" ? average : Math.round(average), o.money), granularity: o.step ?? o.g, value: m.format(peak.v, o.money), when },
  );
}

function ChartCell({ o, metric }: { o: Overview; metric: MetricId }) {
  const m = METRICS[metric];
  const what = metric === "errors" ? t("kaeso.overview.errorRate", "Error rate") : m.label();
  const context = o.context && !o.step ? o.context : undefined;
  const note = context ? undefined : shape(o, metric);
  return (
    <DashboardCell
      className="col-span-full"
      title={context ? t("kaeso.overview.lastDays", "{metric} per day, the last 14 days, UTC", { metric: what }) : perBucket(o, what)}
    >
      <CellInset grow>
        {/* The note keeps two lines' room in a narrow dashboard, where it wraps to show the peak's day, and one beside the
            legend once the dashboard spreads to two columns, loading or not, and with nothing to say. The legend's words are known before the numbers,
            so it stands meanwhile; without a line to explain (nothing to compare, or an empty prior period) its line stays
            empty, so the chart sits at the same height for every period and answer. */}
        <div className="flex flex-col items-start gap-y-6 @dashboard-2:flex-row @dashboard-2:items-center @dashboard-2:justify-between @dashboard-2:gap-x-24">
          <Text variant="small" tone="tertiary" lines={2} className="max-w-full">
            {note ?? (!context && o.pointsLoading ? <Skeleton shape="word" className="w-240" /> : "\u00a0")}
          </Text>
          {!context && (o.prevRows || (o.compare && o.loading)) ? (
            <Legend
              items={[
                { id: "now", label: t("kaeso.overview.thisPeriod", "This period"), color: m.color },
                { id: "before", label: o.compareLabel, color: PREVIOUS, dashed: true },
              ]}
            />
          ) : (
            <Text variant="small" aria-hidden>
              {"\u00a0"}
            </Text>
          )}
        </div>
        <div id="overview-chart" className="mt-16">
          {context ? <DayContext o={o} context={context} metric={metric} height={280} /> : <MetricChart o={o} id={metric} height={280} />}
        </div>
      </CellInset>
    </DashboardCell>
  );
}

const DIM_TITLE: Record<Ranked, (by: string) => string> = {
  project: (by) => t("kaeso.overview.topProjects", "Projects by {metric}", { metric: by }),
  model: (by) => t("kaeso.overview.topModels", "Models by {metric}", { metric: by }),
  key: (by) => t("kaeso.overview.topKeys", "Keys by {metric}", { metric: by }),
};
const DIM_VIEW: Record<Ranked, string> = { project: "projects", model: "models", key: "keys" };

function TopCell({ o, dim, metric }: { o: Overview; dim: Ranked; metric: MetricId }) {
  const r = rank(o, dim, metric, TOP);
  const title = DIM_TITLE[dim](metric === "errors" ? t("kaeso.overview.failures", "failed requests") : inSentence(METRICS[metric].label()));
  const open = useOpenRow(o, dim, metric === "errors");
  const base = o.project ? `${projectPath(o.org, o.project)}/analytics` : `/orgs/${o.org}/analytics`;
  return (
    <DashboardCell
      className="@dashboard-2:col-span-1"
      title={title}
      actions={
        <Button size="sm" variant="quiet" href={`${base}/${DIM_VIEW[dim]}?${tabRange(o)}`}>
          {/* The count is what the view lists, every row of the period, not only those the metric ranks. It sits in a slot
              two figures wide, loading or not, so the button keeps its width when the rows arrive. */}
          {tRich("kaeso.overview.showAllCount", "Show all {count}", {
            count: <span className="inline-flex min-w-18 justify-end">{r.loading ? <Skeleton shape="word" className="w-16" /> : formatNumber(r.listed)}</span>,
          })}
        </Button>
      }
    >
      <RankList
        aria-label={title}
        items={r.items}
        loading={r.loading}
        error={r.failed}
        onRetry={r.retry}
        empty={t("kaeso.overview.nothing", "Nothing in this period")}
        {...(open ? { onOpen: open } : {})}
      />
    </DashboardCell>
  );
}

export function ControlRoom({ o, initial = "requests" }: { o: Overview; initial?: MetricId | undefined }) {
  const [metric, setMetric] = useState<MetricId>(initial);
  const ids: MetricId[] = ["requests", "tokens", ...(o.showCost ? (["cost"] as const) : []), "errors", ...(o.toolsTab ? (["tools"] as const) : [])];
  const top: Ranked[] = o.project ? ["model", "key"] : ["project", "model"];
  return (
    <>
      <Dashboard aria-label={t("kaeso.overview.usage", "Usage in the period")} busy={o.refreshing} columns={2} headingLevel={2}>
        <MetricTabs
          aria-label={t("kaeso.overview.metric", "Metric to chart")}
          controls="overview-chart"
          loading={o.loading}
          value={metric}
          onValueChange={(v) => setMetric(v as MetricId)}
          items={ids.map((id) => {
            const c = changeOf(o, id);
            const m = METRICS[id];
            if (o.daily.isError) return { id, label: m.label(), value: "—", detail: t("kaeso.usage.tileFailed", "Couldn't load") };
            return {
              id,
              label: m.label(),
              value: m.format(metricTotal(id, o.rows), o.money),
              ...(c ? { change: c } : {}),
              detail:
                id === "cost" && o.now.unpriced
                  ? t("kaeso.usage.unpriced", "{count, plural, one {# request} other {# requests}} unknown", { count: o.now.unpriced })
                  : c
                    ? o.compare
                    : o.single && o.live
                      ? t("kaeso.overview.soFarToday", "So far today")
                      : undefined,
            };
          })}
        />
        <ChartCell o={o} metric={metric} />
      </Dashboard>
      {o.showCost && (
        <div className="mt-8 empty:hidden">
          <RatesNote money={o.money} from={o.from} />
        </div>
      )}
      <Section title={t("kaeso.overview.top", "Top usage")} rule={false}>
        <Dashboard aria-label={t("kaeso.overview.top", "Top usage")} busy={o.refreshing} columns={2} surface="cards">
          {top.map((d) => (
            <TopCell key={d} o={o} dim={d} metric={metric} />
          ))}
        </Dashboard>
      </Section>
    </>
  );
}
