import type { ReactNode } from "react";
import { useNavigate } from "@tanstack/react-router";
import { Dashboard, DashboardCell, RankList, wholeShares } from "@logicplanes/kaeso-ui";
import type { UsageRow } from "~/api/generated/types";
import { t } from "~/i18n";
import { UsageTabs } from "./control-room";
import type { Overview } from "./data";
import { formatRate, type MetricId, METRICS } from "./metrics";
import { useRoom } from "./parts";
import { useRowChanges } from "./row-changes";
import { isTimelineBy, type AnalyticsSearch } from "./views";

export type BreakdownBy = NonNullable<AnalyticsSearch["by"]> | "billed_to";

const ROWS = 5;

export const breakdownMetrics = (o: Pick<Overview, "showCost">): MetricId[] => ["requests", "tokens", ...(o.showCost ? (["cost"] as const) : []), "errors"];

const rankTitle = (metric: MetricId, by: BreakdownBy) =>
  t(
    "kaeso.analytics.rankedBy",
    "{metric} {by, select, route {by route} client {by client} repository {by repository} branch {by branch} source {by source} billed_to {by key that paid} other {}}",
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
  // The hourly timeline behind a client, a repository or a branch is too long a read to repeat for the period before.
  const timeline = isTimelineBy(by);
  const group = timeline ? "day" : by;
  const changes = useRowChanges(o.comparison, group, !timeline);
  const total = rows.data.reduce((a, r) => a + m.rank(r), 0) || 1;
  const ranked = rows.data.filter((r) => m.rank(r) > 0).sort((a, b) => m.rank(b) - m.rank(a));
  const top = ranked.slice(0, ROWS);
  // Dozens of clients are known, so the ranking says what those under it come to together.
  const rest = by === "client" ? ranked.slice(ROWS) : [];
  const sum = (of: (r: UsageRow) => number) => rest.reduce((n, r) => n + of(r), 0);
  const shares = wholeShares(rest.length > 0 ? [...top.map(m.rank), sum(m.rank)] : ranked.map(m.rank));
  const hrefs = new Map(top.map((r) => [r.key, rows.href?.(r, metric === "errors")]));
  const room = useRoom(rows.loading, rows.data.length);
  const title = rankTitle(metric, by);
  return (
    <DashboardCell className="col-span-full" title={title} lead={lead}>
      <div id="overview-chart">
        <RankList
          aria-label={title}
          items={[
            ...top.map((r, i) => ({
              id: r.key,
              label: rows.label(r),
              value: m.formatRank(m.rank(r), o.money),
              secondary: metric === "errors" ? formatRate(r.errors / r.requests) : shares[i],
              change: changes.of(metric, r),
              share: m.rank(r) / total,
              opens: hrefs.get(r.key) !== undefined,
            })),
            ...(rest.length > 0
              ? [
                  {
                    id: "+rest",
                    label: t("kaeso.analytics.moreClients", "{count, plural, one {# more client} other {# more clients}}", { count: rest.length }),
                    value: m.formatRank(sum(m.rank), o.money),
                    secondary: metric === "errors" ? formatRate(sum((r) => r.errors) / sum((r) => r.requests)) : shares[ROWS],
                    share: sum(m.rank) / total,
                    opens: false,
                  },
                ]
              : []),
          ]}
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

/** What leads a breakdown: the period's figures, and the largest rows in the chosen one. By time they stand alone: the Overview tab draws their course, and the table under them follows the one chosen. */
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
      {by === "day" ? <DashboardCell className="col-span-full" lead={lead} /> : <RankingCell o={o} by={by} metric={metric} rows={rows} lead={lead} />}
    </Dashboard>
  );
}
