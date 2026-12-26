import { useState } from "react";
import { useNavigate } from "@tanstack/react-router";
import { Button, CellInset, Dashboard, DashboardCell, RankList, Readout, Text, UsageBreakdown, wholeShares, type RankItem } from "@logicplanes/kaeso-ui";
import { formatNumber, formatTokens } from "@logicplanes/kaeso-ui/format";
import { timeTaken } from "~/format/time-taken";
import type { UsageRow } from "~/api/generated/types";
import { errorKindLabel } from "~/format/labels";
import { dayFormat, utcDay } from "~/format/period";
import { t } from "~/i18n";
import { projectPath } from "~/shell/pages";
import { usePhone } from "~/shell/use-phone";
import { figureChange } from "./figures";
import {
  BESIDE,
  CHART,
  ChartLine,
  DayContext,
  FAILED,
  logsRange,
  MetricChart,
  PHONE_CHART,
  rank,
  useOnce,
  useRoom,
  useOpenRow,
  type ChartView,
  type Drawn,
} from "./parts";
import type { Overview } from "./data";
import { Limit } from "./limit";
import { cacheHit, formatRate, formatShare, METRICS, metricTotal, type MetricId } from "./metrics";
import { utcTimeFormat } from "./timeline";

const monthName = dayFormat({ month: "long" });
const hourOf = utcTimeFormat({ day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });
const ROWS = 5;
// A 95th percentile of a handful of requests is one slow request, not a slow hour.
const BUSY_HOUR = 10;

/** A view's leading chart: its line, the days before dotted, and by the day around a single one the log has no hours of. */
function LeadChart({ o, id, drawn, height, none }: { o: Overview; id: MetricId; drawn?: Drawn; height?: number; none?: string }) {
  const [view, setView] = useState<ChartView>("chart");
  const phone = usePhone();
  const context = o.context && !o.step ? o.context : undefined;
  const look = { o, height: height ?? (phone ? PHONE_CHART : CHART), view, ...(drawn ? { drawn } : {}) };
  // The small one stands alone: a second line in it says less than it hides.
  const compared = !context && height === undefined;
  return (
    <div className="mt-auto flex flex-col">
      <ChartLine o={o} context={!!context} compared={compared} view={view} onView={setView} />
      <CellInset>
        <div className="mt-8">
          {context ? <DayContext {...look} context={context} metric={id} /> : <MetricChart {...look} id={id} previous={compared} none={none} />}
        </div>
      </CellInset>
    </div>
  );
}

function FailedCell({ o }: { o: Overview }) {
  return (
    <DashboardCell
      className="col-span-full"
      title={FAILED.label()}
      {...(o.project && o.showErrors ? { href: `${projectPath(o.org, o.project)}/logs?failed=true&${logsRange(o)}` } : {})}
    >
      <Readout
        {...(o.lost
          ? { value: "—" }
          : {
              value: formatNumber(o.now.errors),
              change: figureChange("errors", o.against, o.now.requests > 0).change,
              detail: o.now.requests
                ? t("kaeso.overview.ofRequests", "{rate} of requests", { rate: formatRate(o.now.errors / o.now.requests) })
                : t("kaeso.usage.noRequests", "No requests in this period"),
            })}
        loading={o.loading}
      />
      <LeadChart o={o} id="errors" drawn={FAILED} {...(o.now.errors ? {} : { none: t("project.overview.noErrors", "No failed requests") })} />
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
  const room = useRoom(failures.isPending, items.length);
  const logs = o.project && o.showErrors ? `${projectPath(o.org, o.project)}/logs` : undefined;
  return (
    <DashboardCell className="@dashboard-2:col-span-1" title={title}>
      <RankList
        aria-label={title}
        items={items}
        loading={failures.isPending}
        error={failures.isError}
        onRetry={failures.refetch}
        rows={room}
        empty={t("project.overview.noErrors", "No failed requests")}
        {...(logs
          ? { onOpen: (kind: string) => void navigate({ href: `${logs}?failed=true${kind ? `&error=${encodeURIComponent(kind)}` : ""}&${logsRange(o)}` }) }
          : {})}
      />
    </DashboardCell>
  );
}

function FailedByCell({ o, wide }: { o: Overview; wide: boolean }) {
  const dim = o.project ? "model" : "project";
  const title = o.project ? t("kaeso.overview.failedByModel", "Failed requests by model") : t("kaeso.overview.failedByProject", "Failed requests by project");
  const r = rank(o, dim, "errors", ROWS);
  const room = useRoom(r.loading, r.items.length);
  const open = useOpenRow(o, dim, true);
  return (
    <DashboardCell className={wide ? "col-span-full" : "@dashboard-2:col-span-1"} title={title}>
      <RankList
        aria-label={title}
        items={r.items}
        loading={r.loading}
        error={r.failed}
        onRetry={r.retry}
        rows={room}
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
      // No plate behind them: the slowest hours are all nearly as slow.
      value: timeTaken(b.p95),
    }));
  const room = useRoom(hours.isPending, items.length);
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
        rows={room}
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
  const phone = usePhone();
  const kinds = useOnce(!o.failures?.isPending);
  const above = useOnce(kinds && !o.hours?.isPending);
  return (
    <Dashboard aria-label={t("kaeso.overview.reliability", "Reliability")} busy={o.refreshing} columns={2} headingLevel={2} surface="cards">
      <FailedCell o={o} />
      {o.failures && <KindsCell o={o} failures={o.failures} />}
      {/* Two short lists beside each other, and the one with names and changes over the whole width. */}
      {o.hours && (kinds || !phone) && <SlowestCell o={o} hours={o.hours} className={kinds ? "@dashboard-2:col-span-1" : BESIDE} />}
      {above && <FailedByCell o={o} wide={!!o.failures === !!o.hours} />}
    </Dashboard>
  );
}

