import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useInfiniteQuery, useQuery, type UseQueryResult } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import {
  AppFrame,
  Banner,
  Button,
  DataTable,
  DisplayOptions,
  Empty,
  JsonView,
  KeyValue,
  Section,
  Segmented,
  Sheet,
  Skeleton,
  Status,
  Text,
  Toolbar,
  col,
  icons,
} from "@logicplanes/kaeso-ui";
import { timeTaken } from "~/format/time-taken";
import { LoadFailed } from "~/features/org/load-failed";
import { formatBytes, formatTimeZone } from "@logicplanes/kaeso-ui/format";
import { isApiError } from "~/api/errors";
import type { ToolCallEntryView, ToolCallView } from "~/api/generated/types";
import { toolCallFilters, toolCallQuery, toolCallsInfiniteQuery } from "~/api/queries/logs";
import { projectServersQuery, projectToolsQuery } from "~/api/queries/tools";
import { useNeedsRight } from "~/auth/needs-right";
import { useProjectRights } from "~/auth/rights";
import { t } from "~/i18n";
import { common } from "~/i18n/common";
import { patchSearch, type SearchPatch } from "~/search";
import { showExportProgress } from "~/shell/export-job";
import { ProjectHeader } from "~/shell/project-header";
import { usePhone } from "~/shell/use-phone";
import { usePartyName } from "../keys/party";
import type { LogsSearch } from "./logs-page";
import { startedColumn, startedText } from "./columns";
import { ReportedBy } from "../sources/reported-by";
import { useSourceNames } from "../sources/names";
import { PhoneActions } from "~/kaeso/phone-actions";
import { onPress } from "~/shell/on-press";
import { NotLogged } from "./not-logged";
import { useLiveToolCalls } from "./live";
import {
  FilterToolbar,
  IdSearch,
  LiveButton,
  RangeControls,
  useLoadMoreNearEnd,
  usePartyFilters,
  useRowStepping,
  densityRow,
  type Density,
  type FilterDef,
} from "./toolbar";
import { toolClientLabel } from "~/format/clients";
import { toolCallStatus as statusOf, toolErrorLabel as errorLabel, TOOL_CALL_STATUSES, TOOL_ERROR_TYPES } from "~/format/labels";

// Each kind is a page of its own, so switching draws the switch anew; whoever had the focus on it gets it back
// there. Only for a moment: a switch drawn later, on another visit, leaves the focus alone.
let refocusKindSwitchUntil = 0;

export function KindSwitch({ value, onChange }: { value: "models" | "tools"; onChange: (kind: "tools" | undefined) => void }) {
  const own = useRef<HTMLDivElement | null>(null);
  useEffect(() => {
    if (performance.now() > refocusKindSwitchUntil) return;
    // After the radio group has registered its options, or its arrow keys start from the wrong one.
    const frame = requestAnimationFrame(() => {
      refocusKindSwitchUntil = 0;
      own.current?.querySelector<HTMLElement>("[role=radio][aria-checked=true]")?.focus();
    });
    return () => cancelAnimationFrame(frame);
  }, []);
  return (
    <div ref={own} className="shrink-0">
      <Segmented
        size="sm"
        aria-label={t("logs.kind", "What to show")}
        value={value}
        onValueChange={(v) => {
          if (own.current?.contains(document.activeElement)) refocusKindSwitchUntil = performance.now() + 1000;
          onChange(v === "tools" ? "tools" : undefined);
        }}
        options={[
          { value: "models", label: t("logs.kind.models", "Models") },
          { value: "tools", label: t("logs.kind.tools", "Tools") },
        ]}
      />
    </div>
  );
}

const ToolCallsExportDialog = onPress(
  () => import("./export-dialog"),
  (m) => m.ToolCallsExportDialog,
);

type ToolFilterId = "key" | "member" | "source" | "server" | "tool" | "status" | "error";
const TOOL_FILTER_IDS: ToolFilterId[] = ["key", "member", "source", "server", "tool", "status", "error"];
const SEARCH_OF: Record<ToolFilterId, keyof LogsSearch> = {
  key: "key",
  member: "member",
  source: "source_id",
  server: "call_server",
  tool: "call_tool",
  status: "call_status",
  error: "call_error",
};

