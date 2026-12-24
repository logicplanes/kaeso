import { useCallback, useMemo, useState, type ReactNode } from "react";
import { useInfiniteQuery, useQuery } from "@tanstack/react-query";
import {
  Avatar,
  Button,
  CodeBlock,
  Combobox,
  CopyButton,
  DataTable,
  DateRangePicker,
  DiffView,
  Empty,
  FilterRow,
  Input,
  KeyValue,
  Link,
  Section,
  Sheet,
  Skeleton,
  Text,
  Tooltip,
  col,
  icons,
} from "@logicplanes/kaeso-ui";
import { dateFormatter, formatDate } from "@logicplanes/kaeso-ui/format";
import { modelLabel } from "~/format/agent";
import { isApiError } from "~/api/errors";
import type { ActorView, AuditEventView } from "~/api/generated/types";
import { auditEventQuery, auditLogQuery, auditParams, type AuditFilters, type AuditScope, type AuditSearch } from "~/api/queries/audit";
import { auditActionLabel, auditActionLabels, auditActionOptions, rightsChangeSummary, snapshotName, targetKindLabel } from "~/format/audit";
import { rightName, useCatalogue } from "./catalogue";
import { partyText, type PartyLabel, type PartyRef } from "./party";
import { stableJson } from "~/format/stable-json";
import { afterToday, DAY_PRESETS, pickedDay, pickerDate } from "~/format/picked-day";
import { locale, t, type Locale } from "~/i18n";
import { showExportProgress, startExport } from "~/shell/export-job";
import { patchSearch, type SearchPatch } from "~/search";
import { dayKey, inZone, yearOf } from "~/format/zone";
import { cellWidth } from "~/format/text-width";
import { usePhone } from "~/shell/use-phone";

const dateTag = () => (locale() === "en" ? "en-GB" : locale());
const shortTime = (v: string) =>
  dateFormatter({ day: "numeric", month: "short", hour: "2-digit", minute: "2-digit", hourCycle: "h23", ...inZone() }, locale())(v);
const FILTER_FIELD = "min-w-0 flex-1 basis-140 sm:w-160 sm:flex-none sm:basis-auto";
const TIME_MAX = 176;
// The first column keeps the 20px gutter on its start instead of a cell's 12px.
const FIRST_COLUMN_GUTTER = 8;
const ACTION_MIN = 152;
const ACTION_MAX = 264;
// An earlier year's event shows its date alone, so its year never needs a wider column; its sheet has the whole time.
const eventTime = (v: string) => (yearOf(new Date(v)) === yearOf(new Date()) ? shortTime(v) : formatDate(v));
function compactTime(v: string): string {
  const at = new Date(v);
  if (dayKey(at) === dayKey(new Date())) return dateFormatter({ hour: "2-digit", minute: "2-digit", hourCycle: "h23", ...inZone() }, locale())(at);
  const thisYear = yearOf(at) === yearOf(new Date());
  return dateFormatter({ day: "numeric", month: "short", ...(thisYear ? {} : { year: "2-digit" }), ...inZone() }, locale())(at);
}
// Sized by every label and time the columns can show, not by the rows loaded so far: the columns keep their widths while the
// first page arrives and when Load more brings longer ones.
const widths = new Map<Locale, { action: number; time: number }>();
function columnWidths(lang: Locale): { action: number; time: number } {
  let known = widths.get(lang);
  if (!known) {
    known = {
      action: cellWidth(new Set(auditActionLabels()), { min: ACTION_MIN, max: ACTION_MAX }),
      time: cellWidth(new Set(widestTimes().map(eventTime)), { min: 0, max: TIME_MAX - FIRST_COLUMN_GUTTER, tabular: true }) + FIRST_COLUMN_GUTTER,
    };
    widths.set(lang, known);
  }
  return known;
}

