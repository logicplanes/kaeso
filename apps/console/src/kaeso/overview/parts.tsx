import { useState } from "react";
import { useNavigate } from "@tanstack/react-router";
import { keyLogFilter } from "~/features/project/sources/names";
import {
  BarChart,
  CellHeader,
  ModelLabel,
  Text,
  TimeseriesChart,
  wholeShares,
  type RankItem,
  type TimeSeries,
  Button,
  Legend,
  icons,
  type BarChartProps,
  type ModelLabelProps,
  type TimeseriesChartProps,
} from "@logicplanes/kaeso-ui";
import { formatNumber } from "@logicplanes/kaeso-ui/format";
import { NameOnItsWay } from "~/kaeso/by-id";
import { ProjectPicture } from "~/kaeso/project-picture";
import type { UsageRow } from "~/api/generated/types";
import { bucketAxisLabel, bucketLabel, partialBuckets, spansYears } from "~/format/buckets";
import { dayLabel, utcDay } from "~/format/period";
import { t } from "~/i18n";
import { projectPath } from "~/shell/pages";
import { usePhone } from "~/shell/use-phone";
import type { Overview } from "./data";
import { formatRate, METRICS, PREVIOUS, type Metric, type MetricId, type Ranked } from "./metrics";
import { utcTimeFormat } from "./timeline";

export const hourLabel = utcTimeFormat({ weekday: "short", day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });

/** The period as the request logs and the breakdown tabs read it from their address. */
// Analytics counts by UTC day, and the request log reads days in the install's time zone unless told otherwise.
export const logsRange = (days: { from: string; to: string }) => `from=${days.from}&to=${days.to}&utc=true`;
export const tabRange = (o: Overview) => (o.period ? `period=${o.period}` : `from=${o.from}&to=${o.to}`);

/** What a chart draws of each day: a metric, or a count that is none of its own. */
export type Drawn = Pick<Metric, "label" | "color" | "of" | "format">;

/** The requests that failed, whose rate is the metric. */
export const FAILED: Drawn = {
  label: () => t("kaeso.overview.failed", "Failed requests"),
  color: METRICS.errors.color,
  of: (r) => r?.errors ?? 0,
  format: (v) => formatNumber(v),
};

/** The heights of a view's leading chart. */
export const CHART = 280;
export const PHONE_CHART = 208;

const ROWS = 5;
const FEWEST_ROWS = 3;

/**
 * The room a ranking keeps: that of its rows, so a grouping with few of them leaves no gap, at one height for every ranking of
 * it. While another period loads it stays as it was, so nothing under it moves twice. On a first load nobody knows how many
 * rows there will be, so what stands under a ranking waits for `useOnce`.
 */
export function useRoom(loading: boolean, ...counts: number[]): number {
  const [last, setLast] = useState(ROWS);
  const room = loading ? last : Math.min(ROWS, Math.max(FEWEST_ROWS, ...counts));
  if (room !== last) setLast(room);
  return room;
}

/** Whether something has been known since the page came: what may move until then isn't drawn before. */
export function useOnce(known: boolean): boolean {
  const [once, setOnce] = useState(known);
  if (known && !once) setOnce(true);
  return once || known;
}

/** Of two rankings side by side the second stands under the first where there is one column, and waits there. A phone never draws it before. */
export const BESIDE = "hidden @dashboard-2:flex";

function series(o: Overview, id: string, m: Drawn): TimeSeries[] {
  const now: TimeSeries = {
    id,
    label: o.compare ? t("kaeso.overview.thisPeriod", "This period") : m.label(),
    color: m.color,
    points: o.points.map((x) => ({ t: x.t, v: m.of(x.row) })),
  };
  if (!o.prevRows) return [now];
  return [
    now,
    { id: `${id}-before`, label: o.compareLabel, color: PREVIOUS, dashed: true, points: o.points.map((x, i) => ({ t: x.t, v: m.of(o.prevPoints[i]?.row) })) },
  ];
}

export type ChartView = "chart" | "table";

