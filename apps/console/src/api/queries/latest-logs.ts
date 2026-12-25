import { queryOptions } from "@tanstack/react-query";
import { api, data } from "../client";
import { fresh } from "../fresh";
import type { LogView } from "../generated/types";

// Without a start, a project that rests would have the store read its whole log every time.
const WITHIN = 30 * 86_400_000;

/** The newest few requests, of the last 30 days, as many as a project's overview shows at most; apart from the request log's queries, whose weight the overview's first load can't carry. */
export const latestLogsQuery = (org: string, project: string) =>
  queryOptions({
    queryKey: ["orgs", org, "projects", project, "logs", "latest"],
    staleTime: fresh.moving,
    queryFn: async ({ signal }): Promise<LogView[]> =>
      data(
        await api.GET("/platform/v1/orgs/{org}/projects/{project}/logs", {
          params: { path: { org, project }, query: { from: new Date(Date.now() - WITHIN).toISOString(), limit: 7 } },
          signal,
        }),
      ).data,
  });