// An hour today, and a day in every month of this year and the last: the widest times a row can show.
function widestTimes(): string[] {
  const now = new Date();
  const today = new Date(now);
  today.setHours(23, 58, 0, 0);
  const days = [now.getFullYear(), now.getFullYear() - 1].flatMap((year) => Array.from({ length: 12 }, (_, month) => new Date(year, month, 28, 12)));
  return [today, ...days].map((d) => d.toISOString());
}
function zoneName(at: Date): string {
  const parts = new Intl.DateTimeFormat(dateTag(), { timeZoneName: "short", ...inZone() }).formatToParts(at);
  return parts
    .filter((p) => p.type === "timeZoneName")
    .map((p) => p.value)
    .join("");
}

function onlyAbout(filters: AuditFilters, target: string): AuditFilters {
  const scoped: AuditFilters = { ...filters, target };
  delete scoped.action;
  return scoped;
}

export function AuditLog({
  scope,
  search,
  onSearch,
  partyLabel,
  actors,
  onActorSearch,
  actorsLoading,
  targetHref,
  targetName,
  about,
  eventActions,
}: {
  scope: AuditScope;
  search: AuditSearch;
  onSearch: (next: AuditSearch) => void;
  partyLabel: (p: PartyRef) => PartyLabel;
  actors: { id: string; name: string; email?: string | null | undefined; avatar_url?: string | null | undefined }[];
  onActorSearch?: ((query: string) => void) | undefined;
  actorsLoading?: boolean | undefined;
  targetHref?: (kind: string, id: string) => string | undefined;
  targetName?: (kind: string, id: string) => string | undefined;
  about?: string | undefined;
  eventActions?: ((e: AuditEventView) => ReactNode) | undefined;
}) {
  const { event, ...picked } = search;
  const filters = about ? onlyAbout(picked, about) : picked;
  const log = useInfiniteQuery(auditLogQuery(scope, filters));
  const [target, setTarget] = useState(filters.target ?? "");
  const rows = useMemo(() => log.data?.pages.flatMap((p) => p.data) ?? [], [log.data]);
  const set = (patch: SearchPatch<AuditSearch>) => onSearch(patchSearch(search, patch));
  const filtered = !!(filters.actor || filters.action || (!about && filters.target) || filters.from || filters.by_agents);
  const snapshotNames = useMemo(() => {
    const names = new Map<string, string>();
    for (const r of rows) {
      const name = r.target_id && snapshotName(r);
      if (r.target_id && name && !names.has(r.target_id)) names.set(r.target_id, name);
    }
    return names;
  }, [rows]);
  const nameOf = useCallback((kind: string, id: string) => targetName?.(kind, id) ?? snapshotNames.get(id), [targetName, snapshotNames]);

  const lang = locale();
  const phone = usePhone();
  const columns = useMemo(() => {
    const timeHeader = t("kaeso.audit.timeIn", "Time ({zone})", { zone: zoneName(new Date()) });
    // No room for columns on a phone: who acted, what they did, and under it when and to what.
    if (phone)
      return [
        col.custom(
          { id: "action", header: `${t("kaeso.audit.action", "Action")} · ${timeHeader}`, size: ACTION_MIN, priority: 1, grow: true },
          (r: AuditEventView) => r.action,
          (v: string, r) => (
            <span className="flex min-w-0 items-center gap-8">
              <ActorPicture actor={r.actor} partyLabel={partyLabel} />
              <span className="flex min-w-0 flex-col">
                <Text truncate>{auditActionLabel(v)}</Text>
                <span className="flex min-w-0 gap-6">
                  <Text variant="small" tone="secondary" tabular className="shrink-0">
                    <time dateTime={r.at}>{compactTime(r.at)}</time>
                  </Text>
                  {!about && r.target_id && (
                    <>
                      <Text variant="small" tone="secondary" aria-hidden>
                        ·
                      </Text>
                      <TargetCell kind={r.target_kind} id={r.target_id} name={nameOf} bare small />
                    </>
                  )}
                </span>
              </span>
            </span>
          ),
        ),
      ].map((c) => ({ ...c, enableSorting: false }));
    const { action: actionWidth, time: timeWidth } = columnWidths(lang);
    return [
      col.custom(
        {
          id: "time",
          header: timeHeader,
          size: timeWidth,
          priority: 1,
        },
        (r: AuditEventView) => r.at,
        (v: string) => (
          <Text tabular>
            <time dateTime={v}>{eventTime(v)}</time>
          </Text>
        ),
      ),
      col.custom(
        { id: "actor", header: t("kaeso.audit.actor", "Actor"), size: 168, priority: 1 },
        (r: AuditEventView) => r.actor,
        (v: ActorView) => {
          if (v.agent) return <AgentActor agent={v.agent} label={partyLabel({ kind: "user", id: v.id })} />;
          const label = partyLabel(v);
          return (
            <span className="flex min-w-0 items-center gap-8">
              {v.kind === "user" && <Avatar name={label.name} src={label.avatarUrl} size={20} decorative />}
              <span className="truncate">{partyText(label)}</span>
            </span>
          );
        },
      ),
      col.custom(
        { id: "action", header: t("kaeso.audit.action", "Action"), size: actionWidth, priority: 1 },
        (r: AuditEventView) => r.action,
        (v: string) => <Text truncate>{auditActionLabel(v)}</Text>,
      ),
      ...(about
        ? []
        : [
            col.custom(
              { id: "target", header: t("kaeso.audit.target", "Target"), size: 152, minWidth: 104, priority: 1, grow: true },
              (r: AuditEventView) => r.target_id ?? "",
              (_v, r) => <TargetCell kind={r.target_kind} id={r.target_id} href={targetHref} name={nameOf} bare />,
            ),
          ]),
      col.text({ id: "ip", header: t("kaeso.audit.ip", "IP"), size: 136, priority: 3 }, (r: AuditEventView) => r.ip ?? ""),
      col.custom(
        { id: "agent", header: t("kaeso.audit.userAgent", "User agent"), size: 200, priority: 4 },
        (r: AuditEventView) => r.user_agent ?? "",
        (v: string) =>
          v ? (
            <Tooltip content={v}>
              <span className="block truncate">{v}</span>
            </Tooltip>
          ) : null,
      ),
    ].map((c) => ({ ...c, enableSorting: false }));
  }, [lang, phone, partyLabel, targetHref, nameOf, about]);

  return (
    <>
      <FilterRow filtersLabel={t("kaeso.audit.filters", "Filter the audit log")}>
        <div className={FILTER_FIELD}>
          <Combobox
            aria-label={t("kaeso.audit.actor", "Actor")}
            size="sm"
            placeholder={t("kaeso.audit.anyActor", "Any actor")}
            options={actors.map((a) => ({
              value: a.id,
              label: a.name,
              description: a.email ?? undefined,
              leading: <Avatar name={a.name} src={a.avatar_url ?? undefined} size={20} decorative />,
            }))}
            value={filters.actor ?? null}
            onInputValueChange={onActorSearch}
            searchDelay={250}
            loading={actorsLoading}
            onValueChange={(v: string | null) => set({ actor: v ?? undefined, event: undefined })}
          />
        </div>
        {!about && (
          <div className={FILTER_FIELD}>
            <Combobox
              aria-label={t("kaeso.audit.action", "Action")}
              size="sm"
              placeholder={t("kaeso.audit.anyAction", "Any action")}
              options={auditActionOptions()}
              value={filters.action ?? null}
              onValueChange={(v: string | null) => set({ action: v ?? undefined, event: undefined })}
            />
          </div>
        )}
        {!about && (
          <div className={FILTER_FIELD}>
            <Input
              type="search"
              aria-label={t("kaeso.audit.targetId", "Target id")}
              size="sm"
              placeholder={t("kaeso.audit.targetId", "Target id")}
              value={target}
              onChange={(e) => setTarget(e.target.value)}
              onClear={() => {
                setTarget("");
                set({ target: undefined, event: undefined });
              }}
              onKeyDown={(e) => e.key === "Enter" && set({ target: target.trim() || undefined, event: undefined })}
              onBlur={() => target.trim() !== (filters.target ?? "") && set({ target: target.trim() || undefined, event: undefined })}
            />
          </div>
        )}
        <Button variant="selector" size="sm" pressed={!!filters.by_agents} onPressedChange={(on) => set({ by_agents: on || undefined, event: undefined })}>
          {t("kaeso.audit.byAgents", "Agents")}
        </Button>
        <DateRangePicker
          size="sm"
          aria-label={t("kaeso.audit.days", "Days")}
          placeholder={t("kaeso.audit.anyDay", "Any day")}
          value={filters.from && filters.to ? { from: pickerDate(filters.from), to: pickerDate(filters.to) } : null}
          onValueChange={(r) => set({ from: r?.from ? pickedDay(r.from) : undefined, to: r?.to ? pickedDay(r.to) : undefined, event: undefined })}
          presets={DAY_PRESETS}
          disabledDays={(d) => afterToday(d)}
        />
      </FilterRow>
      <DataTable
        aria-label={t("kaeso.audit.title", "Audit log")}
        data={rows}
        columns={columns}
        density={phone ? "comfortable" : "default"}
        getRowId={(r) => r.id}
        loading={log.isPending}
        error={log.isError && rows.length === 0 ? t("kaeso.audit.loadFailed", "The audit log couldn't load") : undefined}
        onRetry={() => void log.refetch()}
        empty={
          filtered ? (
            <Empty
              title={t("kaeso.audit.noMatch", "No events match these filters")}
              description={t("kaeso.audit.noMatchHint", "Remove a filter or widen the days.")}
              actions={
                <Button
                  onClick={() => {
                    setTarget("");
                    set({
                      actor: undefined,
                      action: undefined,
                      target: undefined,
                      from: undefined,
                      to: undefined,
                      by_agents: undefined,
                      event: undefined,
                    });
                  }}
                >
                  {t("kaeso.audit.clearFilters", "Clear filters")}
                </Button>
              }
            />
          ) : (
            <Empty title={t("kaeso.audit.empty", "No events yet")} description={t("kaeso.audit.emptyHint", "Every change is recorded here.")} />
          )
        }
        hasMore={log.hasNextPage}
        loadingMore={log.isFetchingNextPage}
        onLoadMore={() => void log.fetchNextPage()}
        onRowClick={(r) => set({ event: r.id })}
        activeRowId={event}
      />
      <AuditEventSheet
        scope={scope}
        eventId={event}
        row={rows.find((r) => r.id === event)}
        rowsLoading={log.isPending}
        partyLabel={partyLabel}
        targetHref={targetHref}
        targetName={nameOf}
        actions={eventActions}
        onClose={() => set({ event: undefined })}
      />
    </>
  );
}

