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

// The month's spend cell counts the whole project's spend since the 1st, so only a budget over the same money and days belongs beside it.
export const monthSpendBudget = (limits: LimitView[] | undefined): LimitView | undefined =>
  limits?.find((l) => l.kind === "spend_budget" && l.period === "month" && l.rolling == null && l.reset_day === 1 && !l.models.length && !l.providers.length);
