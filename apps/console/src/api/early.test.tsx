import { screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ORG, signedIn } from "~/test/fixtures";
import { overview } from "~/test/fixtures/overview";
import { apiError, on, requests } from "~/test/network";
import { renderApp } from "~/test/render";
import { sessionQuery } from "~/auth/session-queries";
import { setViewAs } from "~/auth/view-as";
import { forgetUserData, ownNotes } from "~/auth/user-data";
import { queryClient } from "~/query";
import { api } from "./client";
import { askOrTakeEarly, dropEarly } from "./early";
import { overviewQuery } from "./queries/overview";

const PROVIDERS = `/platform/v1/orgs/${ORG}/providers`;
const early = (body: unknown, { status = 200, since = Date.now() } = {}) => ({ since, answer: Promise.resolve(Response.json(body, { status })) });
const providers = async () => (await api.GET("/platform/v1/orgs/{org}/providers", { params: { path: { org: ORG } } })).data?.data;
const asked = () => requests("GET", "orgs/:org/providers").length;

beforeEach(() => {
  signedIn();
  on("GET", "orgs/:org/providers", { data: ["asked by the console"] });
});

afterEach(() => {
  dropEarly();
  vi.useRealTimers();
});

describe("an answer the page's address asked for before the console was in", () => {
  it("is taken once, and the next time the console asks itself", async () => {
    window.kaesoEarly = new Map(Object.entries({ [PROVIDERS]: early({ data: ["early"] }) }));
    expect(await providers()).toEqual(["early"]);
    expect(asked()).toBe(0);
    expect(await providers()).toEqual(["asked by the console"]);
    expect(asked()).toBe(1);
  });

  it("goes through the same steps as every other answer", async () => {
    window.kaesoEarly = new Map(Object.entries({ "/platform/v1/auth/session": early({}, { status: 200 }) }));
    const answer = await askOrTakeEarly(new Request(`${window.location.origin}/platform/v1/auth/session`));
    expect(answer.ok).toBe(true);
    expect(window.kaesoEarly?.size).toBe(0);
  });

  it("is thrown away by a change, after which it may say what is no longer so", async () => {
    window.kaesoEarly = new Map(Object.entries({ [PROVIDERS]: early({ data: ["before"] }) }));
    on("POST", "auth/logout", {});
    await api.POST("/platform/v1/auth/logout");
    expect(requests("POST", "auth/logout")).toHaveLength(1);
    expect(await providers()).toEqual(["asked by the console"]);
  });

  it("is only for the same question: other filters ask the gateway", async () => {
    window.kaesoEarly = new Map(Object.entries({ [`${PROVIDERS}?limit=1`]: early({ data: ["early"] }) }));
    expect(await providers()).toEqual(["asked by the console"]);
  });

  it.each([401, 403, 404, 500])("is asked for again when it was a refusal (%i), so the console says what is true now", async (status) => {
    window.kaesoEarly = new Map(Object.entries({ [PROVIDERS]: early({ error: { type: "internal", message: "Not now." } }, { status }) }));
    expect(await providers()).toEqual(["asked by the console"]);
  });

  it("is taken as it is when it says that nobody is signed in, so the sign-in comes without asking twice", async () => {
    const session = "/platform/v1/auth/session";
    const answer = async (status: number) => {
      window.kaesoEarly = new Map(Object.entries({ [session]: early({ error: { type: "authentication", message: "From before." } }, { status }) }));
      return (await askOrTakeEarly(new Request(`${window.location.origin}${session}`))).status;
    };
    expect(await answer(401)).toBe(401);
    expect(requests("GET", "auth/session")).toHaveLength(0);
    // The gateway away for a moment is another matter.
    expect(await answer(503)).toBe(200);
    expect(requests("GET", "auth/session")).toHaveLength(1);
  });

  it("is taken as it is when it says that a route isn't there, so the page doesn't ask once more than without it", async () => {
    const gone = `/platform/v1/orgs/${ORG}/projects/proj_1/aliases/al_gone`;
    window.kaesoEarly = new Map(Object.entries({ [gone]: early({ error: { type: "not_found", message: "No such alias." } }, { status: 404 }) }));
    const answer = await askOrTakeEarly(new Request(`${window.location.origin}${gone}`));
    expect([answer.status, await answer.json()]).toEqual([404, { error: { type: "not_found", message: "No such alias." } }]);
    expect(requests("GET", "orgs/:org/projects/:project/aliases/:alias")).toHaveLength(0);
  });

  it("is asked for again when it got lost on the way, and a second failure is the console's own", async () => {
    window.kaesoEarly = new Map(Object.entries({ [PROVIDERS]: { since: Date.now(), answer: Promise.reject(new TypeError("Failed to fetch")) } }));
    on("GET", "orgs/:org/providers", apiError(403, "permission_denied", "You can't see these providers."));
    await expect(providers()).rejects.toMatchObject({ type: "permission_denied", message: "You can't see these providers." });
  });

  it("doesn't keep its connection when nobody takes it: refused, too old, or thrown away", async () => {
    const ended = vi.fn();
    const answer = (status: number, since = Date.now()) => ({
      since,
      answer: Promise.resolve(new Response(new ReadableStream({ cancel: ended }), { status })),
    });
    window.kaesoEarly = new Map(Object.entries({ [PROVIDERS]: answer(404) }));
    expect(await providers()).toEqual(["asked by the console"]);
    await waitFor(() => expect(ended).toHaveBeenCalledTimes(1));
    window.kaesoEarly = new Map(Object.entries({ [PROVIDERS]: answer(200, Date.now() - 60_000) }));
    expect(await providers()).toEqual(["asked by the console"]);
    await waitFor(() => expect(ended).toHaveBeenCalledTimes(2));
    window.kaesoEarly = new Map(
      Object.entries({ [PROVIDERS]: answer(200), "/platform/v1/lost": { since: 0, answer: Promise.reject(new TypeError("Failed to fetch")) } }),
    );
    dropEarly();
    await waitFor(() => expect(ended).toHaveBeenCalledTimes(3));
  });

  it("isn't taken any more after half a minute, as when a laptop slept meanwhile", async () => {
    window.kaesoEarly = new Map(Object.entries({ [PROVIDERS]: early({ data: ["early"] }, { since: Date.now() - 30_000 }) }));
    expect(await providers()).toEqual(["asked by the console"]);
  });
});