function agentName(agent: NonNullable<ActorView["agent"]>): { name: string; model: string } {
  return { name: agent.name ?? t("kaeso.audit.deletedAgent", "Deleted agent"), model: agent.model ?? "unknown" };
}

function viaAgent(name: string, agent: ReturnType<typeof agentName>): string {
  const model = modelLabel(agent.model);
  return model
    ? t("kaeso.audit.viaAgent", "{name} · via {agent} ({model})", { name, agent: agent.name, model })
    : t("kaeso.audit.viaAgentOnly", "{name} · via {agent}", { name, agent: agent.name });
}

function actorText(actor: ActorView, partyLabel: (p: PartyRef) => PartyLabel): string {
  if (!actor.agent) return partyText(partyLabel(actor));
  return viaAgent(partyText(partyLabel({ kind: "user", id: actor.id })), agentName(actor.agent));
}

function AgentActor({ agent, label }: { agent: NonNullable<ActorView["agent"]>; label: PartyLabel }) {
  const shown = agentName(agent);
  return (
    <Tooltip content={viaAgent(partyText(label), shown)}>
      <span className="flex min-w-0 items-center gap-8">
        <Avatar name={label.name} src={label.avatarUrl} agent={shown} size={20} />
        <span className="truncate">{partyText(label)}</span>
      </span>
    </Tooltip>
  );
}

