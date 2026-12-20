import { queryOptions } from "@tanstack/react-query";
import { api, data } from "../client";
import type { GroupDetail, GroupView } from "../generated/types";

export const groupsKey = (org: string) => ["orgs", org, "groups"] as const;

export const groupsQuery = (org: string) =>
  queryOptions({
    queryKey: [...groupsKey(org), "list"],
    queryFn: async (): Promise<GroupView[]> => data(await api.GET("/platform/v1/orgs/{org}/groups", { params: { path: { org } } })).data,
  });

export const groupQuery = (org: string, group: string) =>
  queryOptions({
    queryKey: [...groupsKey(org), "one", group],
    queryFn: async (): Promise<GroupDetail> => data(await api.GET("/platform/v1/orgs/{org}/groups/{group}", { params: { path: { org, group } } })),
  });

export const memberGroupsQuery = (org: string, user: string) =>
  queryOptions({
    queryKey: [...groupsKey(org), "of", user],
    queryFn: async (): Promise<GroupView[]> =>
      data(await api.GET("/platform/v1/orgs/{org}/groups", { params: { path: { org }, query: { member: user } } })).data,
  });
