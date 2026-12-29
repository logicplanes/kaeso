import { describe, expect, it } from "vitest";
import { queryClient } from "~/query";
import { ORG, PROJECT } from "~/test/fixtures";
import { logRow } from "~/test/fixtures/project-logs";
import { auditEvent } from "~/test/fixtures/shell";
import { on, page, requests } from "~/test/network";
import { auditLogQuery } from "./audit";
import { logsInfiniteQuery } from "./logs";
import { prefetchAuditLog, prefetchLogs } from "./route-prefetch";

describe("starting a page's data while its route loads", () => {
  it("starts the request log with the page's filters", async () => {
    on("GET", "orgs/:org/projects/:project/logs", page([logRow()]));
    await prefetchLogs(queryClient, ORG, PROJECT, { model: "gpt-5.4-mini" });
    expect(queryClient.getQueryData(logsInfiniteQuery(ORG, PROJECT, { model: "gpt-5.4-mini" }).queryKey)?.pages[0]?.data).toEqual([logRow()]);
  });

  it("starts the project's audit log with the page's filters", async () => {
    on("GET", "orgs/:org/projects/:project/audit-log", page([auditEvent()]));
    await prefetchAuditLog(queryClient, { org: ORG, project: PROJECT }, { action: "key.created" });
    expect(requests("GET", "orgs/:org/projects/:project/audit-log")[0]?.query.get("action")).toBe("key.created");
    expect(queryClient.getQueryData(auditLogQuery({ org: ORG, project: PROJECT }, { action: "key.created" }).queryKey)).toBeDefined();
  });
});