// A picture that names who acted, for a row without a column for them.
function ActorPicture({ actor, partyLabel }: { actor: ActorView; partyLabel: (p: PartyRef) => PartyLabel }) {
  const agent = actor.agent && agentName(actor.agent);
  const label = partyLabel(agent ? { kind: "user", id: actor.id } : actor);
  const text = partyText(label);
  return (
    <Tooltip content={agent ? viaAgent(text, agent) : text}>
      <span className="flex shrink-0">
        <Avatar name={agent ? label.name : text} src={label.avatarUrl} {...(agent ? { agent } : {})} size={20} />
      </span>
    </Tooltip>
  );
}

function TargetCell({
  kind,
  id,
  href,
  name,
  bare,
  small,
}: {
  kind?: string | null | undefined;
  id?: string | null | undefined;
  href?: ((kind: string, id: string) => string | undefined) | undefined;
  name?: ((kind: string, id: string) => string | undefined) | undefined;
  bare?: boolean | undefined;
  small?: boolean | undefined;
}) {
  if (!kind || !id) return <Text tone="tertiary">{t("common.none", "None")}</Text>;
  const to = href?.(kind, id);
  const named = name?.(kind, id);
  const label = named ? (
    <Text truncate {...(small ? { variant: "small", tone: "secondary" } : {})}>
      {named}
    </Text>
  ) : (
    <Text mono variant="small" tone="secondary" truncate>
      {id}
    </Text>
  );
  return (
    <span className="flex min-w-0 items-center gap-8">
      {!bare && (
        <Text tone="secondary" className="shrink-0">
          {targetKindLabel(kind)}
        </Text>
      )}
      <span className="flex min-w-0 overflow-hidden">
        {to ? (
          <Link href={to} className="min-w-0 truncate">
            {label}
          </Link>
        ) : (
          label
        )}
      </span>
    </span>
  );
}

