import { infiniteQueryOptions, keepPreviousData, queryOptions } from "@tanstack/react-query";
import { api, data } from "../client";
import type { EvalView } from "../generated/types";
import { allPages, nextPageParam } from "../paging";

export const evalsKey = (org: string, project: string) => ["orgs", org, "projects", project, "evals"];

const open = (e: EvalView | undefined) => e?.state === "queued" || e?.state === "running";

/** A project's evals, newest first; refreshed while one is open. */
export const evalsQuery = (org: string, project: string) =>
  queryOptions({
    queryKey: [...evalsKey(org, project), "list"],
    queryFn: (): Promise<EvalView[]> =>
      allPages(async (after) =>
        data(
          await api.GET("/platform/v1/orgs/{org}/projects/{project}/evals", {
            params: { path: { org, project }, query: { limit: 100, ...(after ? { after } : {}) } },
          }),
        ),
      ),
    refetchInterval: (q) => (q.state.data?.some(open) ? 5_000 : false),
  });

export const evalQuery = (org: string, project: string, run: string) =>
  queryOptions({
    queryKey: [...evalsKey(org, project), "one", run],
    queryFn: async (): Promise<EvalView> =>
      data(await api.GET("/platform/v1/orgs/{org}/projects/{project}/evals/{eval}", { params: { path: { org, project, eval: run } } })),
    refetchInterval: (q) => (open(q.state.data) ? 5_000 : false),
  });

/** An eval's results; read again while it runs, and once more when its state changes. */
export const evalResultsQuery = (org: string, project: string, run: string, state: string) =>
  infiniteQueryOptions({
    queryKey: [...evalsKey(org, project), "one", run, "results", state],
    refetchInterval: state === "queued" || state === "running" ? 5_000 : false,
    placeholderData: keepPreviousData,
    initialPageParam: undefined as string | undefined,
    queryFn: async ({ pageParam }) =>
      data(
        await api.GET("/platform/v1/orgs/{org}/projects/{project}/evals/{eval}/results", {
          params: { path: { org, project, eval: run }, query: { limit: 25, ...(pageParam ? { after: pageParam } : {}) } },
        }),
      ),
    getNextPageParam: nextPageParam,
  });

export const evalPath = (org: string, project: string, run: string) =>
  `/platform/v1/orgs/${encodeURIComponent(org)}/projects/${encodeURIComponent(project)}/evals/${encodeURIComponent(run)}`;
