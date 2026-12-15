import { focusManager, InfiniteQueryObserver, QueryObserver, type InfiniteData, type QueryKey } from "@tanstack/react-query";
import { waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { queryClient } from "~/query";
import { sessionQuery } from "~/auth/session-queries";
import { ORG, PROJECT, signedIn } from "~/test/fixtures";
import { instanceOrg, instanceUser } from "~/test/fixtures/instance-account";
import { logEntry, logRow } from "~/test/fixtures/project-logs";
import { auditEvent } from "~/test/fixtures/shell";
import { on, page, requests, type ApiRequest } from "~/test/network";
import { auditLogQuery } from "./audit";
import { instanceOrgsQuery, instanceUsersQuery } from "./instance";
import { logEntryQuery, logsInfiniteQuery } from "./logs";
import { projectMembersQuery } from "./members";
import { projectUsageQuery } from "./usage";
import { refetchOnFocusWhileOnePage } from "../paging";

const refocus = () => {
  focusManager.setFocused(true);
  queryClient.getQueryCache().onFocus();
};

afterEach(() => focusManager.setFocused(undefined));

const twoPages =
  <T>(first: T, second: T) =>
  ({ query }: ApiRequest) =>
    query.get("after") ? page([second]) : page([first], "cur_2");

const lists = [
  {
    name: "request log",
    path: "orgs/:org/projects/:project/logs",
    reply: twoPages(logRow({ id: "req_1" }), logRow({ id: "req_2" })),
    options: () => logsInfiniteQuery(ORG, PROJECT, {}),
  },
  {
    name: "audit log",
    path: "orgs/:org/audit-log",
    reply: twoPages(auditEvent({ id: "evt_1" }), auditEvent({ id: "evt_2" })),
    options: () => auditLogQuery({ org: ORG }, {}),
  },
  {
    name: "instance's users",
    path: "instance/users",
    reply: twoPages(instanceUser({ id: "usr_1" }), instanceUser({ id: "usr_2" })),
    options: () => instanceUsersQuery("", undefined),
  },
  {
    name: "instance's organizations",
    path: "instance/orgs",
    reply: twoPages(instanceOrg({ id: "org_1" }), instanceOrg({ id: "org_2" })),
    options: () => instanceOrgsQuery(""),
  },
];

describe("a long list when the window regains focus", () => {
  it.each(lists)("refreshes the $name while one page is loaded, and leaves loaded pages alone after that", async ({ path, reply, options }) => {
    on("GET", path, reply);
    const observer = new InfiniteQueryObserver<unknown, Error, InfiniteData<unknown>, QueryKey, unknown>(queryClient, {
      ...(options() as object),
      staleTime: 0,
    } as never);
    const stop = observer.subscribe(() => undefined);
    await waitFor(() => expect(requests("GET", path)).toHaveLength(1));

    refocus();
    await waitFor(() => expect(requests("GET", path)).toHaveLength(2));

    await observer.fetchNextPage();
    expect(requests("GET", path)).toHaveLength(3);
    refocus();
    expect(queryClient.isFetching()).toBe(0);
    expect(requests("GET", path)).toHaveLength(3);
    stop();
  });
});

describe("a long list that hasn't loaded yet", () => {
  it("loads on focus", () => {
    expect(refetchOnFocusWhileOnePage({ state: { data: undefined } })).toBe(true);
  });
});

describe("how long data stays fresh", () => {
  const aged = async (options: { queryKey: QueryKey }, ms: number) => {
    queryClient
      .getQueryCache()
      .find({ queryKey: options.queryKey })
      ?.setState({ dataUpdatedAt: Date.now() - ms });
    await queryClient.prefetchQuery(options as never);
  };

  it("asks again for usage, which moves with every request, once it is a minute old", async () => {
    on("GET", "orgs/:org/projects/:project/usage", { data: [] });
    const usage = projectUsageQuery(ORG, PROJECT, "2026-10-01", "2026-10-15", "day");
    await queryClient.fetchQuery(usage);
    await aged(usage, 59_000);
    expect(requests("GET", "orgs/:org/projects/:project/usage")).toHaveLength(1);
    await aged(usage, 61_000);
    expect(requests("GET", "orgs/:org/projects/:project/usage")).toHaveLength(2);
  });

  it("keeps a project's members, which change only when someone changes them, for five minutes", async () => {
    on("GET", "orgs/:org/projects/:project/members", page([]));
    const members = projectMembersQuery(ORG, PROJECT);
    await queryClient.fetchQuery(members);
    await aged(members, 4 * 60_000 + 59_000);
    expect(requests("GET", "orgs/:org/projects/:project/members")).toHaveLength(1);
    await aged(members, 5 * 60_000 + 1_000);
    expect(requests("GET", "orgs/:org/projects/:project/members")).toHaveLength(2);
  });

  it("keeps a request's details, which don't change, for minutes", async () => {
    on("GET", "orgs/:org/projects/:project/logs/:log", logEntry());
    await queryClient.fetchQuery(logEntryQuery(ORG, PROJECT, "req_0001"));
    queryClient
      .getQueryCache()
      .find({ queryKey: logEntryQuery(ORG, PROJECT, "req_0001").queryKey })
      ?.setState({ dataUpdatedAt: Date.now() - 60_000 });
    await queryClient.prefetchQuery(logEntryQuery(ORG, PROJECT, "req_0001"));
    expect(requests("GET", "orgs/:org/projects/:project/logs/:log")).toHaveLength(1);
  });

  it("shares a session checked within the minute between pages and their parts, and checks it again on focus after that", async () => {
    signedIn();
    await queryClient.fetchQuery(sessionQuery);
    const observers = [new QueryObserver(queryClient, sessionQuery), new QueryObserver(queryClient, sessionQuery)];
    const stops = observers.map((o) => o.subscribe(() => undefined));
    expect(queryClient.isFetching()).toBe(0);
    expect(requests("GET", "auth/session")).toHaveLength(1);

    queryClient
      .getQueryCache()
      .find({ queryKey: sessionQuery.queryKey })
      ?.setState({ dataUpdatedAt: Date.now() - 59_000 });
    refocus();
    expect(queryClient.isFetching()).toBe(0);
    queryClient
      .getQueryCache()
      .find({ queryKey: sessionQuery.queryKey })
      ?.setState({ dataUpdatedAt: Date.now() - 61_000 });
    refocus();
    await waitFor(() => expect(requests("GET", "auth/session")).toHaveLength(2));
    for (const stop of stops) stop();
  });
});