function AuditEventSheet({
  scope,
  eventId,
  row,
  rowsLoading,
  partyLabel,
  targetHref,
  targetName,
  actions,
  onClose,
}: {
  scope: AuditScope;
  eventId: string | undefined;
  row: AuditEventView | undefined;
  rowsLoading: boolean;
  partyLabel: (p: PartyRef) => PartyLabel;
  targetHref?: ((kind: string, id: string) => string | undefined) | undefined;
  targetName?: ((kind: string, id: string) => string | undefined) | undefined;
  actions?: ((e: AuditEventView) => ReactNode) | undefined;
  onClose: () => void;
}) {
  const own = "org" in scope && !!scope.project;
  const event = useQuery({ ...auditEventQuery(scope, eventId ?? ""), enabled: !!eventId && !own });
  const e = own ? row : event.data;
  const cat = useCatalogue("org" in scope ? scope.org : "");
  const summary = e && "org" in scope ? rightsChangeSummary(e.before, e.after, (id) => rightName(cat, id)) : null;
  return (
    <Sheet
      open={!!eventId}
      onOpenChange={(o) => !o && onClose()}
      modal={false}
      size="lg"
      title={e ? auditActionLabel(e.action) : t("kaeso.audit.event", "Event")}
      subtitle={e?.action}
      footer={e && actions ? actions(e) : undefined}
    >
      {(own ? rowsLoading : event.isPending) ? (
        <Skeleton announce shape="fields" />
      ) : !e ? (
        <Empty
          size="md"
          {...(isApiError(event.error) && event.error.type === "not_found" ? { icon: icons.audit } : { icon: icons.warning, tone: "error" as const })}
          title={
            isApiError(event.error) && event.error.type === "not_found"
              ? t("kaeso.audit.eventMissing", "This event doesn't exist")
              : t("kaeso.audit.eventUnavailable", "This event can't be shown right now")
          }
          actions={<Button onClick={onClose}>{t("kaeso.audit.back", "Back to the audit log")}</Button>}
        />
      ) : (
        <div className="flex flex-col gap-24">
          <KeyValue
            items={[
              {
                label: t("kaeso.audit.time", "Time"),
                value: t("kaeso.audit.timeWithZone", "{time} {zone}", {
                  time: formatDate(e.at, { time: true, seconds: true }),
                  zone: zoneName(new Date(e.at)),
                }),
              },
              { label: t("kaeso.audit.actor", "Actor"), value: actorText(e.actor, partyLabel) },
              {
                label: t("kaeso.audit.target", "Target"),
                value:
                  e.target_kind && e.target_id ? (
                    <span className="flex min-w-0 flex-col gap-4">
                      <TargetCell kind={e.target_kind} id={e.target_id} href={targetHref} name={targetName} />
                      {targetName?.(e.target_kind, e.target_id) && (
                        <CopyButton display="inline" value={e.target_id} label={t("kaeso.audit.copyTargetId", "Copy target id")} />
                      )}
                    </span>
                  ) : (
                    t("common.none", "None")
                  ),
              },
              ...(e.ip ? [{ label: t("kaeso.audit.ip", "IP"), value: e.ip, mono: true }] : []),
              ...(e.user_agent ? [{ label: t("kaeso.audit.userAgent", "User agent"), value: e.user_agent, wrap: true }] : []),
              ...(e.request_id
                ? [
                    {
                      label: t("kaeso.audit.requestId", "Request id"),
                      value: <CopyButton display="inline" value={e.request_id} label={t("kaeso.audit.copyRequestId", "Copy request id")} />,
                    },
                  ]
                : []),
            ]}
          />
          {summary && (
            <Section title={t("kaeso.audit.rights", "Rights")} spacing="none">
              <Text>{summary}</Text>
            </Section>
          )}
          <Section title={t("kaeso.audit.change", "Change")} spacing="none">
            {e.before && e.after ? (
              <DiffView title={t("kaeso.audit.beforeAfter", "Before → after")} lang="json" before={stableJson(e.before)} after={stableJson(e.after)} wrap />
            ) : e.before || e.after ? (
              <CodeBlock
                code={stableJson(e.after ?? e.before)}
                lang="json"
                title={e.after ? t("kaeso.audit.after", "After") : t("kaeso.audit.before", "Before")}
                collapseAfter={0}
              />
            ) : (
              <Text tone="secondary">{t("kaeso.audit.noValues", "No before or after values are kept for this kind of change.")}</Text>
            )}
          </Section>
        </div>
      )}
    </Sheet>
  );
}