/** What a chart draws a point for; a single day without the request log stands among the fourteen days up to it. */
export const perBucket = (o: Overview, context = false) =>
  context
    ? t("kaeso.overview.lastDays", "Per day, the last 14 days, UTC")
    : t("kaeso.overview.per", "Per {granularity, select, hour {hour} week {week} month {month} other {day}}, UTC", { granularity: o.step ?? o.g });

/** What stands at the end of the line above every chart: the dotted line's name, and the way to the numbers as a table. */
export function ChartActions({ o, compared, view, onView }: { o: Overview; compared: boolean; view: ChartView; onView: (view: ChartView) => void }) {
  return (
    <>
      {compared && (o.prevRows || (o.compare && o.loading)) && <Legend items={[{ id: "before", label: o.compareLabel, color: PREVIOUS, dashed: true }]} />}
      <Button
        size="sm"
        variant="quiet"
        icon={view === "chart" ? icons.list : icons.chart}
        aria-label={view === "chart" ? t("kaeso.home.viewTable", "View as table") : t("kaeso.home.viewChart", "View as chart")}
        disabled={o.pointsLoading || o.daily.isError || o.rows.length === 0}
        onClick={() => onView(view === "chart" ? "table" : "chart")}
      />
    </>
  );
}

/** The same line inside a cell, between its figure and its chart, as a cell's own title line stands. */
export function ChartLine({
  context = false,
  ...actions
}: {
  o: Overview;
  context?: boolean;
  compared: boolean;
  view: ChartView;
  onView: (view: ChartView) => void;
}) {
  return <CellHeader sub title={perBucket(actions.o, context)} actions={<ChartActions {...actions} />} />;
}

/** The period's chart of one metric: by the hour for a day or two, by the day, week or month beyond. */
export function MetricChart({
  o,
  id,
  drawn: m = METRICS[id],
  height,
  previous = true,
  none,
  ...look
}: {
  o: Overview;
  id: MetricId;
  /** Drawn in place of the metric. */
  drawn?: Drawn;
  height: number;
  previous?: boolean;
  /** Says that there was nothing to draw, where a period with requests can have none of it. */
  none?: string | undefined;
} & Pick<TimeseriesChartProps, "view">) {
  const lines = series(o, id, m);
  const nothing = o.rows.length === 0 && !(previous && o.prevRows);
  const flat = none !== undefined && lines.every((s) => s.points.every((p) => !p.v));
  const withYear = spansYears(o.from, o.to, o.g);
  return (
    <TimeseriesChart
      aria-label={m.label()}
      series={previous ? lines : lines.slice(0, 1)}
      kind="area"
      height={height}
      hideLegend
      {...look}
      shares={false}
      formatValue={(v) => m.format(v, o.money)}
      loading={o.pointsLoading}
      error={o.daily.isError && t("kaeso.usage.chartFailed", "Couldn't load this chart")}
      onRetry={() => void o.daily.refetch()}
      // Without its days it is a plain plate: they would be drawn as zero.
      empty={o.pointsLoading || nothing || flat}
      emptyText={flat && !nothing ? none : t("kaeso.usage.noRequests", "No requests in this period")}
      timeZone="UTC"
      {...(o.step
        ? { tickAt: "time" as const, formatTime: hourLabel, partial: { ongoing: o.live } }
        : {
            tickAt: "points" as const,
            formatTime: (time: Date) => bucketLabel(utcDay(time), o.g, withYear),
            formatTick: (time: Date) => bucketAxisLabel(utcDay(time), o.g),
            partial: partialBuckets(o.from, o.to, o.g, utcDay(new Date())),
          })}
    />
  );
}

