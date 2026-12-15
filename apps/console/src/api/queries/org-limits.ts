import { queryOptions } from "@tanstack/react-query";
import { api, data } from "../client";
import { fresh } from "../fresh";
import type { OrgLimitModel, OrgLimitView } from "../generated/types";

export interface OrgLimitFilter {
  project?: string;
  provider?: string;
  model?: string;
}

export const orgLimitsQuery = (org: string, filter: OrgLimitFilter = {}) =>
  queryOptions({
    queryKey: ["orgs", org, "limits", filter],
    staleTime: fresh.moving,
    queryFn: async (): Promise<OrgLimitView[]> => data(await api.GET("/platform/v1/orgs/{org}/limits", { params: { path: { org }, query: filter } })).data,
  });

export const orgLimitModelsQuery = (org: string) =>
  queryOptions({
    queryKey: ["orgs", org, "limits", "models"],
    queryFn: async (): Promise<OrgLimitModel[]> => data(await api.GET("/platform/v1/orgs/{org}/limits/models", { params: { path: { org } } })).data,
  });