export function AuditExportButton({ scope, filters }: { scope: { org: string } | { instance: true }; filters: AuditFilters }) {
  const base = "org" in scope ? `/platform/v1/orgs/${scope.org}/audit-log` : "/platform/v1/instance/audit-log";
  const name = "org" in scope ? `kaeso-audit-log-${scope.org}.jsonl` : "kaeso-instance-audit-log.jsonl";
  const exportLog = () => {
    if (showExportProgress()) return;
    const q = new URLSearchParams(Object.entries(auditParams(filters)).map(([k, v]) => [k, String(v)]));
    startExport({
      title: (size) =>
        size ? t("kaeso.audit.exportingSize", "Exporting audit events · {size}", { size }) : t("kaeso.audit.exporting", "Exporting audit events"),
      done: t("kaeso.audit.exported", "Audit log exported"),
      url: `${base}/export?${q.toString()}`,
      check: `${base}?${q.toString()}&limit=1`,
      file: { name, description: t("kaeso.audit.jsonLines", "JSON Lines"), mime: "application/x-ndjson", extension: "jsonl" },
    });
  };
  return (
    <Button size="sm" leadingIcon={icons.download} onClick={exportLog}>
      {t("kaeso.audit.exportJsonl", "Export JSON Lines")}
    </Button>
  );
}
