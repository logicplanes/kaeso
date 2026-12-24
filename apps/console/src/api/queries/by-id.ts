import { api, data } from "../client";
import { fresh } from "../fresh";
import type { KeyView, MemberView, ProjectMemberView, ServiceAccountView } from "../generated/types";

const AT_ONCE = 100;

/** What one id stands for; `null` when the list doesn't have it, or the person may not see it. */
export interface Found<T> {
  id: string;
  item: T | null;
}

export interface ByIdQuery<T> {
  queryKey: readonly unknown[];
  queryFn: () => Promise<Found<T>>;
  staleTime: number;
  retry: false;
  meta: { quiet: true };
}

const collecting = new Map<string, { ids: Set<string>; answer: Promise<ReadonlyMap<string, unknown>> }>();

// Every id of a list asked for in the same moment goes out in one request, so naming a page's rows costs one, not one each.
async function together<T>(list: string, id: string, load: (ids: string) => Promise<T[]>, idOf: (item: T) => string): Promise<Found<T>> {
  let batch = collecting.get(list);
  if (!batch) {
    const ids = new Set<string>();
    const answer = Promise.resolve().then(async () => {
      collecting.delete(list);
      const all = [...ids];
      const parts = Array.from({ length: Math.ceil(all.length / AT_ONCE) }, (_, i) => all.slice(i * AT_ONCE, (i + 1) * AT_ONCE));
      const items = (await Promise.all(parts.map((part) => load(part.join(","))))).flat();
      return new Map(items.map((item) => [idOf(item), item]));
    });
    batch = { ids, answer };
    collecting.set(list, batch);
  }
  batch.ids.add(id);
  return { id, item: ((await batch.answer).get(id) as T | undefined) ?? null };
}

const named: Pick<ByIdQuery<unknown>, "staleTime" | "retry" | "meta"> = { staleTime: fresh.settled, retry: false, meta: { quiet: true } };

export const keyByIdQuery = (org: string, project: string, id: string): ByIdQuery<KeyView> => ({
  queryKey: ["orgs", org, "projects", project, "keys", "by-id", id],
  queryFn: () =>
    together(
      `${project}/keys`,
      id,
      async (ids) =>
        data(await api.GET("/platform/v1/orgs/{org}/projects/{project}/keys", { params: { path: { org, project }, query: { ids, include_archived: true } } }))
          .data,
      (k) => k.id,
    ),
  ...named,
});

export const projectMemberByIdQuery = (org: string, project: string, id: string): ByIdQuery<ProjectMemberView> => ({
  queryKey: ["orgs", org, "projects", project, "members", "by-id", id],
  queryFn: () =>
    together(
      `${project}/members`,
      id,
      async (ids) => data(await api.GET("/platform/v1/orgs/{org}/projects/{project}/members", { params: { path: { org, project }, query: { ids } } })).data,
      (m) => m.user.id,
    ),
  ...named,
});

export const serviceAccountByIdQuery = (org: string, project: string, id: string): ByIdQuery<ServiceAccountView> => ({
  queryKey: ["orgs", org, "projects", project, "service-accounts", "by-id", id],
  queryFn: () =>
    together(
      `${project}/service-accounts`,
      id,
      async (ids) =>
        data(
          await api.GET("/platform/v1/orgs/{org}/projects/{project}/service-accounts", {
            params: { path: { org, project }, query: { ids, include_archived: true } },
          }),
        ).data,
      (a) => a.id,
    ),
  ...named,
});

export const orgMemberByIdQuery = (org: string, id: string): ByIdQuery<MemberView> => ({
  queryKey: ["orgs", org, "members", "by-id", id],
  queryFn: () =>
    together(
      `${org}/members`,
      id,
      async (ids) => data(await api.GET("/platform/v1/orgs/{org}/members", { params: { path: { org }, query: { ids } } })).data,
      (m) => m.user.id,
    ),
  ...named,
});

/** A service account of any of the organization's projects. */
export const orgServiceAccountByIdQuery = (org: string, id: string): ByIdQuery<ServiceAccountView> => ({
  queryKey: ["orgs", org, "service-accounts", "by-id", id],
  queryFn: () =>
    together(
      `${org}/service-accounts`,
      id,
      async (ids) =>
        data(await api.GET("/platform/v1/orgs/{org}/service-accounts", { params: { path: { org }, query: { ids, include_archived: true } } })).data,
      (a) => a.id,
    ),
  ...named,
});
