import { queryOptions } from "@tanstack/react-query";
import { overviewAs } from "~/auth/overview-as";
import { api, data } from "../client";
import type { Overview } from "../generated/types";

/** How an organization or one of its projects is doing right now: today, the month and what waits for somebody. */
export const overviewQuery = (org: string, project?: string) =>
  queryOptions({
    queryKey: project ? ["orgs", org, "projects", project, "overview"] : ["orgs", org, "overview"],
    staleTime: 30_000,
    refetchInterval: 60_000,
    queryFn: async (): Promise<Overview> => {
      const answer = project
        ? data(await api.GET("/platform/v1/orgs/{org}/projects/{project}/overview", { params: { path: { org, project } } }))
        : data(await api.GET("/platform/v1/orgs/{org}/overview", { params: { path: { org } } }));
      return overviewAs(org, project, answer);
    },
  });
