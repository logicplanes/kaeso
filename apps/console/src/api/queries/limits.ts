import { queryOptions } from "@tanstack/react-query";
import { api, data } from "../client";
import type { LimitView } from "../generated/types";

export interface LimitFilter {
  level?: "project" | "member" | "key";
  user?: string;
  service_account?: string;
  key?: string;
  provider?: string;
}

export const limitsQuery = (org: string, project: string, filter: LimitFilter = {}) =>
  queryOptions({
    queryKey: ["orgs", org, "projects", project, "limits", filter],
    queryFn: async (): Promise<LimitView[]> =>
      data(await api.GET("/platform/v1/orgs/{org}/projects/{project}/limits", { params: { path: { org, project }, query: filter } })).data,
  });

// The month's spend cell counts the whole project's spend since the 1st at 00:00 UTC, so only a budget over the same money
// whose window starts at that instant belongs beside it; a reset at another hour or in another time zone counts other requests.
// An organization's budget belongs beside its month only when it counts every project.
type MonthBudget = Pick<LimitView, "kind" | "period" | "rolling" | "models" | "providers" | "window_start"> & { projects?: readonly string[] | undefined };

export const monthSpendBudget = <L extends MonthBudget>(limits: L[] | undefined, now = new Date()): (L & { window_start: string }) | undefined => {
  const month = Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), 1);
  return limits?.find(
    (l): l is L & { window_start: string } =>
      l.kind === "spend_budget" &&
      l.period === "month" &&
      l.rolling == null &&
      !l.models.length &&
      !l.providers.length &&
      !l.projects?.length &&
      l.window_start != null &&
      Date.parse(l.window_start) === month,
  );
};