export function ToolCallsPage({ org, project, search }: { org: string; project: string; search: LogsSearch }) {
  const navigate = useNavigate();
  const partyName = usePartyName(org, project);
  const phone = usePhone();
  const rights = useProjectRights(org, project);
  const [exporting, setExporting] = useState(false);
  const { keyName, memberName, keyChoices, memberChoices } = usePartyFilters(org, project);
  const sources = useSourceNames(org, project);
  const tools = useQuery(projectToolsQuery(org, project));
  const servers = useQuery(projectServersQuery(org, project));
  const [density, setDensity] = useState<Density>("default");
  const scroller = useRef<HTMLDivElement | null>(null);
  const filters = toolCallFilters(search);
  const calls = useInfiniteQuery(toolCallsInfiniteQuery(org, project, filters));
  const base = useMemo(() => calls.data?.pages.flatMap((p) => p.data) ?? [], [calls.data]);
  const { rows, pending, fresh, cut, showPending } = useLiveToolCalls({ org, project, filters, live: !!search.live, base, scroller });
  const hasNextPage = calls.hasNextPage && !cut;
  const setSearch = (patch: SearchPatch<LogsSearch>) => {
    void navigate({ to: "/orgs/$org/projects/$project/logs", params: { org, project }, search: patchSearch(search, patch), replace: true });
  };
  useLoadMoreNearEnd(scroller, { ...calls, hasNextPage });
  useRowStepping(rows, search.call, (id) => setSearch({ call: id }));

  const spansDays = search.from && search.to ? search.from !== search.to : search.range !== "1h";
  const serverName = useCallback((id: string) => servers.data?.find((s) => s.id === id)?.name ?? id, [servers.data]);
  const reported = sources.sources.length > 0 || !!search.source_id;
  const filterDefs: FilterDef[] = TOOL_FILTER_IDS.filter((id) => id !== "source" || reported).map((id): FilterDef => {
    const value = search[SEARCH_OF[id]] as string | undefined;
    switch (id) {
      case "key":
        return { id, label: t("logs.filter.key", "Key"), value, withValues: keyChoices, valueLabel: keyName, searchable: true };
      case "member":
        return { id, label: t("logs.filter.member", "Member"), value, withValues: memberChoices, valueLabel: memberName, searchable: true };
      case "source":
        return {
          id,
          label: t("logs.filter.reportedBy", "Reported by"),
          value,
          values: sources.sources.map((x) => ({ value: x.id, label: x.name })),
          valueLabel: sources.name,
          searchable: true,
        };
      case "server":
        return {
          id,
          label: t("logs.tools.server", "MCP server"),
          value,
          values: (servers.data ?? []).map((s) => ({ value: s.id, label: s.name })),
          valueLabel: serverName,
          searchable: true,
        };
      case "tool":
        return {
          id,
          label: t("logs.tools.tool", "Tool"),
          value,
          values: (tools.data ?? [])
            .filter((tool) => !search.call_server || tool.server === search.call_server)
            .map((tool) => ({ value: tool.exposed_name, label: tool.exposed_name })),
          searchable: true,
          width: "lg",
        };
      case "status":
        return { id, label: common.status(), value, values: TOOL_CALL_STATUSES.map((s) => ({ value: s, label: statusOf(s).label })) };
      case "error":
        return { id, label: t("logs.filter.error", "Error kind"), value, values: TOOL_ERROR_TYPES.map((e) => ({ value: e, label: errorLabel(e) })) };
    }
  });
  const setFilter = (id: string, v: string | undefined) => {
    if (id === "status") setSearch({ call_status: v === "ok" || v === "error" || v === "refused" ? v : undefined, call: undefined });
    else setSearch({ [SEARCH_OF[id as ToolFilterId]]: v, call: undefined });
  };
  const filtered = filterDefs.some((f) => f.value !== undefined);
  const clearFilters = () => setSearch(Object.assign({ call: undefined }, ...TOOL_FILTER_IDS.map((id) => ({ [SEARCH_OF[id]]: undefined }))));

  const anyReported = reported || rows.some((r) => r.source_id);
  // Built again only when what they show changes: opening a call or a live row arriving keeps the columns, so the table
  // hands back the rows it drew instead of drawing every one again. The time zone is in the time column's header.
  const timeZone = formatTimeZone();
  const sourceOf = sources.source;
  const columns = useMemo(
    () =>
      phone
        ? phoneToolColumns({ spansDays, timeZone, partyName, serverName })
        : [
            startedColumn<ToolCallView>(spansDays, "wide", timeZone),
            col.mono({ id: "tool", header: t("logs.tools.tool", "Tool"), size: 240, minWidth: 112, priority: 1 }, (r: ToolCallView) => r.tool),
            col.status({ id: "status", header: common.status(), size: 136, priority: 1 }, (r: ToolCallView) => statusOf(r.status)),
            col.text({ id: "caller", header: t("logs.tools.caller", "Caller"), size: 180, priority: 2 }, (r: ToolCallView) => partyName(r.caller)),
            col.text({ id: "client", header: t("logs.tools.client", "Client"), size: 160, priority: 3 }, (r: ToolCallView) =>
              r.client ? toolClientLabel(r.client) : "—",
            ),
            // A call a source reported names its server as the client wrote it, with no server of Kaeso's.
            col.text({ id: "mcp_server", header: t("logs.tools.server", "MCP server"), size: 160, priority: 3 }, (r: ToolCallView) =>
              r.server ? serverName(r.server) : (r.server_name ?? "—"),
            ),
            ...(anyReported
              ? [
                  col.custom(
                    { id: "source", header: t("logs.filter.reportedBy", "Reported by"), size: 184, priority: 4 },
                    (r: ToolCallView) => r.source_id ?? null,
                    (v) => (v ? <ReportedBy source={sourceOf(v)} /> : "—"),
                  ),
                ]
              : []),
            col.duration({ id: "duration", header: t("logs.column.duration", "Duration"), size: 112, priority: 2 }, (r: ToolCallView) => r.duration_ms),
            col.custom(
              { id: "server", header: t("logs.tools.serverTime", "Server time"), size: 120, priority: 3 },
              (r: ToolCallView) => r.upstream_ms ?? null,
              (v) => (v === null ? "—" : timeTaken(v)),
              { align: "end" },
            ),
          ],
    [spansDays, phone, partyName, serverName, anyReported, sourceOf, timeZone],
  );
  const unavailable = calls.error && isApiError(calls.error) && calls.error.type === "unavailable";
  const canExport = rights.has("logs.export");
  const nothingToExport = calls.isSuccess && rows.length === 0;
  return (
    <>
      <ProjectHeader
        org={org}
        project={project}
        page={t("logs.title", "Request logs")}
        path="logs"
        actions={
          phone ? (
            <>
              <LiveButton live={!!search.live} onChange={(on) => setSearch({ live: on || undefined })} />
              {canExport && (
                <PhoneActions
                  items={[
                    {
                      icon: icons.download,
                      label: common.export(),
                      disabled: nothingToExport,
                      reason: t("logs.tools.noMatch", "No tool calls match these filters"),
                      onClick: () => void (showExportProgress() || setExporting(true)),
                    },
                  ]}
                />
              )}
            </>
          ) : (
            canExport && (
              <Button
                size="sm"
                leadingIcon={icons.download}
                disabled={nothingToExport}
                disabledReason={nothingToExport ? t("logs.tools.noMatch", "No tool calls match these filters") : undefined}
                onClick={() => showExportProgress() || setExporting(true)}
              >
                {common.export()}
              </Button>
            )
          )
        }
      />
      {canExport && (
        <ToolCallsExportDialog
          org={org}
          project={project}
          filters={filters}
          names={{
            key: filters.key && keyName(filters.key),
            member: filters.member && memberName(filters.member),
            server: filters.server && serverName(filters.server),
            source: filters.source_id && sources.name(filters.source_id),
          }}
          labels={{
            ...(filters.status ? { status: statusOf(filters.status).label } : {}),
            ...(filters.error ? { error: errorLabel(filters.error) } : {}),
          }}
          canContent={rights.has("logs.content.view")}
          open={exporting}
          onClose={() => setExporting(false)}
        />
      )}
      <AppFrame.Body
        padding="none"
        top={
          <FilterToolbar
            filters={filterDefs}
            onChange={setFilter}
            compact={phone}
            aria-label={t("logs.tools.filtersLabel", "Filter tool calls")}
            end={
              <>
                <IdSearch
                  label={t("logs.tools.openById", "Open a tool call by id")}
                  placeholder={t("logs.tools.callId", "Call id")}
                  onOpen={(id) => setSearch({ call: id })}
                />
                {!phone && (
                  <>
                    <LiveButton live={!!search.live} onChange={(on) => setSearch({ live: on || undefined })} />
                    <DisplayOptions rows={[densityRow(density, setDensity)]} />
                  </>
                )}
              </>
            }
          >
            <KindSwitch value="tools" onChange={(kind) => setSearch({ kind, call: undefined })} />
            {phone && <Toolbar.Spacer />}
            <RangeControls value={search} onChange={setSearch} />
          </FilterToolbar>
        }
      >
        <div ref={scroller} className="flex min-h-0 flex-col">
          {pending.length > 0 && (
            <div className="my-8 flex justify-center">
              <Button size="sm" onClick={showPending}>
                {t("logs.tools.showNew", "{count, plural, one {Show # new tool call} other {Show # new tool calls}}", { count: pending.length })}
              </Button>
            </div>
          )}
          <DataTable
            aria-label={t("logs.tools.label", "Tool calls")}
            data={rows}
            columns={columns}
            getRowId={(r) => r.id}
            density={phone ? "comfortable" : density}
            listOnPhone
            loading={calls.isPending}
            error={calls.isError && !unavailable && rows.length === 0 ? t("logs.tools.loadFailed", "Tool calls couldn't load") : undefined}
            onRetry={() => void calls.refetch()}
            empty={
              unavailable ? (
                <Empty
                  title={t("logs.unavailable", "Request logs are unavailable for now")}
                  description={t("logs.unavailableHint", "Usage and limits still work.")}
                />
              ) : filtered ? (
                <Empty
                  title={t("logs.tools.noMatch", "No tool calls match these filters")}
                  description={t("logs.noMatchHint", "Remove a filter or widen the time range.")}
                  actions={
                    <Button size="sm" onClick={clearFilters}>
                      {t("logs.clearFilters", "Clear filters")}
                    </Button>
                  }
                />
              ) : (
                <Empty
                  title={t("logs.tools.empty", "No tool calls in this range")}
                  description={t("logs.tools.emptyHint", "Calls appear here as clients use the project's MCP portal.")}
                />
              )
            }
            hasMore={hasNextPage}
            loadingMore={calls.isFetchingNextPage}
            onLoadMore={() => void calls.fetchNextPage()}
            onRowClick={(r) => setSearch({ call: r.id })}
            activeRowId={search.call}
            freshRowIds={fresh}
          />
        </div>
      </AppFrame.Body>
      <ToolCallSheet org={org} project={project} callId={search.call} onClose={() => setSearch({ call: undefined })} />
    </>
  );
}

