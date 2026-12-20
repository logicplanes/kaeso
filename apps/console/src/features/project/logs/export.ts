import type { ExportFile } from "~/api/download";
import { logsParams, toolCallParams, type LogFilters, type ToolCallFilters } from "~/api/queries/logs";
import { dialectLabel, errorKindLabel, sourceLabel } from "~/format/labels";
import { fullDayLabel } from "~/format/period";
import { formatDuration, formatNumber } from "@logicplanes/kaeso-ui/format";
import { clientLabel } from "~/format/clients";
import { t } from "~/i18n";
import { common } from "~/i18n/common";

export type ExportFormat = "csv" | "jsonl" | "content";

const PERIOD = { "1h": "hour", "24h": "day", "7d": "week", "30d": "month" } as const;

export function exportSummary(f: LogFilters): string {
  const period = f.from && f.to ? (f.from === f.to ? "date" : "span") : PERIOD[f.range ?? "24h"];
  const days = f.from && f.to ? { day: fullDayLabel(f.from), from: fullDayLabel(f.from), to: fullDayLabel(f.to) } : {};
  const count = exportFilters(f).length;
  return count
    ? t(
        "logs.export.summaryFiltered",
        "{period, select, hour {Every request from the last hour that matches {count, plural, one {this filter} other {these filters}}, newest first.} day {Every request from the last 24 hours that matches {count, plural, one {this filter} other {these filters}}, newest first.} week {Every request from the last 7 days that matches {count, plural, one {this filter} other {these filters}}, newest first.} month {Every request from the last 30 days that matches {count, plural, one {this filter} other {these filters}}, newest first.} date {Every request on {day} that matches {count, plural, one {this filter} other {these filters}}, newest first.} other {Every request from {from} to {to} that matches {count, plural, one {this filter} other {these filters}}, newest first.}}",
        { period, count, ...days },
      )
    : t(
        "logs.export.summary",
        "{period, select, hour {Every request from the last hour, newest first.} day {Every request from the last 24 hours, newest first.} week {Every request from the last 7 days, newest first.} month {Every request from the last 30 days, newest first.} date {Every request on {day}, newest first.} other {Every request from {from} to {to}, newest first.}}",
        { period, ...days },
      );
}

export type ExportNames = {
  key?: string | undefined;
  member?: string | undefined;
  /** The name of the group. */
  group?: string | undefined;
  model?: string | undefined;
  provider?: string | undefined;
  /** The name of the source that reported the requests. */
  source?: string | undefined;
  /** The minimum cost as the organization's currency writes it. */
  minCost?: string | undefined;
};

export const outcomeLabel = (failed: boolean): string => (failed ? t("logs.filter.outcomeFailed", "Failed") : t("logs.filter.outcomeSucceeded", "Succeeded"));

export const cacheLabel = (verdict: "hit" | "miss" | "bypass"): string =>
  ({
    hit: t("logs.filter.cacheHit", "Answered from the cache"),
    miss: t("logs.filter.cacheMiss", "Sent to the provider"),
    bypass: t("logs.filter.cacheBypass", "Passed the cache by"),
  })[verdict];

export function exportFilters(f: LogFilters, names: ExportNames = {}): { label: string; value: string }[] {
  const filters: { label: string; value: string | false | undefined }[] = [
    { label: t("logs.filter.key", "Key"), value: f.key && (names.key ?? f.key) },
    { label: t("logs.filter.member", "Member"), value: f.member && (names.member ?? f.member.replace(/^(user|sa):/, "")) },
    { label: t("logs.filter.group", "Group"), value: f.group && (names.group ?? f.group) },
    { label: common.model(), value: f.model && (names.model ?? f.model) },
    { label: t("logs.filter.requestedModel", "Requested model"), value: f.requested_model },
    { label: t("logs.filter.tag", "Tag"), value: f.tag },
    { label: t("logs.filter.routeLabel", "Route label"), value: f.route_label },
    { label: t("logs.filter.feedback", "Feedback"), value: f.feedback },
    { label: t("logs.filter.minScore", "Score at least"), value: f.min_score !== undefined && formatNumber(f.min_score) },
    { label: t("logs.filter.maxScore", "Score at most"), value: f.max_score !== undefined && formatNumber(f.max_score) },
    { label: t("logs.filter.prompt", "Prompt"), value: f.prompt },
    { label: t("logs.filter.promptVersion", "Prompt version"), value: f.prompt_version !== undefined && String(f.prompt_version) },
    { label: t("logs.filter.client", "Client"), value: f.client && clientLabel(f.client) },
    {
      label: t("logs.filter.errorMessage", "Error message"),
      value: f.error_message && t("logs.filter.containsText", "contains “{text}”", { text: f.error_message }),
    },
    { label: common.provider(), value: f.provider && (names.provider ?? f.provider) },
    { label: t("logs.filter.appFormat", "App format"), value: f.ingress && dialectLabel(f.ingress) },
    { label: t("logs.filter.providerFormat", "Provider format"), value: f.egress && dialectLabel(f.egress) },
    { label: common.status(), value: f.status !== undefined && String(f.status) },
    { label: t("logs.filter.outcome", "Outcome"), value: f.failed !== undefined && outcomeLabel(f.failed) },
    { label: t("logs.filter.responseCache", "Response cache"), value: f.response_cache && cacheLabel(f.response_cache) },
    { label: t("logs.filter.slowerThan", "Slower than"), value: !!f.min_duration_ms && formatDuration(f.min_duration_ms) },
    { label: t("logs.filter.error", "Error kind"), value: f.error && errorKindLabel(f.error) },
    {
      label: t("logs.filter.streaming", "Streaming"),
      value: f.stream !== undefined && (f.stream ? t("logs.filter.streamed", "Streamed") : t("logs.filter.notStreamed", "Not streamed")),
    },
    {
      label: t("logs.filter.source", "Source"),
      value: f.source && sourceLabel(f.source),
    },
    { label: t("logs.filter.reportedBy", "Reported by"), value: f.source_id && (names.source ?? f.source_id) },
    { label: t("logs.filter.alias", "Alias"), value: f.alias },
    { label: t("logs.filter.fellBack", "Fell back"), value: !!f.fell_back && common.yes() },
    { label: t("logs.filter.endpoint", "Endpoint"), value: f.endpoint },
    { label: t("logs.filter.minCost", "Cost at least"), value: f.min_cost && (names.minCost ?? f.min_cost) },
  ];
  return filters.flatMap(({ label, value }) => (value ? [{ label, value }] : []));
}

