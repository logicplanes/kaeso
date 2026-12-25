import type { ReactElement } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import {
  CellInset,
  DataTable,
  Dashboard,
  DashboardCell,
  Delta,
  Empty,
  RankList,
  Text,
  col,
  wholeShares,
  type Change,
  type RankItem,
} from "@logicplanes/kaeso-ui";
import { formatNumber, formatTokens } from "@logicplanes/kaeso-ui/format";
import type { UsageRow } from "~/api/generated/types";
import { orgUsageQuery, projectUsageQuery } from "~/api/queries/usage";
import { previousPeriod, shiftDay, utcDay } from "~/format/period";
import { columnWidth } from "~/format/text-width";
import { t } from "~/i18n";
import { ProjectPicture } from "~/kaeso/project-picture";
import { NameOnItsWay } from "~/kaeso/by-id";
import { totalTokens } from "~/kaeso/tokens";
import { costUnknown, costWidth, PHONE_NAME_MIN_WIDTH, mediaSummary, UsageCost, widest } from "~/kaeso/media-usage";
import { projectPath } from "~/shell/pages";
import { usePhone } from "~/shell/use-phone";
import type { Overview } from "./data";
import { cacheHit, type Dimension, formatRate, formatShare, type MetricId } from "./metrics";
import { BESIDE, logsRange, RankModel, useOnce, useRoom } from "./parts";
import { useRowChanges } from "./row-changes";
import { keyLogFilter } from "~/features/project/sources/names";

const VALUE_MAX = 168;
// How long the request log keeps a request unless told otherwise: older days have nothing to open.
const LOG_DAYS = 90;
const fit = (header: string, values: string[], min: number) => columnWidth(header, values, { min, max: VALUE_MAX });

interface Entity {
  key: string;
  requests: number;
  errors: number;
  tokens: number;
  cost: number;
  cache: number | null;
  row: UsageRow;
  known: boolean;
  /** Its requests on whole days more, or less, than on the days before; undefined until that is known. */
  delta: number | undefined;
  change: Change | string | undefined;
}

const TOP = 5;
// One failure in three requests is a failure, not an error rate.
const MIN_REQUESTS = 10;

export function dimensionTitle(dim: Dimension): string {
  switch (dim) {
    case "model":
      return t("kaeso.analytics.models", "Models");
    case "key":
      return t("kaeso.analytics.keys", "Keys");
    case "member":
      return t("kaeso.analytics.members", "Members");
    case "project":
      return t("kaeso.analytics.projects", "Projects");
  }
}

function RankCell({
  title,
  items,
  busy,
  loading,
  rows,
  failed,
  onRetry,
  empty = t("kaeso.overview.nothing", "Nothing in this period"),
  note,
  wide,
  className,
  onOpen,
}: {
  title: string;
  items: RankItem[];
  busy: boolean;
  loading?: boolean;
  rows: number;
  /** The rows couldn't load, which isn't the same as there being none. */
  failed: boolean;
  onRetry: () => void;
  empty?: string;
  note?: string | undefined;
  wide?: boolean;
  className?: string | undefined;
  onOpen: ((key: string) => void) | undefined;
}) {
  return (
    <DashboardCell className={className ?? (wide ? "col-span-full" : "@dashboard-2:col-span-1")} title={title}>
      <RankList
        aria-label={title}
        items={items}
        loading={busy || !!loading}
        rows={rows}
        empty={empty}
        error={failed}
        onRetry={onRetry}
        {...(onOpen ? { onOpen } : {})}
      />
      {note && (
        <CellInset>
          <Text as="p" variant="caption" tone="tertiary" className="mt-12">
            {note}
          </Text>
        </CellInset>
      )}
    </DashboardCell>
  );
}

// With costs, the tokens take the place of the requests for someone who came with them: a fifth card would leave a hole.
const CARDS = ["requests", "cost", "tokens", "errors"] as const;

