import { useState } from "react";
import { useNavigate } from "@tanstack/react-router";
import {
  BarChart,
  Button,
  CellInset,
  Dashboard,
  DashboardCell,
  RankList,
  Readout,
  Text,
  UsageBreakdown,
  wholeShares,
  type RankItem,
} from "@logicplanes/kaeso-ui";
import { formatDuration, formatNumber, formatTokens } from "@logicplanes/kaeso-ui/format";
import type { UsageRow } from "~/api/generated/types";
import { bucketLabel, spansYears } from "~/format/buckets";
import { errorKindLabel } from "~/format/labels";
import { dayFormat, utcDay } from "~/format/period";
import { t } from "~/i18n";
import { projectPath } from "~/shell/pages";
import { ChartLine, DayContext, hourLabel, logsRange, MetricChart, rank, useOpenRow, type ChartView } from "./parts";
import type { Overview } from "./data";
import { Limit } from "./limit";
import { cacheHit, formatRate, formatShare, METRICS, metricTotal } from "./metrics";
import { utcTimeFormat } from "./timeline";

const monthName = dayFormat({ month: "long" });
const hourOf = utcTimeFormat({ day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });
const ROWS = 5;
const LEAD_HEIGHT = 240;
// A 95th percentile of a handful of requests is one slow request, not a slow hour.
const BUSY_HOUR = 10;

function FailedCell({ o }: { o: Overview }) {
  const [view, setView] = useState<ChartView>("chart");
  const title = t("kaeso.overview.failed", "Failed requests");
  const withYear = spansYears(o.from, o.to, o.g);
  return (
    <DashboardCell
      className="col-span-full"
      title={title}
      {...(o.project && o.showErrors ? { href: `${projectPath(o.org, o.project)}/logs?failed=true&${logsRange(o)}` } : {})}
    >
      <Readout
        {...(o.lost
          ? { value: "—" }
          : {
              value: formatNumber(o.now.errors),
              detail: o.now.requests
                ? t("kaeso.overview.ofRequests", "{rate} of requests", { rate: formatRate(o.now.errors / o.now.requests) })
                : t("kaeso.usage.noRequests", "No requests in this period"),
            })}
        loading={o.loading}
      />
      <CellInset grow>
        <div className="mt-auto flex flex-col">
          <ChartLine o={o} compared={false} view={view} onView={setView} />
          <div className="mt-8">
            <BarChart
              view={view}
              aria-label={t("kaeso.overview.failedPerBucket", "Failed requests over the period")}
              categories={o.points.map((p) => (o.step ? hourLabel(p.t) : bucketLabel(utcDay(p.t), o.g, withYear)))}
              dates={o.points.map((p) => p.t)}
              series={[{ id: "failed", label: title, color: METRICS.errors.color, values: o.points.map((p) => p.row?.errors ?? 0) }]}
              shares={false}
              height={LEAD_HEIGHT}
              formatValue={formatNumber}
              loading={o.pointsLoading}
              error={o.daily.isError && t("kaeso.usage.chartFailed", "Couldn't load this chart")}
              onRetry={() => void o.daily.refetch()}
              // Without its days it is a plain plate: they would stand at zero.
              empty={o.pointsLoading || o.now.errors === 0}
              emptyText={t("project.overview.noErrors", "No failed requests")}
            />
          </div>
        </div>
      </CellInset>
    </DashboardCell>
  );
}

function KindsCell({ o, failures }: { o: Overview; failures: NonNullable<Overview["failures"]> }) {
  const navigate = useNavigate();
  const title = t("kaeso.overview.failedByKind", "Failures by kind");
  const counts = new Map<string, number>();
  for (const b of failures.data ?? []) counts.set(b.key ?? "", (counts.get(b.key ?? "") ?? 0) + b.requests);
  const kinds = [...counts].sort((a, b) => b[1] - a[1]);
  const shares = wholeShares(kinds.map(([, n]) => n));
  const items: RankItem[] = kinds.slice(0, ROWS).map(([kind, n], i) => ({
    id: kind,
    label: <span className="min-w-0 truncate">{kind ? errorKindLabel(kind) : t("kaeso.overview.otherFailures", "Other failures")}</span>,
    secondary: shares[i],
    value: formatNumber(n),
    share: n,
  }));
  const logs = o.project && o.showErrors ? `${projectPath(o.org, o.project)}/logs` : undefined;
  return (
    <DashboardCell className="@dashboard-2:col-span-1" title={title}>
      <RankList
        aria-label={title}
        items={items}
        loading={failures.isPending}
        error={failures.isError}
        onRetry={failures.refetch}
        rows={ROWS}
        empty={t("project.overview.noErrors", "No failed requests")}
        {...(logs
          ? { onOpen: (kind: string) => void navigate({ href: `${logs}?failed=true${kind ? `&error=${encodeURIComponent(kind)}` : ""}&${logsRange(o)}` }) }
          : {})}
      />
    </DashboardCell>
  );
}

