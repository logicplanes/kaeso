import type { QueryClient } from "@tanstack/react-query";
import { loadedProjectRights } from "~/auth/rights";
import { auditLogQuery, type AuditFilters, type AuditScope } from "./audit";
import { logEntryQuery, logsInfiniteQuery, toolCallFilters, toolCallsInfiniteQuery, type LogFilters, type ToolCallSearch } from "./logs";
import { sourcesQuery } from "./sources";
import { projectServersQuery, projectToolsQuery } from "./tools";

export function prefetchLogs(client: QueryClient, org: string, project: string, filters: LogFilters): Promise<void> {
  return client.prefetchInfiniteQuery(logsInfiniteQuery(org, project, filters));
}

/** One logged request, for a sheet opened by its address; the one already loaded when a filter changes with it open. */
export async function prefetchLogEntry(client: QueryClient, org: string, project: string, log: string): Promise<void> {
  await client.ensureQueryData(logEntryQuery(org, project, log));
}

/** The tool calls with the address's filters, and the tools, servers and sources their rows and filters name. */
export async function prefetchToolCalls(client: QueryClient, org: string, project: string, search: ToolCallSearch): Promise<void> {
  const rights = loadedProjectRights(client, org, project);
  await Promise.all([
    client.prefetchInfiniteQuery(toolCallsInfiniteQuery(org, project, toolCallFilters(search))),
    client.prefetchQuery(projectToolsQuery(org, project)),
    client.prefetchQuery(projectServersQuery(org, project)),
    rights.has("sources.view") && client.prefetchQuery(sourcesQuery(org, project)),
  ]);
}

export function prefetchAuditLog(client: QueryClient, scope: AuditScope, filters: AuditFilters): Promise<void> {
  return client.prefetchInfiniteQuery(auditLogQuery(scope, filters));
}
