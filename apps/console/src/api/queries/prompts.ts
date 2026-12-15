import { queryOptions } from "@tanstack/react-query";
import { api, data } from "../client";
import { fresh } from "../fresh";
import type { PromptUsage, PromptVersionView, PromptView } from "../generated/types";
import { allPages } from "../paging";

export const promptsKey = (org: string, project: string) => ["orgs", org, "projects", project, "prompts"];

/** A project's prompts, archived ones included, so a past request still names its prompt. */
export const promptsQuery = (org: string, project: string) =>
  queryOptions({
    queryKey: [...promptsKey(org, project), "list"],
    queryFn: (): Promise<PromptView[]> =>
      allPages(async (after) =>
        data(
          await api.GET("/platform/v1/orgs/{org}/projects/{project}/prompts", {
            params: { path: { org, project }, query: { limit: 100, include_archived: true, ...(after ? { after } : {}) } },
          }),
        ),
      ),
  });

export const promptQuery = (org: string, project: string, prompt: string) =>
  queryOptions({
    queryKey: [...promptsKey(org, project), "one", prompt],
    queryFn: async (): Promise<PromptView> =>
      data(await api.GET("/platform/v1/orgs/{org}/projects/{project}/prompts/{prompt}", { params: { path: { org, project, prompt } } })),
  });

export const promptVersionsQuery = (org: string, project: string, prompt: string) =>
  queryOptions({
    queryKey: [...promptsKey(org, project), "one", prompt, "versions"],
    queryFn: (): Promise<PromptVersionView[]> =>
      allPages(async (after) =>
        data(
          await api.GET("/platform/v1/orgs/{org}/projects/{project}/prompts/{prompt}/versions", {
            params: { path: { org, project, prompt }, query: { limit: 100, ...(after ? { after } : {}) } },
          }),
        ),
      ),
  });

export const promptUsageQuery = (org: string, project: string, prompt: string) =>
  queryOptions({
    queryKey: [...promptsKey(org, project), "one", prompt, "usage"],
    staleTime: fresh.moving,
    queryFn: async (): Promise<PromptUsage> =>
      data(await api.GET("/platform/v1/orgs/{org}/projects/{project}/prompts/{prompt}/usage", { params: { path: { org, project, prompt } } })),
  });
