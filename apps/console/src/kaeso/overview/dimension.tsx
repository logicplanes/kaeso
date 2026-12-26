import type { ReactElement } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { Avatar, Badge, CellInset, Dashboard, DashboardCell, RankList, Link, Text, wholeShares, type Change, type RankItem } from "@logicplanes/kaeso-ui";
import { formatNumber, formatTokens } from "@logicplanes/kaeso-ui/format";
import type { UsageRow } from "~/api/generated/types";
import { orgUsageQuery, projectUsageQuery } from "~/api/queries/usage";
import { previousPeriod, shiftDay, utcDay } from "~/format/period";
import { t } from "~/i18n";
import { ProjectPicture } from "~/kaeso/project-picture";
import { NameOnItsWay } from "~/kaeso/by-id";
import { totalTokens } from "~/kaeso/tokens";
import { projectPath } from "~/shell/pages";
import { usePhone } from "~/shell/use-phone";
import type { Overview } from "./data";
import { type Dimension, formatRate, type MetricId } from "./metrics";
import { BESIDE, logsRange, RankModel, useOnce, useRoom } from "./parts";
import { useRowChanges } from "./row-changes";
import { TWO_LINES } from "~/kaeso/two-lines";
import { UsageTable } from "~/kaeso/usage-rows";
import { keyLogFilter } from "~/features/project/sources/names";

// How long the request log keeps a request unless told otherwise: older days have nothing to open.
const LOG_DAYS = 90;

interface Entity {
  key: string;
  requests: number;
  errors: number;
  tokens: number;
  cost: number;
  row: UsageRow;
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
      row: r,
      delta: changes.ready ? changes.whole(r).requests - changes.was(r.key) : undefined,
      change: changes.of("requests", r),
    }))
    .sort((a, b) => figure(b) - figure(a) || b.requests - a.requests || a.key.localeCompare(b.key));
  const unpriced = entities.reduce((a, e) => a + e.row.unpriced, 0);
  const unpricedNote = unpriced
    ? t(
        "kaeso.analytics.costShareUnpriced",
        "{count, plural, one {# request without a price isn't included.} other {# requests without a price aren't included.}}",
        { count: unpriced },
      )
    : undefined;

  // A ranking has one line for a name; the table wraps it on a phone rather than cut it.
  // A card's row holds one line; the table's has room for what tells two apart, under the name on a phone.
  const label = (row: UsageRow, inTable = false) => {
    const wrap = inTable && phone;
    const { name, waits } = nameOf(row);
    if (waits) return <NameOnItsWay />;
    if (dim === "model") {
      const [provider = "", ...rest] = row.key.split("/");
      const model = rest.join("/");
      if (!model) return <Text tone="secondary">{name}</Text>;
      return (
        <RankModel
          className="min-w-0"
          wrap={wrap}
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
          {inTable && p ? (
            <Link href={projectPath(o.org, p.id)} className={wrap ? TWO_LINES : "min-w-0 truncate"}>
              {name}
            </Link>
          ) : (
            <span className={wrap ? TWO_LINES : "min-w-0 truncate"}>{name}</span>
          )}
          {inTable && p?.archived_at && <Badge>{t("common.archived", "Archived")}</Badge>}
        </span>
      );
    }
    const { picture, beside } = dim === "member" ? o.memberMore(row.key) : {};
    return (
      <span className="flex min-w-0 items-center gap-8">
        {picture && <Avatar name={picture.name} size={20} decorative {...(picture.src ? { src: picture.src } : {})} />}
        <span className={wrap ? "flex min-w-0 flex-col" : "flex min-w-0 items-center gap-8"}>
          <span className={wrap ? TWO_LINES : "max-w-full shrink-0 truncate"}>{name}</span>
          {inTable && beside && (
            <Text variant="small" tone="secondary" truncate>
              {beside}
            </Text>
          )}
        </span>
      </span>
    );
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
  // A project that's gone has no page, and usage that reached no model has no requests to filter by.
  const opens = (key: string) => (dim === "project" ? !!o.projectOf(key) : dim !== "model" || key.includes("/"));
  const base = dim === "project" ? (key: string) => projectPath(o.org, key) : logs ? (key: string) => `${logs}?${filter(key)}` : undefined;
  const hrefOf = base && ((r: UsageRow) => (opens(r.key) ? base(r.key) : undefined));
  const open = base && ((key: string) => void navigate({ href: base(key) }));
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
    opens: opens(e.row.key) && (dim === "project" || active.has(e.row.key) || beforeLogged),
  });
  const movers = moved.map(mover);
  const ranked = (value: (e: Entity) => number, format: (e: Entity) => string): RankItem[] => {
    const list = entities.filter((e) => value(e) > 0).sort((a, b) => value(b) - value(a));
    const shares = wholeShares(list.map(value));
    return list.slice(0, TOP).map((e, i) => ({ id: e.key, label: label(e.row), value: format(e), secondary: shares[i], share: value(e), opens: opens(e.key) }));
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
      opens: opens(e.key),
    }));
  const loading = now.isPending || o.namesLoading;
  const moversLoading = changes.pending || o.namesLoading;

  // Both counts: what stopped has a row among those that changed, and only there.
  const counted = !loading && !changes.pending;
  const room = useRoom(!counted, entities.length, movers.length);
  const known = useOnce(counted);
  const cellProps = { rows: room, busy: loading, failed: now.isError, onRetry: () => void now.refetch(), onOpen: open };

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
        <UsageTable
          aria-label={t("kaeso.analytics.tableLabel", "{dimension} in the period", { dimension: dimensionTitle(dim) })}
          heading={dimensionTitle(dim)}
          rows={entities.map((e) => e.row)}
          name={(r) => label(r, true)}
          nameText={(r) => nameOf(r).name}
          loadNames={(all) => o.loadNames(dim, all)}
          changes={o.compare ? changes : undefined}
          showCost={o.showCost}
          money={o.money}
          metric={metric}
          href={hrefOf}
          file={`usage-${dim}-${o.from}-${o.to}.csv`}
          cacheFirst={!!o.project}
          loading={loading}
          failed={now.isError}
          onRetry={() => void now.refetch()}
        />
      )}
    </div>
  );
}