function FailedByCell({ o }: { o: Overview }) {
  const dim = o.project ? "model" : "project";
  const title = o.project ? t("kaeso.overview.failedByModel", "Failed requests by model") : t("kaeso.overview.failedByProject", "Failed requests by project");
  const r = rank(o, dim, "errors", ROWS);
  const open = useOpenRow(o, dim, true);
  return (
    <DashboardCell className="@dashboard-2:col-span-1" title={title}>
      <RankList
        aria-label={title}
        items={r.items}
        loading={r.loading}
        error={r.failed}
        onRetry={r.retry}
        rows={ROWS}
        empty={t("project.overview.noErrors", "No failed requests")}
        {...(open ? { onOpen: open } : {})}
      />
    </DashboardCell>
  );
}

function SlowestCell({ o, hours, className }: { o: Overview; hours: NonNullable<Overview["hours"]>; className: string }) {
  const navigate = useNavigate();
  const title = t("kaeso.overview.slowest", "Slowest hours, 95th percentile");
  // An hour of only observed requests whose source sends no timing has no latency.
  const all = (hours.data ?? []).flatMap((b) => (b.duration_p95_ms == null ? [] : [{ ...b, p95: b.duration_p95_ms }]));
  const busy = all.filter((b) => b.requests >= BUSY_HOUR);
  const items: RankItem[] = [...(busy.length ? busy : all)]
    .sort((a, b) => b.p95 - a.p95)
    .slice(0, ROWS)
    .map((b) => ({
      id: b.start,
      label: <span className="min-w-0 truncate">{hourOf(new Date(b.start))}</span>,
      secondary: t("kaeso.analytics.ofRequests", "{requests} requests", { requests: formatNumber(b.requests) }),
      value: formatDuration(b.p95),
      share: b.p95,
    }));
  const logs = o.project && o.showErrors ? `${projectPath(o.org, o.project)}/logs` : undefined;
  // Every listed hour is one of these.
  const p95 = new Map(all.map((b) => [b.start, b.p95]));
  return (
    <DashboardCell className={className} title={title}>
      <RankList
        aria-label={title}
        items={items}
        loading={hours.isPending}
        error={hours.isError}
        onRetry={hours.refetch}
        rows={ROWS}
        empty={t("kaeso.overview.nothing", "Nothing in this period")}
        {...(logs
          ? {
              // That day's requests at least as slow as the hour's 95th percentile.
              onOpen: (start: string) => {
                const day = utcDay(new Date(start));
                void navigate({ href: `${logs}?from=${day}&to=${day}&utc=true&min_duration_ms=${String(p95.get(start))}` });
              },
            }
          : {})}
      />
    </DashboardCell>
  );
}

export function Reliability({ o }: { o: Overview }) {
  return (
    <Dashboard aria-label={t("kaeso.overview.reliability", "Reliability")} busy={o.refreshing} columns={2} headingLevel={2} surface="cards">
      <FailedCell o={o} />
      {o.failures && <KindsCell o={o} failures={o.failures} />}
      <FailedByCell o={o} />
      {o.hours && <SlowestCell o={o} hours={o.hours} className={o.failures ? "col-span-full" : "@dashboard-2:col-span-1"} />}
    </Dashboard>
  );
}

function CostCell({ o }: { o: Overview }) {
  const [view, setView] = useState<ChartView>("chart");
  const cost = metricTotal("cost", o.rows);
  return (
    <DashboardCell className="col-span-full" title={METRICS.cost.label()}>
      <Readout value={o.lost ? "—" : METRICS.cost.format(cost, o.money)} loading={o.loading} />
      <CellInset grow>
        <ChartLine o={o} context={!!o.context && !o.step} compared={!o.context || !!o.step} view={view} onView={setView} />
        <div className="mt-8">
          {o.context && !o.step ? (
            <DayContext o={o} context={o.context} metric="cost" height={LEAD_HEIGHT} view={view} />
          ) : (
            <MetricChart o={o} id="cost" height={LEAD_HEIGHT} view={view} />
          )}
        </div>
      </CellInset>
    </DashboardCell>
  );
}

function CacheCell({ o }: { o: Overview }) {
  const [view, setView] = useState<ChartView>("chart");
  const hit = cacheHit(o.rows);
  const read = o.rows.reduce((a, r) => a + r.cache_read_tokens, 0);
  return (
    <DashboardCell className="@dashboard-2:col-span-1" title={t("kaeso.overview.cacheHit", "Cache hit")}>
      <Readout
        value={hit === null ? "—" : formatShare(hit)}
        {...(o.lost ? {} : { detail: t("kaeso.overview.cacheRead", "{tokens} input tokens from cache", { tokens: formatTokens(read) }) })}
        loading={o.loading}
      />
      <CellInset grow>
        <div className="mt-auto flex flex-col">
          <ChartLine o={o} context={!!o.context && !o.step} compared={false} view={view} onView={setView} />
          <div className="mt-8">
            {o.context && !o.step ? (
              <DayContext o={o} context={o.context} metric="cache" height={132} view={view} />
            ) : (
              <MetricChart o={o} id="cache" height={132} previous={false} view={view} />
            )}
          </div>
        </div>
      </CellInset>
    </DashboardCell>
  );
}

