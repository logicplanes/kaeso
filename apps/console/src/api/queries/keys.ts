import { queryOptions } from "@tanstack/react-query";
import { api, data } from "../client";
import { fresh } from "../fresh";
import type { KeyView } from "../generated/types";
import { allPages } from "../paging";

export interface KeyFilter {
  user?: string;
  service_account?: string;
  include_archived?: boolean;
}

export function keyFilter({ owner, archived }: { owner?: string | undefined; archived?: boolean | undefined }): KeyFilter {
  return {
    ...(owner?.startsWith("user:") ? { user: owner.slice(5) } : {}),
    ...(owner?.startsWith("sa:") ? { service_account: owner.slice(3) } : {}),
    ...(archived ? { include_archived: true } : {}),
  };
}

const AT_ONCE = 100;

const keysPage = async (org: string, project: string, search?: string) =>
  data(
    await api.GET("/platform/v1/orgs/{org}/projects/{project}/keys", {
      params: { path: { org, project }, query: { limit: AT_ONCE, ...(search ? { search } : {}) } },
    }),
  );

/** The project's first active keys, which for most projects are all of them. */
export const firstKeysQuery = (org: string, project: string) =>
  queryOptions({ queryKey: ["orgs", org, "projects", project, "keys", "first"], staleTime: fresh.moving, queryFn: () => keysPage(org, project) });

export const keySearchQuery = (org: string, project: string, search: string) =>
  queryOptions({
    queryKey: ["orgs", org, "projects", project, "keys", "search", search],
    staleTime: fresh.moving,
    queryFn: () => keysPage(org, project, search),
  });

const unarchivedKeys = (keys: KeyView[]): KeyView[] => keys.filter((k) => k.state !== "archived");

export const allKeysQuery = (org: string, project: string, { include_archived, ...owner }: KeyFilter = {}) =>
  queryOptions({
    queryKey: ["orgs", org, "projects", project, "keys", "all", owner],
    staleTime: fresh.moving,
    queryFn: (): Promise<KeyView[]> =>
      allPages(async (after) =>
        data(
          await api.GET("/platform/v1/orgs/{org}/projects/{project}/keys", {
            params: { path: { org, project }, query: { ...owner, include_archived: true, limit: 100, ...(after ? { after } : {}) } },
          }),
        ),
      ),
    ...(include_archived ? {} : { select: unarchivedKeys }),
  });
