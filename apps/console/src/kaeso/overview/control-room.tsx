import { useState, type ReactNode } from "react";
import { Button, CellInset, Dashboard, DashboardCell, MetricTabs, RankList, Section, Skeleton, Text } from "@logicplanes/kaeso-ui";
import { formatNumber } from "@logicplanes/kaeso-ui/format";
import { bucketLabel, spansYears } from "~/format/buckets";
import { utcDay } from "~/format/period";
import { t } from "~/i18n";
import { tRich } from "~/i18n/rich";
import { projectPath } from "~/shell/pages";
import { usePhone } from "~/shell/use-phone";
import type { Overview } from "./data";
import { METRICS, metricTotal, rankedBy, type MetricId, type Ranked } from "./metrics";
import { ChartActions, DayContext, hourLabel, MetricChart, perBucket, rank, tabRange, useOpenRow, type ChartView } from "./parts";
import { RatesNote } from "~/kaeso/rates-note";

const TOP = 5;
const CHART = 280;
const PHONE_CHART = 208;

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

/** The period's figures, and the chosen one over its course: one line says what is drawn, the chart follows, and under it what is normal. */
export function ChartCell({ o, metric, lead }: { o: Overview; metric: MetricId; lead: ReactNode }) {
  const [view, setView] = useState<ChartView>("chart");
  const phone = usePhone();
  const context = o.context && !o.step ? o.context : undefined;
  const note = context ? undefined : shape(o, metric);
  const height = phone ? PHONE_CHART : CHART;
  return (
    <DashboardCell
      className="col-span-full"
      lead={lead}
      title={perBucket(o, !!context)}
      actions={<ChartActions o={o} compared={!context} view={view} onView={setView} />}
    >
      <CellInset grow>
        <div id="overview-chart" className="mt-8">
          {context ? (
            <DayContext o={o} context={context} metric={metric} height={height} view={view} />
          ) : (
            <MetricChart o={o} id={metric} height={height} view={view} />
          )}
        </div>
        {/* Its line stays, loading or with nothing to say, so what follows never moves. */}
        <Text variant="small" tone="tertiary" lines={2} className="mt-8">
          {note ?? (!context && o.pointsLoading ? <Skeleton shape="word" className="w-240" /> : "\u00a0")}
        </Text>
      </CellInset>
    </DashboardCell>
  );
}

const DIM_VIEW: Record<Ranked, string> = { project: "projects", model: "models", key: "keys" };

function TopCell({ o, dim, metric }: { o: Overview; dim: Ranked; metric: MetricId }) {
  const r = rank(o, dim, metric, TOP);
  const title = rankedBy(dim, metric);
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

/** The period's figures, each a tab that charts it. */
export function UsageTabs({ o, ids, metric, onMetric }: { o: Overview; ids: MetricId[]; metric: MetricId; onMetric: (metric: MetricId) => void }) {
  return (
    <MetricTabs
      aria-label={t("kaeso.overview.metric", "Metric to chart")}
      controls="overview-chart"
      loading={o.loading}
      value={metric}
      onValueChange={(v) => onMetric(v as MetricId)}
      figures
      items={ids.map((id) => {
        const m = METRICS[id];
        if (o.daily.isError) return { id, label: m.label(), value: "—", detail: t("kaeso.usage.tileFailed", "Couldn't load") };
        return {
          id,
          label: m.label(),
          value: m.format(metricTotal(id, o.rows), o.money),
          detail:
            id === "cost" && o.now.unpriced
              ? t("kaeso.usage.unpriced", "{count, plural, one {# request} other {# requests}} unknown", { count: o.now.unpriced })
              : o.single && o.live
                ? t("kaeso.overview.soFarToday", "So far today")
                : undefined,
        };
      })}
    />
  );
}

export function ControlRoom({ o, initial = "requests" }: { o: Overview; initial?: MetricId | undefined }) {
  const [metric, setMetric] = useState<MetricId>(initial);
  const ids: MetricId[] = ["requests", "tokens", ...(o.showCost ? (["cost"] as const) : []), "errors", ...(o.toolsTab ? (["tools"] as const) : [])];
  const top: Ranked[] = o.project ? ["model", "key"] : ["project", "model"];
  const phone = usePhone();
  const tops = (
    <Dashboard aria-label={t("kaeso.overview.top", "Top usage")} busy={o.refreshing} columns={2} surface="cards" headingLevel={phone ? 2 : 3}>
      {top.map((d) => (
        <TopCell key={d} o={o} dim={d} metric={metric} />
      ))}
    </Dashboard>
  );
  return (
    <>
      <Dashboard aria-label={t("kaeso.overview.usage", "Usage in the period")} busy={o.refreshing} columns={2} surface="cards" headingLevel={2}>
        <ChartCell o={o} metric={metric} lead={<UsageTabs o={o} ids={ids} metric={metric} onMetric={setMetric} />} />
      </Dashboard>
      {o.showCost && (
        <div className="mt-8 empty:hidden">
          <RatesNote money={o.money} from={o.from} />
        </div>
      )}
      {/* On a phone the rankings' own titles say it; one more above them only pushes them down. */}
      {phone ? (
        <div className="mt-32">{tops}</div>
      ) : (
        <Section title={t("kaeso.overview.top", "Top usage")} rule={false}>
          {tops}
        </Section>
      )}
    </>
  );
}
