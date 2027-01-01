import { queryOptions } from "@tanstack/react-query";
import { api, data } from "../client";
import { fresh } from "../fresh";
import type { UsageSplit, UsageStep } from "../generated/types";

/** Counted for as long as there is usage. */
export type CountedBy = "project" | "model" | "provider" | "member" | "key" | "billed_to" | "source" | "route";
/** Read from the request log, which reaches back so many days. */
export const LOGGED = ["client", "repository", "branch", "error_kind"] as const;
export type LoggedBy = (typeof LOGGED)[number];
export type SplitBy = CountedBy | LoggedBy;
export const LOG_REACH = 90;

export interface SplitAsk {
  from: string;
  to: string;
  step: UsageStep;
  by: SplitBy;
  /** What each of the groups is split into. */
  then?: SplitBy;
  top: number;
  then_top?: number;
  /** A group that is listed however small it is, as one of the `top`. */
  also?: string;
  top_by: "requests" | "tokens" | "errors" | "cost";
  /** Asks for the response times too, from the request log. */
  times?: true;
  /** Only the usage of one of these. */
  only?: { [K in CountedBy]?: string };
}

/** Usage split into its largest groups, each step by step and beside the period before. */
export const usageSplitQuery = (org: string, project: string | undefined, { only, ...ask }: SplitAsk) =>
  queryOptions({
    queryKey: project ? ["orgs", org, "projects", project, "usage", "split", { ...ask, ...only }] : ["orgs", org, "usage", "split", { ...ask, ...only }],
    refetchOnWindowFocus: false,
    staleTime: fresh.moving,
    // The board changes in place, but only while it is of the same things: another split starts anew, or its groups would have wrong names.
    placeholderData: (before, query) => {
      const had = query?.queryKey.at(-1) as Partial<SplitAsk> | undefined;
      const same = query?.queryKey.length === (project ? 7 : 5) && query.queryKey[1] === org && (!project || query.queryKey[3] === project);
      // A list has no use for what the groups of a board are made of.
      return same && had?.by === ask.by && (!ask.then || had.then === ask.then) ? before : undefined;
    },
    queryFn: async (): Promise<UsageSplit> => {
      const query = { ...ask, ...only, time_zone: "instance" };
      return project
        ? data(await api.GET("/platform/v1/orgs/{org}/projects/{project}/usage/split", { params: { path: { org, project }, query } }))
        : data(await api.GET("/platform/v1/orgs/{org}/usage/split", { params: { path: { org }, query } }));
    },
  });
