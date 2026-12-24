import { queryOptions } from "@tanstack/react-query";
import { api, data } from "../client";
import { fresh } from "../fresh";
import type { TimelineBucket, UsageRow, UsageSpan } from "../generated/types";

export type GroupBy = "day" | "week" | "month" | "model" | "key" | "member" | "route" | "project" | "billed_to" | "source";

const CHARTED = { refetchOnWindowFocus: false, staleTime: fresh.moving } as const;

export const projectUsageQuery = (org: string, project: string, from: string, to: string, groupBy: GroupBy, only: { key?: string; model?: string } = {}) =>
  queryOptions({
    ...CHARTED,
    queryKey: ["orgs", org, "projects", project, "usage", { from, to, groupBy, ...only }],
    queryFn: async (): Promise<UsageRow[]> =>
      data(
        await api.GET("/platform/v1/orgs/{org}/projects/{project}/usage", {
          params: { path: { org, project }, query: { from, to, group_by: groupBy, ...only } },
        }),
      ).data,
  });

export const orgUsageQuery = (org: string, from: string, to: string, groupBy: GroupBy, project?: string) =>
  queryOptions({
    ...CHARTED,
    queryKey: ["orgs", org, "usage", { from, to, groupBy, ...(project ? { project } : {}) }],
    queryFn: async (): Promise<UsageRow[]> =>
      data(
        await api.GET("/platform/v1/orgs/{org}/usage", {
          params: { path: { org }, query: { from, to, group_by: groupBy, ...(project ? { project } : {}) } },
        }),
      ).data,
  });

export const monthByProjectQuery = (org: string, today: string) => orgUsageQuery(org, `${today.slice(0, 8)}01`, today, "project");

export const usageSpanQuery = (org: string, project?: string) =>
  queryOptions({
    queryKey: project ? ["orgs", org, "projects", project, "usage", "span"] : ["orgs", org, "usage", "span"],
    staleTime: fresh.moving,
    queryFn: async (): Promise<UsageSpan> =>
      project
        ? data(await api.GET("/platform/v1/orgs/{org}/projects/{project}/usage/span", { params: { path: { org, project } } }))
        : data(await api.GET("/platform/v1/orgs/{org}/usage/span", { params: { path: { org } } })),
  });

export type TimelineStep = "minute" | "hour";

export interface TimelineFilter {
  group_by?: "error_kind" | "client" | "repository" | "branch";
  failed?: boolean;
}

export const timelineQuery = (org: string, project: string | undefined, from: string, to: string, step: TimelineStep, filter: TimelineFilter = {}) => {
  const query = { from, to, step, ...filter };
  return queryOptions({
    ...CHARTED,
    queryKey: project ? ["orgs", org, "projects", project, "usage", "timeline", query] : ["orgs", org, "usage", "timeline", query],
    queryFn: async ({ signal }): Promise<TimelineBucket[]> =>
      project
        ? data(await api.GET("/platform/v1/orgs/{org}/projects/{project}/usage/timeline", { params: { path: { org, project }, query }, signal })).data
        : data(await api.GET("/platform/v1/orgs/{org}/usage/timeline", { params: { path: { org }, query }, signal })).data,
  });
};
