import { infiniteQueryOptions, queryOptions } from "@tanstack/react-query";
import { api, data } from "../client";
import { fresh } from "../fresh";
import type {
  InstanceFeedbackView,
  InstanceOrgUsage,
  InstanceOrgView,
  InstanceUserOrg,
  InstanceUserView,
  InviteView,
  MemberView,
  ProjectView,
  SettingsView,
  SystemView,
  UpdateJobView,
  UpdatesView,
  UsageReportView,
} from "../generated/types";
import { allPages, nextPageParam, refetchOnFocusWhileOnePage } from "../paging";

export const instanceUserQuery = (user: string) =>
  queryOptions({
    queryKey: ["instance", "users", "one", user],
    queryFn: async (): Promise<InstanceUserView> => data(await api.GET("/platform/v1/instance/users/{user}", { params: { path: { user } } })),
  });

export const instanceUserOrgsQuery = (user: string) =>
  queryOptions({
    queryKey: ["instance", "users", "one", user, "orgs"],
    queryFn: async (): Promise<InstanceUserOrg[]> => data(await api.GET("/platform/v1/instance/users/{user}/orgs", { params: { path: { user } } })).data,
  });

export const instanceInvitesQuery = (pendingOnly: boolean) =>
  queryOptions({
    queryKey: ["instance", "users", "invites", { pendingOnly }],
    queryFn: (): Promise<InviteView[]> =>
      allPages(async (after) =>
        data(await api.GET("/platform/v1/instance/users/invites", { params: { query: { limit: 100, pending: pendingOnly, ...(after ? { after } : {}) } } })),
      ),
  });

export const instanceUsersQuery = (search: string, state: string | undefined) =>
  infiniteQueryOptions({
    queryKey: ["instance", "users", { search, state }],
    initialPageParam: undefined as string | undefined,
    queryFn: async ({ pageParam, signal, client }) => {
      const page = data(
        await api.GET("/platform/v1/instance/users", {
          params: { query: { limit: 100, ...(search ? { search } : {}), ...(state ? { state } : {}), ...(pageParam ? { after: pageParam } : {}) } },
          signal,
        }),
      );
      for (const user of page.data) client.setQueryData(instanceUserQuery(user.id).queryKey, user);
      return page;
    },
    getNextPageParam: nextPageParam,
    refetchOnWindowFocus: refetchOnFocusWhileOnePage,
  });

export const instanceOrgQuery = (org: string) =>
  queryOptions({
    queryKey: ["instance", "orgs", "one", org],
    queryFn: async (): Promise<InstanceOrgView> => data(await api.GET("/platform/v1/instance/orgs/{org}", { params: { path: { org } } })),
  });

export const instanceOrgsQuery = (search: string, sort: "created" | "deletion" = "created", sso?: boolean) =>
  infiniteQueryOptions({
    queryKey: ["instance", "orgs", { search, sort, sso }],
    initialPageParam: undefined as string | undefined,
    queryFn: async ({ pageParam, signal, client }) => {
      const page = data(
        await api.GET("/platform/v1/instance/orgs", {
          params: {
            query: {
              limit: 100,
              ...(search ? { search } : {}),
              ...(sort === "deletion" ? { sort } : {}),
              ...(sso === undefined ? {} : { sso }),
              ...(pageParam ? { after: pageParam } : {}),
            },
          },
          signal,
        }),
      );
      for (const org of page.data) client.setQueryData(instanceOrgQuery(org.id).queryKey, org);
      return page;
    },
    getNextPageParam: nextPageParam,
    refetchOnWindowFocus: refetchOnFocusWhileOnePage,
  });

export const instanceOrgUsageQuery = (org: string) =>
  queryOptions({
    queryKey: ["instance", "orgs", "one", org, "usage"],
    staleTime: fresh.moving,
    queryFn: async (): Promise<InstanceOrgUsage> => data(await api.GET("/platform/v1/instance/orgs/{org}/usage", { params: { path: { org } } })),
  });

export const instanceOrgMembersQuery = (org: string) =>
  queryOptions({
    queryKey: ["instance", "orgs", "one", org, "members"],
    queryFn: (): Promise<MemberView[]> =>
      allPages(async (after) =>
        data(await api.GET("/platform/v1/instance/orgs/{org}/members", { params: { path: { org }, query: { limit: 100, ...(after ? { after } : {}) } } })),
      ),
  });

export const instanceOrgProjectsQuery = (org: string) =>
  queryOptions({
    queryKey: ["instance", "orgs", "one", org, "projects"],
    queryFn: (): Promise<ProjectView[]> =>
      allPages(async (after) =>
        data(await api.GET("/platform/v1/instance/orgs/{org}/projects", { params: { path: { org }, query: { limit: 100, ...(after ? { after } : {}) } } })),
      ),
  });

export const instanceSsoOrgsQuery = queryOptions({
  queryKey: ["instance", "orgs", "sso"],
  queryFn: (): Promise<InstanceOrgView[]> =>
    allPages(async (after) => data(await api.GET("/platform/v1/instance/orgs", { params: { query: { limit: 100, sso: true, ...(after ? { after } : {}) } } }))),
});

export const instanceSettingsQuery = queryOptions({
  queryKey: ["instance", "settings"],
  queryFn: async (): Promise<SettingsView> => data(await api.GET("/platform/v1/instance/settings")),
});

export const systemQuery = queryOptions({
  queryKey: ["instance", "system"],
  queryFn: async (): Promise<SystemView> => data(await api.GET("/platform/v1/instance/system")),
});

export const updatesQuery = queryOptions({
  queryKey: ["instance", "updates"],
  queryFn: async (): Promise<UpdatesView> => data(await api.GET("/platform/v1/instance/updates")),
  staleTime: 60_000,
});

export const usageReportQuery = queryOptions({
  queryKey: ["instance", "usage-report"],
  queryFn: async (): Promise<UsageReportView> => data(await api.GET("/platform/v1/instance/usage-report")),
  staleTime: 60_000,
});

export const instanceFeedbackQuery = queryOptions({
  queryKey: ["instance", "feedback"],
  queryFn: async (): Promise<InstanceFeedbackView> => data(await api.GET("/platform/v1/instance/feedback")),
  staleTime: 60_000,
});

export const updateJobsQuery = infiniteQueryOptions({
  queryKey: ["instance", "updates", "jobs"],
  initialPageParam: undefined as string | undefined,
  queryFn: async ({ pageParam, signal }) =>
    data(await api.GET("/platform/v1/instance/updates/jobs", { params: { query: { limit: 20, ...(pageParam ? { after: pageParam } : {}) } }, signal })),
  getNextPageParam: nextPageParam,
  refetchOnWindowFocus: refetchOnFocusWhileOnePage,
});

export const updateJobQuery = (update: string) =>
  queryOptions({
    queryKey: ["instance", "updates", "jobs", update],
    queryFn: async (): Promise<UpdateJobView> => data(await api.GET("/platform/v1/instance/updates/jobs/{update}", { params: { path: { update } } })),
  });
