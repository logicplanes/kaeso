import { queryOptions } from "@tanstack/react-query";
import { api, data } from "../client";
import { fresh } from "../fresh";
import type { KeyProvisionView } from "../generated/types";
import { allPages } from "../paging";

export const projectKeyProvisionsKey = (org: string, project: string) => ["orgs", org, "projects", project, "key-provisions"];

export const projectKeyProvisionsQuery = (org: string, project: string) =>
  queryOptions({
    queryKey: projectKeyProvisionsKey(org, project),
    staleTime: fresh.moving,
    queryFn: (): Promise<KeyProvisionView[]> =>
      allPages(async (after) =>
        data(
          await api.GET("/platform/v1/orgs/{org}/projects/{project}/key-provisions", {
            params: { path: { org, project }, query: { limit: 100, include_closed: true, ...(after ? { after } : {}) } },
          }),
        ),
      ),
  });

export const myKeyProvisionsQuery = queryOptions({
  queryKey: ["me", "key-provisions"],
  staleTime: fresh.moving,
  queryFn: (): Promise<KeyProvisionView[]> =>
    allPages(async (after) => data(await api.GET("/platform/v1/me/key-provisions", { params: { query: { limit: 100, ...(after ? { after } : {}) } } }))),
});