/** A single day without the request log has one point, so it stands among the fourteen days up to it. */
export function DayContext({
  o,
  context,
  metric,
  drawn: m = METRICS[metric],
  height,
  ...look
}: {
  o: Overview;
  context: NonNullable<Overview["context"]>;
  metric: MetricId;
  drawn?: Drawn;
  height: number;
} & Pick<BarChartProps, "view">) {
  const days = context.days;
  const last = days.length - 1;
  return (
    <BarChart
      aria-label={m.label()}
      categories={days.map((d) => dayLabel(d.day))}
      dates={days.map((d) => d.day)}
      series={[
        {
          id: "earlier",
          label: t("kaeso.overview.earlierDays", "Earlier days"),
          color: "var(--k-fill-3)",
          values: days.map((d, i) => (i === last ? 0 : m.of(d.row))),
        },
        { id: "today", label: dayLabel(o.to), color: m.color, values: days.map((d, i) => (i === last ? m.of(d.row) : 0)) },
      ]}
      layout="stacked"
      {...look}
      shares={false}
      height={height}
      formatValue={(v) => m.format(v, o.money)}
      loading={context.query.isPending}
      empty={days.every((d) => !d.row)}
      emptyText={t("kaeso.usage.noRequests", "No requests in this period")}
    />
  );
}

/** A model in a ranking: on a phone its id stands under its name instead of losing its end beside it. */
export function RankModel(props: ModelLabelProps) {
  return <ModelLabel {...props} stacked={usePhone()} />;
}

function entityLabel(o: Overview, dim: Ranked, { key, name: kpmrName }: UsageRow) {
  if (dim === "model") {
    const [provider = "", ...rest] = key.split("/");
    const model = rest.join("/");
    if (!model) return <Text tone="secondary">{o.modelName(key)}</Text>;
    const name = o.modelName(key, kpmrName);
    return (
      <RankModel
        className="max-w-full"
        provider={provider}
        providerName={o.providers.name(provider)}
        model={model}
        mark={!!provider}
        {...(name !== model ? { name } : {})}
      />
    );
  }
  if (dim === "project") {
    const p = o.projectOf(key);
    return (
      <>
        <ProjectPicture org={o.org} project={p ?? { id: key, name: key }} />
        <span className="min-w-0 truncate">{p?.name ?? key}</span>
      </>
    );
  }
  const { name, waits } = o.keyLabelled(key);
  return waits ? <NameOnItsWay /> : <span className="min-w-0 truncate">{name}</span>;
}

/** The rows of one grouping, largest first by the metric, each with its share and its change against the period before. */
export function rank(
  o: Overview,
  dim: Ranked,
  metric: MetricId,
  limit: number,
): { items: RankItem[]; loading: boolean; count: number; listed: number; failed: boolean; retry: (() => unknown) | undefined } {
  const q = o.grouped[dim];
  const changes = o.changes[dim];
  const m = METRICS[metric];
  const rows = [...(q?.data ?? [])].filter((r) => m.rank(r) > 0).sort((a, b) => m.rank(b) - m.rank(a));
  const total = rows.reduce((a, r) => a + m.rank(r), 0) || 1;
  const shares = wholeShares(rows.map(m.rank));
  return {
    loading: !q || q.isPending || o.namesLoading,
    failed: !!q?.isError,
    retry: q?.refetch,
    count: rows.length,
    // Every row of the grouping, as its own view lists them, whatever the metric ranks.
    listed: q?.data?.length ?? 0,
    items: rows.slice(0, limit).map((r, i) => ({
      id: r.key,
      label: entityLabel(o, dim, r),
      value: m.formatRank(m.rank(r), o.money),
      secondary: metric === "errors" ? formatRate(r.errors / r.requests) : shares[i],
      change: changes?.of(metric, r),
      share: m.rank(r) / total,
    })),
  };
}

/** Where a row of a grouping leads: the project itself, or the request logs of the period with the row's filter. */
export function useOpenRow(o: Overview, dim: Ranked, failed: boolean): ((id: string) => void) | undefined {
  const navigate = useNavigate();
  if (dim === "project") return (id) => void navigate({ href: projectPath(o.org, id) });
  if (!o.project || !o.showErrors) return undefined;
  const logs = `${projectPath(o.org, o.project)}/logs`;
  const filter = (id: string) => {
    const [provider = "", ...model] = id.split("/");
    return new URLSearchParams(dim === "model" ? { model: model.join("/"), provider } : keyLogFilter(id)).toString();
  };
  return (id) => void navigate({ href: `${logs}?${filter(id)}${failed ? "&failed=true" : ""}&${logsRange(o)}` });
}
