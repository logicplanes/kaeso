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
  Input,
  KeyValue,
  Link,
  List,
  Section,
  Sheet,
  Skeleton,
  Text,
  Tooltip,
  VisuallyHidden,
  col,
  icons,
  type ListGroup,
  type ListItemData,
} from "@logicplanes/kaeso-ui";
import { dateFormatter, formatDate, formatDateRange } from "@logicplanes/kaeso-ui/format";
import { modelLabel } from "~/format/agent";
import { isApiError } from "~/api/errors";
import type { ActorView, AuditEventView } from "~/api/generated/types";
import { auditEventQuery, auditLogQuery, auditParams, type AuditFilters, type AuditScope, type AuditSearch } from "~/api/queries/audit";
import { auditActionLabel, auditActionOptions, rightsChangeSummary, snapshotName, targetKindLabel } from "~/format/audit";
import { rightName, useCatalogue } from "./catalogue";
import { partyText, toldApart, type PartyLabel, type PartyRef } from "./party";
import { stableJson } from "~/format/stable-json";
import { describeUserAgent } from "~/format/user-agent";
import { afterToday, DAY_PRESETS, pickedDay, pickerDate } from "~/format/picked-day";
import { locale, t, type Locale } from "~/i18n";
import { showExportProgress, startExport } from "~/shell/export-job";
import { patchSearch, type SearchPatch } from "~/search";
import { dayKey, inZone, yearOf } from "~/format/zone";
import { cellWidth } from "~/format/text-width";
import { PhoneFilters, type PhoneFilter } from "~/kaeso/phone-filters";
import { isolated } from "~/kaeso/unseen";
import { usePhone } from "~/shell/use-phone";
import { NameOnItsWay } from "./by-id";
import { NamedId } from "./named-id";
import { PartyAvatar } from "./party-avatar";
import { phoneLines } from "./two-lines";
import { PageFilters } from "~/shell/settings-page";

const dateTag = () => (locale() === "en" ? "en-GB" : locale());
const shortTime = (v: string) =>
  dateFormatter({ day: "numeric", month: "short", hour: "2-digit", minute: "2-digit", hourCycle: "h23", ...inZone() }, locale())(v);
