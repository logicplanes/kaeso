import type { Query, QueryClient } from "@tanstack/react-query";
import { api, data } from "../client";
import { isApiError } from "../errors";
import { fresh } from "../fresh";
import type { KeyView, MemberView, ProjectMemberView, ServiceAccountView } from "../generated/types";
import { allKeysQuery } from "./keys";
import { projectMembersQuery, serviceAccountsQuery } from "./members";
import { orgMembersQuery } from "./orgs";

const AT_ONCE = 100;
const TRIES = 3;
// As long as a large project's list of members takes: asking for names it is about to bring costs more than the wait.
const LIST_WAIT_MS = 2000;

/** What one id stands for; `null` when the list doesn't have it, or the person may not see it. */
export interface Found<T> {
  id: string;
  item: T | null;
}

export interface ByIdQuery<T> {
  queryKey: readonly unknown[];
  queryFn: (context: { client: QueryClient }) => Promise<Found<T>>;
  staleTime: number;
  retry: false;
  meta: { quiet: true };
}

interface Source<T> {
  name: string;
  /** What its ids start with, where other things can stand in an id's place. */
  prefix?: string;
  idOf: (item: T) => string;
  load: (ids: string) => Promise<T[]>;
  /** The whole list, which names its items when another part of the page has it. */
  whole?: readonly unknown[];
}

const wait = (ms: number) => new Promise<undefined>((resolve) => setTimeout(() => resolve(undefined), ms));

async function wholeList<T>(client: QueryClient, key: readonly unknown[] | undefined): Promise<T[]> {
  const list = key && (client.getQueryCache().find({ queryKey: key, exact: true }) as Query<T[]> | undefined);
  if (!list) return [];
  if (list.state.fetchStatus === "fetching") await Promise.race([list.promise?.catch(() => undefined), wait(LIST_WAIT_MS)]);
  const { data: items, isInvalidated, dataUpdatedAt } = list.state;
  return items && !isInvalidated && Date.now() - dataUpdatedAt < fresh.settled ? items : [];
}

// Tried again here, not by each id's own query, which would send every id by itself. An id the gateway refuses, such as one
// typed into the address, is found by halves, so the others keep their names.
async function loadPart<T>(source: Source<T>, ids: string[], tried = 1): Promise<Map<string, T>> {
  try {
    return new Map((await source.load(ids.join(","))).map((item) => [source.idOf(item), item]));
  } catch (error) {
    if (isApiError(error) && error.status === 400 && ids.length > 1) {
      const middle = Math.ceil(ids.length / 2);
      const halves = await Promise.all([ids.slice(0, middle), ids.slice(middle)].map((half) => loadPart(source, half).catch(() => new Map<string, T>())));
      return new Map(halves.flatMap((half) => [...half]));
    }
    if (tried === TRIES || (isApiError(error) && error.status >= 400 && error.status < 500)) throw error;
    await wait(500 * 2 ** tried);
    return loadPart(source, ids, tried + 1);
  }
}

type Batch = Map<string, Promise<unknown>>;
const collecting = new Map<string, { ids: Set<string>; answers: Promise<Batch> }>();

// Every id of a list asked for in the same moment goes out in one request, so naming a page's rows costs one, not one each.
async function together<T>(client: QueryClient, source: Source<T>, id: string): Promise<Found<T>> {
  if (source.prefix && !id.startsWith(source.prefix)) return { id, item: null };
  let batch = collecting.get(source.name);
  if (!batch) {
    const ids = new Set<string>();
    const answers = Promise.resolve().then(async (): Promise<Batch> => {
      collecting.delete(source.name);
      const held = new Map((await wholeList<T>(client, source.whole)).map((item) => [source.idOf(item), item]));
      const found: Batch = new Map([...ids].flatMap((x) => (held.has(x) ? [[x, Promise.resolve(held.get(x))] as const] : [])));
      const missing = [...ids].filter((x) => !held.has(x));
      for (let i = 0; i < missing.length; i += AT_ONCE) {
        const part = missing.slice(i, i + AT_ONCE);
        const items = loadPart(source, part);
        for (const x of part)
          found.set(
            x,
            items.then((list) => list.get(x)),
          );
      }
      return found;
    });
    batch = { ids, answers };
    collecting.set(source.name, batch);
  }
  batch.ids.add(id);
  return { id, item: ((await (await batch.answers).get(id)) as T | undefined) ?? null };
}

const byId = <T>(queryKey: readonly unknown[], id: string, source: Source<T>): ByIdQuery<T> => ({
  queryKey: [...queryKey, "by-id", id],
  queryFn: ({ client }) => together(client, source, id),
  staleTime: fresh.settled,
  retry: false,
  meta: { quiet: true },
});

const ownId = (item: { id: string }) => item.id;
const userId = (item: { user: { id: string } }) => item.user.id;

export const keyByIdQuery = (org: string, project: string, id: string): ByIdQuery<KeyView> =>
  byId(["orgs", org, "projects", project, "keys"], id, {
    name: `${project}/keys`,
    prefix: "key_",
    idOf: ownId,
    whole: allKeysQuery(org, project).queryKey,
    load: async (ids) =>
      data(await api.GET("/platform/v1/orgs/{org}/projects/{project}/keys", { params: { path: { org, project }, query: { ids, include_archived: true } } }))
        .data,
  });

export const projectMemberByIdQuery = (org: string, project: string, id: string): ByIdQuery<ProjectMemberView> =>
  byId(["orgs", org, "projects", project, "members"], id, {
    name: `${project}/members`,
    idOf: userId,
    whole: projectMembersQuery(org, project).queryKey,
    load: async (ids) => data(await api.GET("/platform/v1/orgs/{org}/projects/{project}/members", { params: { path: { org, project }, query: { ids } } })).data,
  });

export const serviceAccountByIdQuery = (org: string, project: string, id: string): ByIdQuery<ServiceAccountView> =>
  byId(["orgs", org, "projects", project, "service-accounts"], id, {
    name: `${project}/service-accounts`,
    idOf: ownId,
    whole: serviceAccountsQuery(org, project).queryKey,
    load: async (ids) =>
      data(
        await api.GET("/platform/v1/orgs/{org}/projects/{project}/service-accounts", {
          params: { path: { org, project }, query: { ids, include_archived: true } },
        }),
      ).data,
  });

export const orgMemberByIdQuery = (org: string, id: string): ByIdQuery<MemberView> =>
  byId(["orgs", org, "members"], id, {
    name: `${org}/members`,
    idOf: userId,
    whole: orgMembersQuery(org).queryKey,
    load: async (ids) => data(await api.GET("/platform/v1/orgs/{org}/members", { params: { path: { org }, query: { ids } } })).data,
  });

export const orgServiceAccountByIdQuery = (org: string, id: string): ByIdQuery<ServiceAccountView> =>
  byId(["orgs", org, "service-accounts"], id, {
    name: `${org}/service-accounts`,
    idOf: ownId,
    load: async (ids) =>
      data(await api.GET("/platform/v1/orgs/{org}/service-accounts", { params: { path: { org }, query: { ids, include_archived: true } } })).data,
  });
