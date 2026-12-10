import { queryOptions } from "@tanstack/react-query";
import { api, data } from "~/api/client";

export const modelTokensQuery = (org: string, project: string) =>
  queryOptions({
    queryKey: ["orgs", org, "projects", project, "identity-provider-tokens"],
    queryFn: async ({ signal }) =>
      data(
        await api.GET("/platform/v1/orgs/{org}/projects/{project}/identity-provider-tokens", {
          params: { path: { org, project } },
          signal,
        }),
      ),
  });