function TokenCell({ o }: { o: Overview }) {
  const sum = (f: (r: UsageRow) => number) => o.rows.reduce((a, r) => a + f(r), 0);
  const n = o.now.requests || 1;
  const input = sum((r) => r.input_tokens + r.cache_read_tokens + r.cache_write_tokens);
  return (
    <DashboardCell className="@dashboard-2:col-span-1" title={t("kaeso.overview.tokenMix", "Tokens per request")}>
      <Readout
        {...(o.lost
          ? { value: "—" }
          : {
              value: formatTokens(Math.round(o.now.tokens / n)),
              detail: t("kaeso.overview.inOut", "{input} in, {output} out", {
                input: formatTokens(Math.round(input / n)),
                output: formatTokens(Math.round(sum((r) => r.output_tokens) / n)),
              }),
            })}
        loading={o.loading}
      />
      {!o.lost && (
        <CellInset>
          <div className="flex flex-col">
            <div className="mt-20">
              <UsageBreakdown
                loading={o.loading}
                tokens={{
                  input: sum((r) => r.input_tokens),
                  cacheRead: sum((r) => r.cache_read_tokens),
                  cacheWrite: sum((r) => r.cache_write_tokens),
                  output: sum((r) => r.output_tokens - r.reasoning_tokens),
                  reasoning: sum((r) => r.reasoning_tokens),
                }}
              />
            </div>
          </div>
        </CellInset>
      )}
    </DashboardCell>
  );
}

export const efficiencyTitle = (o: Pick<Overview, "showCost">) =>
  o.showCost ? t("kaeso.overview.costEfficiency", "Cost and efficiency") : t("kaeso.overview.efficiency", "Efficiency");

export function Efficiency({ o }: { o: Overview }) {
  return (
    <Dashboard aria-label={efficiencyTitle(o)} busy={o.refreshing} columns={2} headingLevel={2} surface="cards">
      {o.showCost && <CostCell o={o} />}
      {o.showCost && <ForecastCell o={o} />}
      <TokenCell o={o} />
      {o.showCost && <CostSplitCell o={o} />}
      <CacheCell o={o} />
    </Dashboard>
  );
}

function ForecastCell({ o }: { o: Overview }) {
  const month = o.forecast ? monthName(o.forecast.month) : monthName(utcDay(new Date()));
  return (
    <DashboardCell
      className="@dashboard-2:col-span-1"
      title={t("kaeso.overview.forecast", "Forecast for {month}", { month })}
      actions={
        o.project &&
        o.can("limits.view") && (
          <Button size="sm" variant="quiet" href={`${projectPath(o.org, o.project)}/limits`}>
            {t("kaeso.overview.limits", "Limits")}
          </Button>
        )
      }
    >
      <Readout
        value={o.forecast ? o.money.period(o.forecast.projected.toFixed(2)) : "—"}
        {...(o.forecast
          ? { detail: t("kaeso.overview.soFar", "{amount} so far, at the last 7 days' pace", { amount: o.money.period(o.forecast.soFar.toFixed(2)) }) }
          : {})}
        loading={o.forecastLoading}
      />
      {o.spend && (
        <CellInset>
          <div className="mt-20">
            <Limit limit={o.spend} />
          </div>
        </CellInset>
      )}
    </DashboardCell>
  );
}

function CostSplitCell({ o }: { o: Overview }) {
  const dim = o.project ? "model" : "project";
  const title = o.project ? t("kaeso.overview.costByModel", "Cost by model") : t("kaeso.overview.costByProject", "Cost by project");
  const r = rank(o, dim, "cost", ROWS);
  const open = useOpenRow(o, dim, false);
  return (
    <DashboardCell className="@dashboard-2:col-span-1" title={title}>
      <RankList
        aria-label={title}
        items={r.items}
        loading={r.loading}
        error={r.failed}
        onRetry={r.retry}
        rows={ROWS}
        empty={t("kaeso.overview.noCost", "No cost in this period")}
        {...(open ? { onOpen: open } : {})}
      />
      {o.now.unpriced > 0 && (
        <CellInset>
          <Text as="p" variant="caption" tone="tertiary" className="mt-12">
            {t(
              "kaeso.analytics.costShareUnpriced",
              "{count, plural, one {# request without a price isn't included.} other {# requests without a price aren't included.}}",
              { count: o.now.unpriced },
            )}
          </Text>
        </CellInset>
      )}
    </DashboardCell>
  );
}
