import { queryOptions } from "@tanstack/react-query";
import { api, data } from "../client";
import { fresh } from "../fresh";
import type { LogView } from "../generated/types";

/** The newest few requests, as many as a project's overview shows at most; apart from the request log's queries, whose weight the overview's first load can't carry. */
export const latestLogsQuery = (org: string, project: string) =>
  queryOptions({
    queryKey: ["orgs", org, "projects", project, "logs", "latest"],
    staleTime: fresh.moving,
    queryFn: async ({ signal }): Promise<LogView[]> =>
      data(await api.GET("/platform/v1/orgs/{org}/projects/{project}/logs", { params: { path: { org, project }, query: { limit: 7 } }, signal })).data,
  });