export const JSON_LINES = "JSON Lines";

const FILE: Record<"csv" | "jsonl", Omit<ExportFile, "name">> = {
  csv: { description: "CSV", mime: "text/csv", extension: "csv" },
  jsonl: { description: JSON_LINES, mime: "application/x-ndjson", extension: "jsonl" },
};

export function exportRequest(org: string, project: string, f: LogFilters, format: ExportFormat, now = Date.now()) {
  const params = logsParams(f, now);
  const span = { ...params, ...(params.to ? {} : { to: new Date(now).toISOString() }) };
  const query = (extra: Record<string, string | number | boolean>) =>
    new URLSearchParams(Object.entries({ ...span, ...extra }).map(([k, v]) => [k, String(v)])).toString();
  const base = `/platform/v1/orgs/${org}/projects/${project}/logs`;
  const type = format === "csv" ? "csv" : "jsonl";
  return {
    url: `${base}/export?${query({ format: type, ...(format === "content" ? { include_content: true } : {}) })}`,
    check: `${base}?${query({ limit: 1 })}`,
    file: { name: `kaeso-logs-${project}.${FILE[type].extension}`, ...FILE[type] },
  };
}

export type ToolExportNames = { key?: string | undefined; member?: string | undefined; server?: string | undefined; source?: string | undefined };

export function toolExportFilters(
  f: ToolCallFilters,
  names: ToolExportNames = {},
  labels: { status?: string; error?: string } = {},
): { label: string; value: string }[] {
  const filters: { label: string; value: string | false | undefined }[] = [
    { label: t("logs.filter.key", "Key"), value: f.key && (names.key ?? f.key) },
    { label: t("logs.filter.member", "Member"), value: f.member && (names.member ?? f.member.replace(/^(user|sa):/, "")) },
    { label: t("logs.filter.reportedBy", "Reported by"), value: f.source_id && (names.source ?? f.source_id) },
    { label: t("logs.tools.server", "MCP server"), value: f.server && (names.server ?? f.server) },
    { label: t("logs.tools.tool", "Tool"), value: f.tool },
    { label: common.status(), value: f.status && (labels.status ?? f.status) },
    { label: t("logs.filter.error", "Error kind"), value: f.error && (labels.error ?? f.error) },
  ];
  return filters.flatMap(({ label, value }) => (value ? [{ label, value }] : []));
}

export function toolExportSummary(f: ToolCallFilters): string {
  const period = f.from && f.to ? (f.from === f.to ? "date" : "span") : PERIOD[f.range ?? "24h"];
  const days = f.from && f.to ? { day: fullDayLabel(f.from), from: fullDayLabel(f.from), to: fullDayLabel(f.to) } : {};
  const count = toolExportFilters(f).length;
  return count
    ? t(
        "logs.tools.export.summaryFiltered",
        "{period, select, hour {Every tool call from the last hour that matches {count, plural, one {this filter} other {these filters}}, newest first.} day {Every tool call from the last 24 hours that matches {count, plural, one {this filter} other {these filters}}, newest first.} week {Every tool call from the last 7 days that matches {count, plural, one {this filter} other {these filters}}, newest first.} month {Every tool call from the last 30 days that matches {count, plural, one {this filter} other {these filters}}, newest first.} date {Every tool call on {day} that matches {count, plural, one {this filter} other {these filters}}, newest first.} other {Every tool call from {from} to {to} that matches {count, plural, one {this filter} other {these filters}}, newest first.}}",
        { period, count, ...days },
      )
    : t(
        "logs.tools.export.summary",
        "{period, select, hour {Every tool call from the last hour, newest first.} day {Every tool call from the last 24 hours, newest first.} week {Every tool call from the last 7 days, newest first.} month {Every tool call from the last 30 days, newest first.} date {Every tool call on {day}, newest first.} other {Every tool call from {from} to {to}, newest first.}}",
        { period, ...days },
      );
}

export function toolExportRequest(org: string, project: string, f: ToolCallFilters, format: ExportFormat, now = Date.now()) {
  const params = toolCallParams(f, now);
  const span = { ...params, ...(params.to ? {} : { to: new Date(now).toISOString() }) };
  const query = (extra: Record<string, string | number | boolean>) =>
    new URLSearchParams(Object.entries({ ...span, ...extra }).map(([k, v]) => [k, String(v)])).toString();
  const base = `/platform/v1/orgs/${org}/projects/${project}/logs/tool-calls`;
  const type = format === "csv" ? "csv" : "jsonl";
  return {
    url: `${base}/export?${query({ format: type, ...(format === "content" ? { include_content: true } : {}) })}`,
    check: `${base}?${query({ limit: 1 })}`,
    file: { name: `kaeso-tool-calls-${project}.${FILE[type].extension}`, ...FILE[type] },
  };
}