/** A phone's row: the tool over when and by whom it was called, and at its end how it went over how long it took. */
function phoneToolColumns({
  spansDays,
  timeZone,
  partyName,
  serverName,
}: {
  spansDays: boolean;
  timeZone: string | undefined;
  partyName: (party: ToolCallView["caller"]) => string;
  serverName: (id: string) => string;
}) {
  return [
    col.custom(
      { id: "tool", header: t("logs.tools.tool", "Tool"), size: 200, minWidth: 112, grow: true, priority: 1 },
      (r: ToolCallView) => r.tool,
      (_v, r) => (
        <span className="flex w-full min-w-0 flex-col gap-2">
          <Text mono variant="small" truncate>
            {r.tool}
          </Text>
          <Text variant="small" tone="secondary" tabular truncate>
            {[startedText(r.started_at, spansDays, timeZone), partyName(r.caller), r.server ? serverName(r.server) : r.server_name].filter(Boolean).join(" · ")}
          </Text>
        </span>
      ),
    ),
    col.custom(
      { id: "status", header: common.status(), size: 120, priority: 1 },
      (r: ToolCallView) => r.status,
      (_v, r) => (
        <span className="flex min-w-0 flex-col items-end gap-2">
          <Status tone={statusOf(r.status).tone} size="sm">
            {statusOf(r.status).label}
          </Status>
          <Text variant="small" tone="secondary" tabular>
            {timeTaken(r.duration_ms)}
          </Text>
        </span>
      ),
      { align: "end" },
    ),
  ];
}

