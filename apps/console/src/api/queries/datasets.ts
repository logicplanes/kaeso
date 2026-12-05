import { infiniteQueryOptions, queryOptions } from "@tanstack/react-query";
import { api, data } from "../client";
import type { DatasetView } from "../generated/types";
import { allPages, nextPageParam } from "../paging";

export const datasetsKey = (org: string, project: string) => ["orgs", org, "projects", project, "datasets"];

/** A project's datasets, archived ones included, so an eval that ran on one still names it. */
export const datasetsQuery = (org: string, project: string) =>
  queryOptions({
    queryKey: [...datasetsKey(org, project), "list"],
    queryFn: (): Promise<DatasetView[]> =>
      allPages(async (after) =>
        data(
          await api.GET("/platform/v1/orgs/{org}/projects/{project}/datasets", {
            params: { path: { org, project }, query: { limit: 100, include_archived: true, ...(after ? { after } : {}) } },
          }),
        ),
      ),
  });

export const datasetQuery = (org: string, project: string, dataset: string) =>
  queryOptions({
    queryKey: [...datasetsKey(org, project), "one", dataset],
    queryFn: async (): Promise<DatasetView> =>
      data(await api.GET("/platform/v1/orgs/{org}/projects/{project}/datasets/{dataset}", { params: { path: { org, project, dataset } } })),
  });

export const datasetItemsQuery = (org: string, project: string, dataset: string) =>
  infiniteQueryOptions({
    queryKey: [...datasetsKey(org, project), "one", dataset, "items"],
    initialPageParam: undefined as string | undefined,
    queryFn: async ({ pageParam }) =>
      data(
        await api.GET("/platform/v1/orgs/{org}/projects/{project}/datasets/{dataset}/items", {
          params: { path: { org, project, dataset }, query: { limit: 50, ...(pageParam ? { after: pageParam } : {}) } },
        }),
      ),
    getNextPageParam: nextPageParam,
  });

export const datasetPath = (org: string, project: string, dataset: string) =>
  `/platform/v1/orgs/${encodeURIComponent(org)}/projects/${encodeURIComponent(project)}/datasets/${encodeURIComponent(dataset)}`;