const FILTER_FIELD = "min-w-0 flex-1 basis-140 sm:w-160 sm:flex-none sm:basis-auto";
const TIME_MAX = 176;
// The first column keeps the 20px gutter on its start instead of a cell's 12px.
const FIRST_COLUMN_GUTTER = 8;
// An earlier year's event shows its date alone, so its year never needs a wider column; its sheet has the whole time.
const eventTime = (v: string) => (yearOf(new Date(v)) === yearOf(new Date()) ? shortTime(v) : formatDate(v));
const clockTime = (v: string) => dateFormatter({ hour: "2-digit", minute: "2-digit", hourCycle: "h23", ...inZone() }, locale())(v);
// Sized by every time the column can show, not by the rows loaded so far: the columns keep their widths while the first page
// arrives and when Load more brings longer ones.
const timeWidths = new Map<Locale, number>();
function timeWidthIn(lang: Locale): number {
  let known = timeWidths.get(lang);
  if (known === undefined) {
    known = cellWidth(new Set(widestTimes().map(eventTime)), { min: 0, max: TIME_MAX - FIRST_COLUMN_GUTTER, tabular: true }) + FIRST_COLUMN_GUTTER;
    timeWidths.set(lang, known);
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
  const nameOf = useCallback(
    (kind: string, id: string) => {
      const name = targetName?.(kind, id) ?? snapshotNames.get(id);
      return name && kind === "user" ? toldApart({ name, email: partyLabel({ kind, id }).email }) : name;
    },
    [targetName, snapshotNames, partyLabel],
  );

  const lang = locale();
  const phone = usePhone();
  const columns = useMemo(() => {
    return [
      col.custom(
        {
          id: "time",
          header: t("kaeso.audit.timeIn", "Time ({zone})", { zone: zoneName(new Date()) }),
          size: timeWidthIn(lang),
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
              {!label.waits && <PartyAvatar kind={v.kind} label={label} />}
              {label.waits ? <NameOnItsWay /> : <Text truncate>{partyText(label)}</Text>}
            </span>
          );
        },
      ),
      // What was done and to what share the room left: a few long actions would otherwise take it from every target.
      col.custom(
        { id: "action", header: t("kaeso.audit.action", "Action"), size: 200, minWidth: 152, priority: 1, grow: true },
        (r: AuditEventView) => r.action,
        (v: string) => <Text truncate>{auditActionLabel(v)}</Text>,
      ),
      ...(about
        ? []
        : [
            col.custom(
              { id: "target", header: t("kaeso.audit.target", "Target"), size: 168, minWidth: 104, priority: 1, grow: true },
              (r: AuditEventView) => r.target_id ?? "",
              (_v, r) => <TargetCell kind={r.target_kind} id={r.target_id} href={targetHref} name={nameOf} bare />,
            ),
          ]),
      col.text({ id: "ip", header: t("kaeso.audit.ip", "IP"), size: 136, priority: 3 }, (r: AuditEventView) => r.ip ?? ""),
      col.custom(
        { id: "agent", header: t("kaeso.audit.userAgent", "User agent"), size: 160, priority: 4 },
        (r: AuditEventView) => r.user_agent ?? "",
        (v: string) =>
          v ? (
            <Tooltip content={v}>
              <span className="block truncate">{describeUserAgent(v)}</span>
            </Tooltip>
          ) : null,
      ),
    ].map((c) => ({ ...c, enableSorting: false }));
  }, [lang, partyLabel, targetHref, nameOf, about]);

  const failed = log.isError && rows.length === 0;
  const empty = filtered ? (
    <Empty
      {...(about ? {} : { size: "card", icon: icons.search })}
      title={t("kaeso.audit.noMatch", "No events match these filters")}
      description={t("kaeso.audit.noMatchHint", "Remove a filter or widen the days.")}
      actions={
        <Button
          size="sm"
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
    <Empty
      {...(about ? {} : { size: "card", icon: icons.audit })}
      title={t("kaeso.audit.empty", "No events yet")}
      description={t("kaeso.audit.emptyHint", "Every change is recorded here.")}
    />
  );

  const targetField = !about && (
    <div className="min-w-0 flex-1 basis-140 sm:w-140 sm:flex-none sm:basis-auto">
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
  );
  const without = (patch: SearchPatch<AuditSearch>) => () => set({ ...patch, event: undefined });
  const { actor, action, from, to } = filters;
  const filtersSet: PhoneFilter[] = [
    ...(actor
      ? [
          {
            id: "actor",
            label: t("kaeso.audit.actor", "Actor"),
            value: actors.find((a) => a.id === actor)?.name ?? partyText(partyLabel({ kind: "user", id: actor })),
            onRemove: without({ actor: undefined }),
          },
        ]
      : []),
    ...(action && !about
      ? [{ id: "action", label: t("kaeso.audit.action", "Action"), value: auditActionLabel(action), onRemove: without({ action: undefined }) }]
      : []),
    ...(filters.by_agents ? [{ id: "agents", label: t("kaeso.audit.byAgents", "Agents"), onRemove: without({ by_agents: undefined }) }] : []),
    ...(from && to
      ? [
          {
            id: "days",
            label: t("kaeso.audit.days", "Days"),
            value: formatDateRange(pickerDate(from), pickerDate(to)),
            onRemove: without({ from: undefined, to: undefined }),
          },
        ]
      : []),
  ];
  const others = (
    <>
      <div className={phone ? "min-w-0" : FILTER_FIELD}>
        <Combobox
          aria-label={t("kaeso.audit.actor", "Actor")}
          size="sm"
          clearable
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
        <div className={phone ? "min-w-0" : FILTER_FIELD}>
          <Combobox
            aria-label={t("kaeso.audit.action", "Action")}
            size="sm"
            clearable
            placeholder={t("kaeso.audit.anyAction", "Any action")}
            options={auditActionOptions()}
            value={filters.action ?? null}
            onValueChange={(v: string | null) => set({ action: v ?? undefined, event: undefined })}
          />
        </div>
      )}
      {!phone && targetField}
      <Button
        variant="selector"
        size="sm"
        fullWidth={phone}
        pressed={!!filters.by_agents}
        onPressedChange={(on) => set({ by_agents: on || undefined, event: undefined })}
      >
        {t("kaeso.audit.byAgents", "Agents")}
      </Button>
      <DateRangePicker
        size="sm"
        fullWidth={phone}
        clearable
        aria-label={t("kaeso.audit.days", "Days")}
        placeholder={t("kaeso.audit.anyDay", "Any day")}
        value={filters.from && filters.to ? { from: pickerDate(filters.from), to: pickerDate(filters.to) } : null}
        onValueChange={(r) => set({ from: r?.from ? pickedDay(r.from) : undefined, to: r?.to ? pickedDay(r.to) : undefined, event: undefined })}
        presets={DAY_PRESETS}
        disabledDays={(d) => afterToday(d)}
      />
    </>
  );
  return (
    <>
      <PageFilters aria-label={t("kaeso.audit.filters", "Filter the audit log")}>
        {phone ? (
          <>
            {targetField}
            <PhoneFilters set={filtersSet}>{others}</PhoneFilters>
          </>
        ) : (
          others
        )}
      </PageFilters>
      {phone && !failed ? (
        <List
          aria-label={t("kaeso.audit.title", "Audit log")}
          density="comfortable"
          groups={dayGroups(rows, (r) => phoneRow(r, partyLabel, about ? undefined : nameOf))}
          onOpen={(item) => set({ event: item.id })}
          loading={log.isPending}
          ghost={{ leading: true }}
          empty={empty}
          hasMore={log.hasNextPage}
          loadingMore={log.isFetchingNextPage}
          onLoadMore={() => void log.fetchNextPage()}
        />
      ) : (
        <DataTable
          aria-label={t("kaeso.audit.title", "Audit log")}
          data={rows}
          columns={columns}
          getRowId={(r) => r.id}
          loading={log.isPending}
          error={failed ? t("kaeso.audit.loadFailed", "The audit log couldn't load") : undefined}
          onRetry={() => void log.refetch()}
          empty={empty}
          hasMore={log.hasNextPage}
          loadingMore={log.isFetchingNextPage}
          onLoadMore={() => void log.fetchNextPage()}
          onRowClick={(r) => set({ event: r.id })}
          activeRowId={event}
        />
      )}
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

function dayGroups(rows: AuditEventView[], item: (r: AuditEventView) => ListItemData): ListGroup[] {
  const groups = new Map<string, ListGroup>();
  for (const r of rows) {
    const day = dayKey(new Date(r.at));
    let group = groups.get(day);
    if (!group) {
      const zone = groups.size === 0 && (
        <Text variant="small" tone="secondary">
          {zoneName(new Date(r.at))}
        </Text>
      );
      group = { id: day, title: formatDate(r.at), items: [], ...(zone ? { actions: zone } : {}) };
      groups.set(day, group);
    }
    group.items.push(item(r));
  }
  return [...groups.values()];
}

function phoneRow(
  r: AuditEventView,
  partyLabel: (p: PartyRef) => PartyLabel,
  nameOf: ((kind: string, id: string) => string | undefined) | undefined,
): ListItemData {
  const agent = r.actor.agent;
  const label = partyLabel(agent ? { kind: "user", id: r.actor.id } : r.actor);
  const target = nameOf && r.target_kind && r.target_id ? (nameOf(r.target_kind, r.target_id) ?? r.target_id) : undefined;
  const title = auditActionLabel(r.action);
  return {
    id: r.id,
    textValue: title,
    // Many actions are too long for one line on a phone, above all in German.
    title: phoneLines(true, title),
    subtitle: [actorText(r.actor, partyLabel), target].filter(Boolean).join(" · "),
    leading: <PartyAvatar kind={r.actor.kind} label={label} size={32} agent={agent ? agentName(agent) : undefined} />,
    date: <time dateTime={r.at}>{clockTime(r.at)}</time>,
  };
}

function agentName(agent: NonNullable<ActorView["agent"]>): { name: string; model: string } {
  return { name: agent.name ?? t("kaeso.audit.deletedAgent", "Deleted agent"), model: agent.model ?? "unknown" };
}

function viaAgent(name: string, agent: ReturnType<typeof agentName>): string {
  const model = modelLabel(agent.model);
  return model
    ? t("kaeso.audit.viaAgent", "{name} · via {agent} ({model})", { name: isolated(name), agent: isolated(agent.name), model })
    : t("kaeso.audit.viaAgentOnly", "{name} · via {agent}", { name: isolated(name), agent: isolated(agent.name) });
}

function actorText(actor: ActorView, partyLabel: (p: PartyRef) => PartyLabel): string {
  if (!actor.agent) return partyText(partyLabel(actor));
  return viaAgent(partyText(partyLabel({ kind: "user", id: actor.id })), agentName(actor.agent));
}

function AgentActor({ agent, label }: { agent: NonNullable<ActorView["agent"]>; label: PartyLabel }) {
  const shown = agentName(agent);
  const text = viaAgent(partyText(label), shown);
  return (
    <Tooltip content={text}>
      <span className="flex min-w-0 items-center gap-8">
        {!label.waits && <PartyAvatar kind="user" label={label} agent={shown} />}
        {label.waits ? (
          <NameOnItsWay />
        ) : (
          <>
            <VisuallyHidden>{text}</VisuallyHidden>
            <span className="truncate" aria-hidden>
              {partyText(label)}
            </span>
          </>
        )}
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
}: {
  kind?: string | null | undefined;
  id?: string | null | undefined;
  href?: ((kind: string, id: string) => string | undefined) | undefined;
  name?: ((kind: string, id: string) => string | undefined) | undefined;
  bare?: boolean | undefined;
}) {
  if (!kind || !id) return <Text tone="tertiary">{t("common.none", "None")}</Text>;
  const to = href?.(kind, id);
  const named = name?.(kind, id);
  const label = named ? (
    <Text truncate weight="regular">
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
      {to ? (
        <Link href={to} variant={bare ? "standalone" : "inline"} className="min-w-0">
          {label}
        </Link>
      ) : (
        label
      )}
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
          actions={
            <Button size="sm" onClick={onClose}>
              {t("kaeso.audit.back", "Back to the audit log")}
            </Button>
          }
        />
      ) : (
        <div className="flex flex-col gap-32">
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
              ...(e.user_agent
                ? [{ label: t("kaeso.audit.userAgent", "User agent"), value: <NamedId name={describeUserAgent(e.user_agent)} id={e.user_agent} /> }]
                : []),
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
              <Empty size="compact" title={t("kaeso.audit.noValues", "No before or after values are kept for this kind of change.")} />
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