describe("an answer from before a sign-in", () => {
  it("is nobody's once the session has ended, also one still on its way", async () => {
    let arrive: (answer: Response) => void = () => undefined;
    window.kaesoEarly = new Map(Object.entries({ [PROVIDERS]: { since: Date.now(), answer: new Promise((resolve) => (arrive = resolve)) } }));
    const waiting = providers();
    forgetUserData();
    arrive(Response.json({ data: ["somebody else's"] }));
    expect(await waiting).toEqual(["asked by the console"]);
    expect(window.kaesoEarly).toBeUndefined();
  });

  it("is nobody's once another tab has signed out, which this one learns when it asks who is signed in", async () => {
    window.kaesoEarly = new Map(Object.entries({ [PROVIDERS]: early({ data: ["from before"] }) }));
    on("GET", "auth/session", apiError(401, "authentication", "Sign in to continue."));
    await expect(queryClient.fetchQuery({ ...sessionQuery, staleTime: 0 })).rejects.toMatchObject({ type: "authentication" });
    expect(window.kaesoEarly).toBeUndefined();
    expect(await providers()).toEqual(["asked by the console"]);
  });

  it("isn't shown to somebody else who signs in, and stays for the person who asked", async () => {
    ownNotes("usr_ada");
    window.kaesoEarly = new Map(Object.entries({ [PROVIDERS]: early({ data: ["Ada's"] }) }));
    ownNotes("usr_ada");
    expect(await providers()).toEqual(["Ada's"]);
    window.kaesoEarly = new Map(Object.entries({ [PROVIDERS]: early({ data: ["Ada's"] }) }));
    ownNotes("usr_grace");
    expect(await providers()).toEqual(["asked by the console"]);
  });
});

it("shows an admin who views the console as somebody else no more than that person may see, also of an answer from before", async () => {
  const overviewOf = (project: string) => `/platform/v1/orgs/${ORG}/projects/${project}/overview`;
  const before = overview();
  expect(before.today?.so_far.cost).toBeTruthy();
  const role = {
    org: ORG,
    kind: "role",
    id: "role_1",
    name: "Reader",
    role: { id: "role_1", kind: "custom", name: "Reader" },
    rights: [],
    projects: new Map(),
  } as const;
  const seen = async (...everyProject: string[]) => {
    window.kaesoEarly = new Map(Object.entries({ [overviewOf("proj_1")]: early(before) }));
    setViewAs({ ...role, everyProject });
    return queryClient.fetchQuery({ ...overviewQuery(ORG, "proj_1"), staleTime: 0 });
  };
  try {
    expect((await seen("project.view")).today).toBeNull();
    const { today } = await seen("project.view", "usage.view");
    expect([today?.so_far.requests, today?.so_far.cost]).toEqual([before.today?.so_far.requests, null]);
    expect(requests("GET", "orgs/:org/projects/:project/overview"), "the early answer was taken").toHaveLength(0);
  } finally {
    setViewAs(null);
  }
});

it("shows the console's own message for a project one no longer belongs to, after asking again", async () => {
  const gone = "orgs/:org/projects/:project";
  const refused = () => early({ error: { type: "not_found", message: "From before." } }, { status: 404 });
  window.kaesoEarly = new Map(
    Object.entries({ [`/platform/v1/orgs/${ORG}/projects/proj_gone`]: refused(), [`/platform/v1/orgs/${ORG}/projects/proj_gone/my-rights`]: refused() }),
  );
  on("GET", gone, apiError(404, "not_found", "No such project, or you cannot see it."));
  on("GET", `${gone}/my-rights`, apiError(404, "not_found", "No such project, or you cannot see it."));
  await renderApp(`/orgs/${ORG}/projects/proj_gone/limits`);
  expect(await screen.findByText("No such project, or you cannot see it.")).toBeInTheDocument();
  expect(screen.queryByText("From before.")).not.toBeInTheDocument();
  expect(requests("GET", gone)).toHaveLength(1);
});

it("leads to one's own organization from the address of one that one no longer belongs to", async () => {
  window.kaesoEarly = new Map(
    Object.entries({ "/platform/v1/orgs/org_gone/providers": early({ error: { type: "not_found", message: "From before." } }, { status: 404 }) }),
  );
  on("GET", "orgs/:org/providers", apiError(404, "not_found", "No such organization, or you cannot see it."));
  await renderApp("/orgs/org_gone");
  await waitFor(() => expect(window.location.pathname).toBe(`/orgs/${ORG}`));
  expect(screen.queryByText("From before.")).not.toBeInTheDocument();
});
