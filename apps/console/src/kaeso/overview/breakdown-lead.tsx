import type { ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { Dashboard, DashboardCell, RankList, wholeShares, type RankItem } from "@logicplanes/kaeso-ui";
import type { UsageRow } from "~/api/generated/types";
import { orgUsageQuery, projectUsageQuery } from "~/api/queries/usage";
import { previousPeriod } from "~/format/period";
import { t } from "~/i18n";
import { ChartCell, UsageTabs } from "./control-room";
import type { Overview } from "./data";
import { change, formatRate, type MetricId, METRICS } from "./metrics";
import { isTimelineBy, type AnalyticsSearch, type OrgAnalyticsSearch } from "./views";

export type BreakdownBy = NonNullable<AnalyticsSearch["by"] | OrgAnalyticsSearch["by"]>;

const ROWS = 5;
const FEWEST_ROWS = 3;

export const breakdownMetrics = (o: Pick<Overview, "showCost">): MetricId[] => ["requests", "tokens", ...(o.showCost ? (["cost"] as const) : []), "errors"];

const rankTitle = (metric: MetricId, by: BreakdownBy) =>
  t(
    "kaeso.analytics.rankedBy",
    "{metric} {by, select, project {by project} model {by model} key {by key} member {by member} route {by route} client {by client} repository {by repository} branch {by branch} source {by source} billed_to {by key that paid} other {}}",
    { metric: metric === "errors" ? t("kaeso.overview.failed", "Failed requests") : METRICS[metric].label(), by },
  );

export interface BreakdownRows {
  data: UsageRow[];
  label: (r: UsageRow) => ReactNode;
  /** Where a row leads, for the failed requests alone when asked; undefined when nothing lists what it counts. */
  href?: ((r: UsageRow, failed: boolean) => string | undefined) | undefined;
  loading: boolean;
  failed: boolean;
  onRetry: () => void;
}

function RankingCell({ o, by, metric, rows, lead }: { o: Overview; by: BreakdownBy; metric: MetricId; rows: BreakdownRows; lead: ReactNode }) {
  const navigate = useNavigate();
  const m = METRICS[metric];
  const before = previousPeriod(o.from, o.to);
  // The hourly timeline behind a client, a repository or a branch is too long a read to repeat for the period before.
  const timeline = by !== "billed_to" && by !== "project" && isTimelineBy(by);
  const group = timeline ? "day" : by;
  const previous = useQuery({
    ...(o.project ? projectUsageQuery(o.org, o.project, before.from, before.to, group) : orgUsageQuery(o.org, before.from, before.to, group)),
    enabled: o.canUsage && !!o.compare && !timeline,
  });
  const was = timeline || !previous.data ? undefined : new Map(previous.data.map((r) => [r.key, m.rank(r)]));
  const total = rows.data.reduce((a, r) => a + m.rank(r), 0) || 1;
  const ranked = rows.data.filter((r) => m.rank(r) > 0).sort((a, b) => m.rank(b) - m.rank(a));
  const shares = wholeShares(ranked.map(m.rank));
  const top = ranked.slice(0, ROWS);
  const moved = (r: UsageRow): Pick<RankItem, "change"> => {
    if (!was) return {};
    const c = change(m.rank(r), was.get(r.key));
    return { change: c === undefined ? t("kaeso.analytics.newInPeriod", "New") : { value: c, better: m.better } };
  };
  const hrefs = new Map(top.map((r) => [r.key, rows.href?.(r, metric === "errors")]));
  // A grouping with few rows closes up instead of leaving a gap, at one height for every metric.
  const room = rows.loading ? ROWS : Math.min(ROWS, Math.max(FEWEST_ROWS, rows.data.length));
  const title = rankTitle(metric, by);
  return (
    <DashboardCell className="col-span-full" title={title} lead={lead}>
      <div id="overview-chart">
        <RankList
          aria-label={title}
          items={top.map((r, i) => ({
            id: r.key,
            label: rows.label(r),
            value: m.formatRank(m.rank(r), o.money),
            secondary: metric === "errors" ? formatRate(r.errors / r.requests) : shares[i],
            ...moved(r),
            share: m.rank(r) / total,
            opens: hrefs.get(r.key) !== undefined,
          }))}
          loading={rows.loading}
          error={rows.failed}
          onRetry={rows.onRetry}
          rows={room}
          empty={metric === "errors" ? t("project.overview.noErrors", "No failed requests") : t("kaeso.overview.nothing", "Nothing in this period")}
          {...(rows.href ? { onOpen: (key: string) => void navigate({ href: hrefs.get(key) as string }) } : {})}
        />
      </div>
    </DashboardCell>
  );
}

/** What leads a breakdown: the period's figure in the chosen metric, over its course for a grouping by time and over the largest rows for any other. */
export function BreakdownLead({
  o,
  by,
  metric,
  onMetric,
  rows,
}: {
  o: Overview;
  by: BreakdownBy;
  metric: MetricId;
  onMetric: (metric: MetricId) => void;
  rows: BreakdownRows;
}) {
  const lead = <UsageTabs o={o} ids={breakdownMetrics(o)} metric={metric} onMetric={onMetric} />;
  return (
    <Dashboard aria-label={t("kaeso.overview.usage", "Usage in the period")} busy={o.refreshing} columns={2} surface="cards" headingLevel={2}>
      {by === "day" ? <ChartCell o={o} metric={metric} lead={lead} /> : <RankingCell o={o} by={by} metric={metric} rows={rows} lead={lead} />}
    </Dashboard>
  );
}