function CostCell({ o }: { o: Overview }) {
  const cost = metricTotal("cost", o.rows);
  const priced = o.now.requests - o.now.unpriced;
  const each = priced > 0 ? t("kaeso.overview.costEach", "{amount} per request", { amount: METRICS.cost.format(cost / priced, o.money) }) : undefined;
  return (
    <DashboardCell className="col-span-full" title={METRICS.cost.label()}>
      <Readout
        {...(o.lost
          ? { value: "—" }
          : {
              value: METRICS.cost.format(cost, o.money),
              change: figureChange("cost", o.against, o.now.requests > 0).change,
              detail: each ?? (o.now.requests ? undefined : t("kaeso.usage.noRequests", "No requests in this period")),
            })}
        loading={o.loading}
      />
      <LeadChart o={o} id="cost" />
    </DashboardCell>
  );
}

function CacheCell({ o, className }: { o: Overview; className: string }) {
  const hit = cacheHit(o.rows);
  const read = o.rows.reduce((a, r) => a + r.cache_read_tokens, 0);
  return (
    <DashboardCell className={className} title={t("kaeso.overview.cacheHit", "Cache hit")}>
      <Readout
        value={hit === null ? "—" : formatShare(hit)}
        {...(o.lost ? {} : { detail: t("kaeso.overview.cacheRead", "{tokens} input tokens from cache", { tokens: formatTokens(read) }) })}
        loading={o.loading}
      />
      <LeadChart o={o} id="cache" height={132} />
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
  const phone = usePhone();
  const ranking = o.grouped[o.project ? "model" : "project"];
  const split = useOnce(!o.showCost || (!!ranking && !ranking.isPending && !o.namesLoading));
  return (
    <Dashboard aria-label={efficiencyTitle(o)} busy={o.refreshing} columns={2} headingLevel={2} surface="cards">
      {o.showCost && <CostCell o={o} />}
      {o.showCost && <ForecastCell o={o} />}
      <TokenCell o={o} />
      {o.showCost && <CostSplitCell o={o} />}
      {(split || !phone) && <CacheCell o={o} className={split ? "@dashboard-2:col-span-1" : BESIDE} />}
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
  const room = useRoom(r.loading, r.items.length);
  const open = useOpenRow(o, dim, false);
  return (
    <DashboardCell className="@dashboard-2:col-span-1" title={title}>
      <RankList
        aria-label={title}
        items={r.items}
        loading={r.loading}
        error={r.failed}
        onRetry={r.retry}
        rows={room}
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
