import { queryOptions } from "@tanstack/react-query";
import { api, data } from "../client";
import type { PriceVersionView, ProjectPriceView } from "../generated/types";

export const projectPricesQuery = (org: string, project: string) =>
  queryOptions({
    queryKey: ["orgs", org, "projects", project, "prices"],
    queryFn: async (): Promise<ProjectPriceView[]> =>
      data(await api.GET("/platform/v1/orgs/{org}/projects/{project}/prices", { params: { path: { org, project } } })).data,
    staleTime: 60_000,
  });

/** Every version of one model's price, or of a provider's percentage when `model` is null, newest start first. */
export const priceHistoryQuery = (org: string, project: string, provider: string, model: string | null) =>
  queryOptions({
    queryKey: ["orgs", org, "projects", project, "prices", "history", provider, model ?? ""],
    queryFn: async (): Promise<PriceVersionView[]> =>
      data(
        await api.GET("/platform/v1/orgs/{org}/projects/{project}/prices/history", {
          params: { path: { org, project }, query: { provider, model_id: model ?? "", limit: 100 } },
        }),
      ).data,
    staleTime: 60_000,
  });