/** `metric` is the figure someone came with: its card leads, and the table starts with its largest rows. */
export function DimensionView({ o, dim, metric = "requests" }: { o: Overview; dim: Dimension; metric?: MetricId | undefined }) {
  const navigate = useNavigate();
  const before = previousPeriod(o.from, o.to);
  const usage = (from: string, to: string) => (o.project ? projectUsageQuery(o.org, o.project, from, to, dim) : orgUsageQuery(o.org, from, to, dim));
  const now = useQuery({ ...usage(o.from, o.to), enabled: o.canUsage });
  const changes = useRowChanges(o.comparison, dim);
  // Only for rows that are drawn: a name can cost a request.
  const nameOf = ({ key, name }: UsageRow): { name: string; waits?: boolean | undefined } =>
    dim === "key"
      ? o.keyLabelled(key)
      : dim === "member"
        ? o.memberLabelled(key)
        : { name: dim === "model" ? o.modelName(key, name) : (o.projectOf(key)?.name ?? key) };
  const phone = usePhone();
  const figure = (e: Entity) => (metric === "tokens" ? e.tokens : metric === "cost" && o.showCost ? e.cost : metric === "errors" ? e.errors : e.requests);
  const rows = now.data ?? [];
  const entities: Entity[] = rows
    .map((r: UsageRow) => ({
      key: r.key,
      requests: r.requests,
      errors: r.errors,
      tokens: totalTokens(r),
      cost: Number(r.converted_cost ?? 0),
      cache: cacheHit([r]),
      row: r,
      known: !costUnknown(r),
      delta: changes.ready ? changes.whole(r).requests - changes.was(r.key) : undefined,
      change: changes.of("requests", r),
    }))
    .sort((a, b) => figure(b) - figure(a) || b.requests - a.requests);
  const requests = entities.reduce((a, e) => a + e.requests, 0);
  const total = requests || 1;
  const unpriced = entities.reduce((a, e) => a + e.row.unpriced, 0);
  const unpricedNote = unpriced
    ? t(
        "kaeso.analytics.costShareUnpriced",
        "{count, plural, one {# request without a price isn't included.} other {# requests without a price aren't included.}}",
        { count: unpriced },
      )
    : undefined;

  const label = (row: UsageRow) => {
    const { name, waits } = nameOf(row);
    if (waits) return <NameOnItsWay />;
    if (dim === "model") {
      const [provider = "", ...rest] = row.key.split("/");
      const model = rest.join("/");
      if (!model) return <Text tone="secondary">{name}</Text>;
      return (
        <RankModel
          className="min-w-0"
          provider={provider}
          providerName={o.providers.name(provider)}
          model={model}
          mark={!!provider}
          {...(name !== model ? { name } : {})}
        />
      );
    }
    if (dim === "project") {
      const p = o.projectOf(row.key);
      return (
        <span className="flex min-w-0 items-center gap-8">
          <ProjectPicture org={o.org} project={p ?? { id: row.key, name }} />
          <span className="min-w-0 truncate">{name}</span>
        </span>
      );
    }
    return <span className="min-w-0 truncate">{name}</span>;
  };
  const logs = o.project && o.showErrors ? `${projectPath(o.org, o.project)}/logs` : undefined;
  // No log holds an organization's projects. The request log names a service account `sa:<id>` where usage says `service_account:<id>`,
  // and counts the same UTC days as the period.
  const filter = (key: string, days: { from: string; to: string } = o) => {
    const [provider = "", ...model] = key.split("/");
    const params: Record<string, string> =
      dim === "model" ? { model: model.join("/"), provider } : dim === "member" ? { member: key.replace(/^service_account:/, "sa:") } : keyLogFilter(key);
    return `${new URLSearchParams(params).toString()}&${logsRange(days)}`;
  };
  const open =
    dim === "project"
      ? (key: string) => void navigate({ href: projectPath(o.org, key) })
      : logs
        ? (key: string) => void navigate({ href: `${logs}?${filter(key)}` })
        : undefined;
  const openFailed = dim !== "project" && logs ? (key: string) => void navigate({ href: `${logs}?${filter(key)}&failed=true` }) : open;

  // What had requests before and has none now has no row in this period, though nothing changed more. Until this period's
  // rows are in, or when they can't load, nobody knows what stopped.
  const listed = new Set(rows.map((r) => r.key));
  const stopped = now.data ? changes.before.filter((r) => r.requests > 0 && !listed.has(r.key)) : [];
  const active = new Set(rows.filter((r) => r.requests > 0).map((r) => r.key));
  const beforeLogged = before.to > shiftDay(utcDay(new Date()), -LOG_DAYS);
  const openMover = dim !== "project" && logs ? (key: string) => void navigate({ href: `${logs}?${filter(key, active.has(key) ? o : before)}` }) : open;
  const nothing = (r: UsageRow): UsageRow => ({ ...r, requests: 0 });
  const moved = (
    changes.tooNew
      ? []
      : [
          ...entities.flatMap((e) => (e.delta ? [{ row: e.row, delta: e.delta, change: e.change }] : [])),
          ...stopped.map((row) => ({ row, delta: -row.requests, change: changes.of("requests", nothing(row)) })),
        ]
  )
    .sort((a, b) => Math.abs(b.delta) - Math.abs(a.delta))
    .slice(0, TOP);
  const mover = (e: (typeof moved)[number]): RankItem => ({
    id: e.row.key,
    label: label(e.row),
    value: `${e.delta > 0 ? "+" : "−"}${formatNumber(Math.abs(e.delta))}`,
    change: e.change,
    share: Math.abs(e.delta),
    opens: dim === "project" || active.has(e.row.key) || beforeLogged,
  });
  const movers = moved.map(mover);
  const ranked = (value: (e: Entity) => number, format: (e: Entity) => string): RankItem[] => {
    const list = entities.filter((e) => value(e) > 0).sort((a, b) => value(b) - value(a));
    const shares = wholeShares(list.map(value));
    return list.slice(0, TOP).map((e, i) => ({ id: e.key, label: label(e.row), value: format(e), secondary: shares[i], share: value(e) }));
  };
  const failing = entities
    .filter((e) => e.requests >= MIN_REQUESTS && e.errors > 0)
    .sort((a, b) => b.errors / b.requests - a.errors / a.requests)
    .slice(0, TOP)
    .map((e) => ({
      id: e.key,
      label: label(e.row),
      value: formatRate(e.errors / e.requests),
      secondary: t("kaeso.analytics.failedCount", "{errors} of {requests}", { errors: formatNumber(e.errors), requests: formatNumber(e.requests) }),
      share: e.errors / e.requests,
    }));
  const loading = now.isPending || o.namesLoading;
  const moversLoading = changes.pending || o.namesLoading;

  // Both counts: what stopped has a row among those that changed, and only there.
  const counted = !loading && !changes.pending;
  const room = useRoom(!counted, entities.length, movers.length);
  const known = useOnce(counted);
  const cellProps = { rows: room, busy: loading, failed: now.isError, onRetry: () => void now.refetch(), onOpen: open };

  const heads = {
    requests: t("common.requests", "Requests"),
    change: t("kaeso.analytics.change", "Change"),
    share: t("kaeso.analytics.share", "Share"),
    rate: t("kaeso.overview.errorRate", "Error rate"),
    tokens: t("common.tokens", "Tokens"),
    per: t("kaeso.analytics.avgTokens", "Avg tokens"),
    cache: t("kaeso.overview.cacheHit", "Cache hit"),
    cost: t("common.cost", "Cost"),
    unit: t("kaeso.analytics.avgCost", "Avg cost"),
  };
  const requestShares = wholeShares(entities.map((e) => e.requests));
  const shareOf = new Map(entities.map((e, i) => [e.key, requestShares[i]]));
  const columns = [
    col.custom(
      { id: "name", header: dimensionTitle(dim), size: 220, minWidth: phone ? PHONE_NAME_MIN_WIDTH : 140, priority: 1, grow: true },
      (e: Entity) => nameOf(e.row).name,
      (_v, e) => label(e.row),
    ),
    col.number(
      {
        id: "requests",
        header: heads.requests,
        size: fit(heads.requests, [widest.count(), ...entities.map((e) => formatNumber(e.requests))], 96),
        priority: 1,
      },
      (e: Entity) => e.requests,
    ),
    ...(o.compare
      ? [
          col.custom(
            { id: "change", header: heads.change, size: fit(heads.change, [], 96), priority: 2 },
            (e: Entity) => (typeof e.change === "object" ? e.change.value : Number.NEGATIVE_INFINITY),
            (_v, e) =>
              typeof e.change === "object" ? (
                <Delta {...e.change} />
              ) : (
                <Text variant="small" tone="tertiary">
                  {e.change ?? "—"}
                </Text>
              ),
            { align: "end" },
          ),
        ]
      : []),
    col.custom(
      { id: "share", header: heads.share, size: fit(heads.share, [], 84), priority: 3 },
      (e: Entity) => e.requests / total,
      (_v, e) => shareOf.get(e.key),
      {
        align: "end",
      },
    ),
    col.custom(
      {
        id: "rate",
        header: heads.rate,
        size: fit(heads.rate, [], 104),
        priority: 2,
        tone: (e: Entity) => (e.requests && e.errors / e.requests >= 0.05 ? "danger" : undefined),
      },
      (e: Entity) => (e.requests ? e.errors / e.requests : -1),
      (v: number) => (v < 0 ? "—" : formatRate(v)),
      { align: "end" },
    ),
    col.tokens(
      {
        id: "tokens",
        header: heads.tokens,
        size: fit(heads.tokens, [widest.tokens(), ...entities.map((e) => formatTokens(e.tokens))], 96),
        priority: 3,
      },
      (e: Entity) => e.tokens,
    ),
    col.custom(
      {
        id: "per",
        header: heads.per,
        size: fit(heads.per, [widest.tokens(), ...entities.map((e) => formatTokens(e.requests ? Math.round(e.tokens / e.requests) : 0))], 112),
        priority: 4,
      },
      (e: Entity) => (e.requests ? e.tokens / e.requests : 0),
      (v: number) => formatTokens(Math.round(v)),
      { align: "end" },
    ),
    col.custom(
      { id: "cache", header: heads.cache, size: fit(heads.cache, [], 104), priority: 4 },
      (e: Entity) => e.cache ?? -1,
      (v: number) => (v < 0 ? "—" : formatShare(v)),
      { align: "end" },
    ),
    ...(o.showCost
      ? [
          col.custom(
            {
              id: "cost",
              header: heads.cost,
              size: fit(heads.cost, [widest.money(o.money), ...entities.map((e) => o.money.period(e.row.converted_cost))], costWidth(96, phone)),
              priority: 1,
            },
            (e: Entity) => (e.known ? e.cost : -1),
            (_v: number, e: Entity) => <UsageCost row={e.row} money={o.money} />,
            { align: "end" },
          ),
          col.custom(
            { id: "unit", header: heads.unit, size: fit(heads.unit, [], 112), priority: 5 },
            (e: Entity) => (e.known && e.requests > e.row.unpriced ? e.cost / (e.requests - e.row.unpriced) : -1),
            (v: number) => (v < 0 ? <Text tone="secondary">{t("kaeso.usage.costUnknown", "Unknown")}</Text> : o.money.tile(v.toFixed(8))),
            { align: "end" },
          ),
        ]
      : []),
    // Media is there from the first frame, a dash for rows without any, rather than arriving with the first row that has some;
    // it's the first to give way when the table is short of room, so it never hides a metric.
    col.custom(
      { id: "media", header: t("kaeso.usage.media.header", "Media"), size: 180, minWidth: 120, priority: 6 },
      (e: Entity) => mediaSummary(e.row.media),
      (v: string) => (v ? <Text truncate>{v}</Text> : <Text tone="secondary">—</Text>),
    ),
  ];

  const cards = (className?: string): Record<(typeof CARDS)[number], ReactElement> => ({
    requests: (
      <RankCell
        key="requests"
        {...cellProps}
        className={className}
        title={t("kaeso.analytics.requestShare", "Share of requests")}
        items={ranked(
          (e) => e.requests,
          (e) => formatNumber(e.requests),
        )}
      />
    ),
    tokens: (
      <RankCell
        key="tokens"
        {...cellProps}
        className={className}
        title={t("kaeso.analytics.tokenShare", "Share of tokens")}
        items={ranked(
          (e) => e.tokens,
          (e) => formatTokens(e.tokens),
        )}
      />
    ),
    cost: (
      <RankCell
        key="cost"
        {...cellProps}
        className={className}
        title={t("kaeso.analytics.costShareTitle", "Share of cost")}
        items={ranked(
          (e) => e.cost,
          (e) => o.money.period(e.cost.toFixed(6)),
        )}
        note={unpricedNote}
        {...(unpriced ? { empty: t("kaeso.usage.costUnknown", "Unknown") } : {})}
      />
    ),
    errors: (
      <RankCell
        key="errors"
        {...cellProps}
        className={className}
        title={t("kaeso.analytics.flakiest", "Highest error rate")}
        items={failing}
        onOpen={openFailed}
        empty={
          entities.some((e) => e.errors > 0)
            ? t("kaeso.analytics.tooFewToRank", "Too few requests to compare")
            : t("project.overview.noErrors", "No failed requests")
        }
        wide={!o.compare}
      />
    ),
  });

  return (
    <div className="flex flex-col">
      <Dashboard aria-label={dimensionTitle(dim)} columns={2} busy={o.refreshing} headingLevel={2} surface="cards">
        {CARDS.filter((id) => (o.showCost ? id !== (metric === "tokens" ? "requests" : "tokens") : id !== "cost"))
          .sort((a, b) => Number(b === metric) - Number(a === metric))
          .slice(0, known ? CARDS.length : phone ? 1 : 2)
          .map((id, i) => cards(!known && i ? BESIDE : undefined)[id])}
        {known && o.compare && (
          <RankCell
            {...cellProps}
            title={t("kaeso.analytics.movers", "Changed the most")}
            items={movers}
            onOpen={openMover}
            loading={moversLoading}
            failed={now.isError || changes.failed}
            onRetry={() => (now.isError ? void now.refetch() : changes.refetch())}
            empty={changes.tooNew ? t("kaeso.home.tooNew", "Too new to compare") : t("kaeso.analytics.noneMoved", "Nothing changed")}
          />
        )}
      </Dashboard>
      {known && (
        <div className="mt-48">
          <DataTable
            aria-label={t("kaeso.analytics.tableLabel", "{dimension} in the period", { dimension: dimensionTitle(dim) })}
            data={entities}
            columns={columns}
            getRowId={(e) => e.key}
            loading={loading}
            error={now.isError}
            onRetry={() => void now.refetch()}
            {...(open ? { onRowClick: (e: Entity) => open(e.key) } : {})}
            empty={<Empty size="compact" title={t("project.overview.noRequests", "No requests in this period")} />}
          />
        </div>
      )}
    </div>
  );
}