function ToolCallSheet({ org, project, callId, onClose }: { org: string; project: string; callId: string | undefined; onClose: () => void }) {
  const call = useQuery({ ...toolCallQuery(org, project, callId ?? ""), enabled: !!callId });
  return (
    <Sheet
      open={!!callId}
      onOpenChange={(o) => !o && onClose()}
      modal={false}
      size="lg"
      title={call.data?.tool ?? t("logs.tools.call", "Tool call")}
      subtitle={callId}
    >
      {callId && <CallBody key={callId} org={org} project={project} call={call} />}
    </Sheet>
  );
}

function CallBody({ org, project, call }: { org: string; project: string; call: UseQueryResult<ToolCallEntryView> }) {
  const rights = useProjectRights(org, project);
  const needs = useNeedsRight(org, project);
  const partyName = usePartyName(org, project);
  const sources = useSourceNames(org, project);
  const c = call.data;
  if (call.isError) return <LoadFailed size="md" query={call} title={t("logs.tools.callFailed", "This tool call couldn't load")} />;
  if (!c) return <Skeleton announce lines={4} />;
  const status = statusOf(c.status);
  return (
    <div className="flex flex-col gap-32">
      {c.source_id && (
        <Banner title={t("logs.tools.observed", "Reported by a source")}>
          {t("logs.tools.observedHint", "{source} reported this call; the client called the server itself, so Kaeso only logged it.", {
            source: sources.name(c.source_id),
          })}
        </Banner>
      )}
      <Section title={t("logs.inspector.outcome", "Outcome")} spacing="none">
        <KeyValue
          items={[
            { label: common.status(), value: <Status tone={status.tone}>{status.label}</Status> },
            ...(c.error_type ? [{ label: t("logs.inspector.error", "Error"), value: errorLabel(c.error_type) }] : []),
            ...(c.error_message ? [{ label: t("logs.inspector.message", "Message"), value: c.error_message }] : []),
            { label: t("logs.column.duration", "Duration"), value: timeTaken(c.duration_ms) },
            { label: t("logs.tools.serverTime", "Server time"), value: c.upstream_ms == null ? null : timeTaken(c.upstream_ms) },
          ]}
        />
      </Section>
      <Section title={t("logs.inspector.sentBy", "Sent by")} spacing="none">
        <KeyValue
          items={[
            { label: t("logs.tools.caller", "Caller"), value: partyName(c.caller) },
            ...(c.source_id ? [{ label: t("logs.filter.reportedBy", "Reported by"), value: <ReportedBy source={sources.source(c.source_id)} /> }] : []),
            ...(!c.server && c.server_name ? [{ label: t("logs.tools.server", "MCP server"), value: c.server_name }] : []),
            { label: t("logs.tools.client", "Client"), value: c.client && toolClientLabel(c.client) },
            { label: t("logs.tools.onServer", "Name on the server"), value: c.upstream_tool, mono: true },
            { label: t("logs.tools.protocol", "MCP version"), value: c.protocol_version, mono: true },
            { label: t("logs.tools.sizes", "Request and answer"), value: `${formatBytes(c.request_bytes)} · ${formatBytes(c.response_bytes)}` },
          ]}
        />
      </Section>
      {!rights.has("logs.content.view") ? (
        <Empty size="compact" title={t("logs.inspector.noContentRight", "You can't see request content")} description={needs("logs.content.view")} />
      ) : c.content ? (
        <>
          <Section title={t("logs.tools.arguments", "Arguments")} spacing="none">
            <JsonView value={c.content.arguments} defaultDepth={4} />
          </Section>
          <Section title={t("logs.tools.result", "Answer")} spacing="none">
            <JsonView value={c.content.result} defaultDepth={4} />
          </Section>
        </>
      ) : (
        <NotLogged observed={!!c.source_id} />
      )}
    </div>
  );
}
