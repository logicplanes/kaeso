import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ALL_ORG_RIGHTS, ORG, PROJECT, signedIn, whoAmI, withRights, without } from "~/test/fixtures";
import { stepNames } from "./words";
import { queryClient } from "~/query";
import { atFixtureTime } from "~/test/clock";
import { projectData, projectPath } from "~/test/fixtures/project";
import { part, usageSplit } from "~/test/fixtures/split";
import { apiError, on, requests } from "~/test/network";
import { renderApp } from "~/test/render";

const ORG_SPLIT = "orgs/:org/usage/split";
const PROJECT_SPLIT = "orgs/:org/projects/:project/usage/split";
const PERIOD = "from=2026-10-06&to=2026-10-08";
const MODELS = [
  { key: "anthropic/claude-opus-5-6", name: "Claude Opus 5.6", cost: 20, before: 10, requests: 40 },
  { key: "openai/gpt-6.2-sol", name: "GPT-6.2 Sol", cost: 10, before: 9, requests: 60 },
];
const PROJECTS = usageSplit([
  { key: PROJECT, cost: 30, before: 19, requests: 100, errors: 4, groups: MODELS },
  { key: "proj_gone", cost: 12, before: 12, requests: 50, groups: [{ key: "openai/gpt-6.2-sol", name: "GPT-6.2 Sol", cost: 12, before: 12, requests: 50 }] },
]);
const asked = (path = ORG_SPLIT) => requests("GET", path).map((r) => Object.fromEntries(r.query));
// Another page's code loads on the way, which takes longest while every test runs.
const SLOW = { timeout: 10_000 };
const org = (rest = "", search = "") => renderApp(`/orgs/${ORG}/analytics${rest}?${PERIOD}${search}`);

describe("Analytics", () => {
  atFixtureTime();
  afterEach(() => vi.restoreAllMocks());
  beforeEach(() => {
    vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(900);
    signedIn();
    on("GET", ORG_SPLIT, ({ query }: { query: URLSearchParams }) =>
      query.get("by") === "error_kind"
        ? usageSplit([
            { key: "rate_limited", errors: 3 },
            { key: "timeout", errors: 1 },
          ])
        : PROJECTS,
    );
  });

  it("says the sum, how it changed against the same days weeks earlier, who made it and what a request costs", async () => {
    await org();
    expect(await screen.findByText("$42.00")).toBeInTheDocument();
    expect(screen.getByText(/35% more than/)).toHaveTextContent("35% more than a week earlier");
    expect(screen.getByText(/per request/)).toHaveTextContent("$0.28 per request");
    expect(asked()[0]).toMatchObject({ by: "project", then: "model", top_by: "cost", step: "day", from: "2026-10-06", to: "2026-10-08" });
  });

  it("asks for the install's days, and begins a new one at its midnight in winter and in summer", async () => {
    signedIn({ session: whoAmI({ timezone: "Europe/Berlin" }) });
    for (const [now, day] of [
      ["2026-01-14T23:30:00Z", "2026-01-15"],
      ["2026-07-14T22:30:00Z", "2026-07-15"],
    ] as const) {
      vi.setSystemTime(new Date(now));
      const { unmount } = await renderApp(`/orgs/${ORG}/analytics?period=today`);
      await waitFor(() => expect(asked().at(-1)).toMatchObject({ from: day, to: day, step: "hour", time_zone: "instance" }));
      unmount();
    }
  });

  it("shows the hours of a day in a browser that doesn't know the install's time zone yet", async () => {
    const steps = ["2026-10-14T08:00:00Z", "2026-10-14T09:00:00Z"];
    const day = { step: "hour" as const, time_zone: "America/Not_Yet", from: "2026-10-14", to: "2026-10-14", steps, steps_before: steps };
    on("GET", ORG_SPLIT, usageSplit([{ key: PROJECT, cost: 30, requests: 100 }], day));
    await renderApp(`/orgs/${ORG}/analytics?from=2026-10-14&to=2026-10-14`);
    expect(await screen.findByRole("slider", { name: "Point in time" })).toHaveAttribute("aria-valuemax", "2");
  });

  it("names hours by the install's clocks, also the one that comes twice", async () => {
    const steps = ["2026-10-24T23:00:00Z", "2026-10-25T00:00:00Z", "2026-10-25T01:00:00Z"];
    const day = { step: "hour" as const, time_zone: "Europe/Berlin", from: "2026-10-25", to: "2026-10-25", steps, steps_before: steps };
    on("GET", ORG_SPLIT, usageSplit([{ key: PROJECT, cost: 30, requests: 100 }], day));
    await renderApp(`/orgs/${ORG}/analytics?from=2026-10-25&to=2026-10-25&view=list&at=${steps[2]}`);
    expect(await screen.findByText("25 Oct 2026, 02:00")).toBeInTheDocument();
    expect(stepNames(day, steps).map((s) => s.label)).toEqual(["01:00", "02:00", "02:00"]);
  });

  it.each([
    ["Asia/Kolkata", "2026-10-06T18:30:00Z", "2026-10-06T19:30:00Z"],
    ["Asia/Kathmandu", "2026-10-06T18:15:00Z", "2026-10-06T19:15:00Z"],
  ])("holds an hour that is pressed in %s, where hours begin between those of UTC", async (time_zone, ...steps) => {
    const day = { step: "hour" as const, time_zone, from: "2026-10-07", to: "2026-10-07", steps, steps_before: steps };
    on("GET", ORG_SPLIT, usageSplit([{ key: PROJECT, cost: 30, requests: 100 }], day));
    const { user, router } = await renderApp(`/orgs/${ORG}/analytics?from=2026-10-07&to=2026-10-07&view=list`);
    act(() => screen.getByRole("slider", { name: "Point in time" }).focus());
    await user.keyboard("{Home}{Enter}");
    await waitFor(() => expect(router.state.location.search).toMatchObject({ at: steps[0] }));
    act(() => screen.getByRole("slider", { name: "Point in time" }).blur());
    expect(await screen.findByText("7 Oct 2026, 00:00")).toBeInTheDocument();
  });

  it("says once until when days are those of UTC, only where the period reaches back to them", async () => {
    const since = { time_zone: "Europe/Berlin", time_zone_since: "2026-10-07", time_zone_before: "UTC" };
    on("GET", ORG_SPLIT, { ...PROJECTS, ...since });
    const { unmount } = await org();
    expect(await screen.findByText("Days until 6 Oct 2026 are UTC days")).toBeInTheDocument();
    unmount();
    on("GET", ORG_SPLIT, { ...PROJECTS, ...since, time_zone_before: "America/New_York" });
    const other = await org("/models");
    expect(await screen.findByText("Days until 6 Oct 2026 are days in America/New York")).toBeInTheDocument();
    other.unmount();
    on("GET", ORG_SPLIT, { ...PROJECTS, ...since, time_zone_since: "2026-10-06" });
    await org("/providers");
    await screen.findByText("$42.00");
    expect(screen.queryByText(/^Days until/)).not.toBeInTheDocument();
  });

  it("says that it is too early to compare while nothing of the period is over, not that there was nothing before", async () => {
    const answer = usageSplit([{ key: PROJECT, name: "Checkout assistant" }]);
    on("GET", "orgs/:org/usage/split", { ...answer, compared_until: null, total: { ...answer.total, compared: null, before: null } });
    await renderApp(`/orgs/${ORG}/analytics?period=today`);
    expect(await screen.findByText(/^Too early to compare with/)).toBeInTheDocument();
    expect(screen.queryByText("Nothing before to compare with")).not.toBeInTheDocument();
  });

  it("shows what isn't among the listed ones, on the board and in the list", async () => {
    const other = part({ key: "", cost: 40, requests: 500 });
    on("GET", ORG_SPLIT, usageSplit([{ key: PROJECT, cost: 60 }], { other: { ...other, key: null }, groups_total: 8, total: part({ key: "", cost: 100 }) }));
    const { user } = await org();
    expect(await screen.findByText("7 others")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "View as list" }));
    const row = (await screen.findByText("7 others")).closest("[role=row]");
    expect(row).toHaveTextContent(/\$40\.00\s*40%/);
  });

  it("lists what the head speaks of: the time before, or one step", async () => {
    const { unmount } = await org("", "&view=list&before=true");
    const row = async () => (await screen.findByText("Checkout assistant", { selector: "[role=row] *" })).closest("[role=row]");
    expect(await row()).toHaveTextContent("$19.00");
    unmount();
    await org("", "&view=list&at=2026-10-07");
    expect(await row()).toHaveTextContent("$30.00");
    expect(screen.getByText("7 Oct 2026")).toBeInTheDocument();
  });

  it.each([
    ["by hour today", "period=today", {}, "hour"],
    ["by day where hours aren't known for the split", "period=today", { path: "/provider-keys" }, "day"],
    ["by day under such a filter", `period=today&only=${encodeURIComponent('{"route":"openai_chat:openai_chat:openai"}')}`, {}, "day"],
    ["by day when it is long ago", "from=2026-01-05&to=2026-01-05", {}, "day"],
  ])("asks for one day %s", async (_what, search, { path = "" }: { path?: string }, step) => {
    await renderApp(`/orgs/${ORG}/analytics${path}?${search}`);
    await waitFor(() => expect(asked()[0]).toMatchObject({ step }));
  });

  it("asks for the day as a whole when its hours weren't kept yet", async () => {
    on("GET", ORG_SPLIT, ({ query }: { query: URLSearchParams }) =>
      query.get("step") === "hour" ? usageSplit([], { step: "hour", counted_since: "2026-10-06T00:00:00Z" }) : PROJECTS,
    );
    await renderApp(`/orgs/${ORG}/analytics?from=2026-10-01&to=2026-10-01`);
    expect(await screen.findByText("$42.00")).toBeInTheDocument();
    expect(asked().map((q) => q.step)).toEqual(["hour", "day"]);
  });

  it("says what there was before when nothing is left of it", async () => {
    on("GET", ORG_SPLIT, usageSplit([{ key: PROJECT, cost: 0, before: 50 }]));
    await org("", "&view=list");
    expect(await screen.findByText(/^Nothing now/)).toHaveTextContent("Nothing now; it was $50.00 a week earlier");
  });

  describe("compares in whole sentences", () => {
    const DAY = { step: "hour", from: "2026-10-15", to: "2026-10-15", before_from: "2026-10-08", before_to: "2026-10-08" } as const;
    const early = usageSplit([{ key: PROJECT }], DAY);
    const cases = [
      [
        "more",
        usageSplit([{ key: PROJECT, cost: 20, before: 10 }], DAY),
        "100% more than the same hours a week earlier",
        "100 % mehr als in denselben Stunden eine Woche zuvor",
        "比一周前的同一时段多 100%",
      ],
      [
        "the same",
        usageSplit([{ key: PROJECT, cost: 10, before: 10 }], DAY),
        "As much as the same hours a week earlier",
        "So viel wie in denselben Stunden eine Woche zuvor",
        "与一周前的同一时段相同",
      ],
      [
        "new",
        usageSplit([{ key: PROJECT, cost: 20, before: 0 }], DAY),
        "New; there was nothing in the same hours a week earlier",
        "Neu; in denselben Stunden eine Woche zuvor gab es nichts",
        "新增；一周前的同一时段没有用量",
      ],
      [
        "gone",
        usageSplit([{ key: PROJECT, cost: 0, before: 50 }], DAY),
        "Nothing now; it was $50.00 in the same hours a week earlier",
        "Nichts mehr; in denselben Stunden eine Woche zuvor waren es 50,00 $",
        "现在没有；一周前的同一时段为 $50.00",
      ],
      [
        "too early",
        { ...early, compared_until: null, total: { ...early.total, compared: null, before: null } },
        "Too early to compare with the week before",
        "Zu früh für den Vergleich mit der Vorwoche",
        "现在与上周同期比较还为时过早",
      ],
    ] as const;
    it.each(
      cases.flatMap(([what, answer, ...said]) => (["en", "de", "zh-CN"] as const).map((language, i) => [what, language, answer, said[i] ?? ""] as const)),
    )("%s, in %s", async (_what, language, answer, said) => {
      on("GET", ORG_SPLIT, answer);
      await renderApp(`/orgs/${ORG}/analytics?period=today`, { locale: language });
      await waitFor(() => expect(document.querySelector("[aria-live=polite].basis-240 p")?.textContent.replace(/\u00a0|\u202f/g, " ")).toBe(said));
    });
  });

  it("doesn't call requests that cost nothing nothing, and leads to them", async () => {
    on("GET", ORG_SPLIT, usageSplit([{ key: PROJECT, cost: 0, before: 0, requests: 1200 }]));
    const { user, router } = await org();
    expect(await screen.findByText("No cost in this period")).toBeInTheDocument();
    expect(screen.getByText("1,200 requests came through.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Show requests" }));
    await waitFor(() => expect(router.state.location.search).toMatchObject({ metric: "requests" }));
  });

  it("calls a project deleted only for who sees them all", async () => {
    withRights(ALL_ORG_RIGHTS.filter((r) => r !== "projects.view.all"));
    await org("", "&view=list");
    expect(await screen.findByText(/^Project ….{6}$/)).toBeInTheDocument();
    expect(screen.queryByText("Deleted project")).not.toBeInTheDocument();
  });

  it("leads from a held day to the requests of that day, and from the whole group to all of its requests", async () => {
    const { user, router } = await org("", `&view=list&open=${PROJECT}&at=2026-10-07`);
    expect(await screen.findByRole("link", { name: "All requests" })).toHaveAttribute("href", expect.stringContaining("from=2026-10-07&to=2026-10-07"));
    await user.click(await screen.findByText("Claude Opus 5.6", { selector: "[role=row] *" }));
    await waitFor(() => expect(router.state.location.search).toMatchObject({ from: "2026-10-07", to: "2026-10-07" }), SLOW);
  });

  it("splits an open project by its kinds of failure", async () => {
    await org("", `&metric=errors&open=${PROJECT}&into=error_kind`);
    await waitFor(() => expect(asked()).toContainEqual(expect.objectContaining({ by: "project", then: "error_kind" })));
  });

  it("lists all where the small ones were opened as tiles", async () => {
    await org("", "&view=list&open=small%20ones");
    expect(await screen.findByText("Checkout assistant", { selector: "[role=row] *" })).toBeInTheDocument();
  });

  it("says since when, where the request log is kept for less than the period", async () => {
    on("GET", ORG_SPLIT, usageSplit([{ key: "codex" }], { counted_since: "2026-10-07T00:00:00Z" }));
    await org("/apps");
    expect(await screen.findByText("Since 7 Oct 2026, as far back as the request log goes")).toBeInTheDocument();
  });

  it("shows the time before where only that had anything, and says so where only now has", async () => {
    const gone = usageSplit([{ key: PROJECT, cost: 0, requests: 0, before: 50 }]);
    const was = { ...gone.total.before, requests: 90, cost: "50" } as typeof gone.total.sum;
    on("GET", ORG_SPLIT, { ...gone, total: { ...gone.total, before: was }, groups: gone.groups.map((g) => ({ ...g, before: was })) });
    const { unmount } = await org("", "&before=true");
    expect((await screen.findAllByText("$50.00")).length).toBeGreaterThan(0);
    expect(screen.queryByText("Nothing in this period")).not.toBeInTheDocument();
    unmount();
    queryClient.clear();
    on("GET", ORG_SPLIT, usageSplit([{ key: PROJECT, cost: 20, before: 0 }]));
    await org("", "&before=true");
    expect(await screen.findByText("Nothing in this period")).toBeInTheDocument();
  });

  it("says that nothing was asked where no request could have failed", async () => {
    on("GET", ORG_SPLIT, usageSplit([{ key: PROJECT, cost: 0, requests: 0 }]));
    const { unmount } = await org("", "&metric=errors");
    expect(await screen.findByText("Nothing in this period")).toBeInTheDocument();
    unmount();
    queryClient.clear();
    on("GET", ORG_SPLIT, usageSplit([{ key: PROJECT, requests: 5 }]));
    await org("", "&metric=errors");
    expect(await screen.findByText("Every request was answered.")).toBeInTheDocument();
  });

  it("offers a press only on what leads somewhere", async () => {
    const parts = [
      { key: "openai_chat:openai_chat:openai", cost: 6 },
      { key: "", cost: 4 },
    ];
    on("GET", ORG_SPLIT, usageSplit([{ key: PROJECT, groups: parts }]));
    await org("", `&view=list&open=${PROJECT}&into=route`);
    const [leads, plain] = await waitFor(() => {
      const rows = screen.getAllByRole("row").slice(1);
      expect(rows[0]).toHaveClass("cursor-pointer");
      return rows;
    });
    expect(leads).toHaveTextContent("$6.00");
    expect(plain).toHaveTextContent("$4.00");
    expect(plain).not.toHaveClass("cursor-pointer");
  });

  it("advises a longer period only where a day outside this one had usage", async () => {
    on("GET", ORG_SPLIT, usageSplit([]));
    on("GET", "orgs/:org/usage/span", { first_day: "2026-09-01" });
    const first = await org();
    expect(await screen.findByText("Choose a longer period to see more.")).toBeInTheDocument();
    first.unmount();
    const all = await renderApp(`/orgs/${ORG}/analytics?period=all`);
    expect(await screen.findByText("Nothing in this period")).toBeInTheDocument();
    expect(screen.queryByText(/Choose a longer period/)).not.toBeInTheDocument();
    all.unmount();
    queryClient.clear();
    on("GET", "orgs/:org/usage/span", { first_day: null });
    await org();
    expect(await screen.findByText("Nothing in this period")).toBeInTheDocument();
    expect(screen.queryByText(/Choose a longer period/)).not.toBeInTheDocument();
  });

  describe("steps", () => {
    const search = (router: Awaited<ReturnType<typeof org>>["router"]) => router.state.location.search as Record<string, unknown>;
    const row = () => screen.findByText("Checkout assistant", { selector: "[role=row] *" });

    it("are undone by Back: the list, and a project opened in it", async () => {
      const { user, router } = await org();
      await user.click(await screen.findByRole("button", { name: "View as list" }));
      await user.click(await row());
      await waitFor(() => expect(search(router)).toMatchObject({ view: "list", open: PROJECT }), SLOW);
      act(() => router.history.back());
      await waitFor(() => expect(search(router)).not.toHaveProperty("open"));
      expect(search(router)).toMatchObject({ view: "list" });
      act(() => router.history.back());
      await waitFor(() => expect(search(router)).not.toHaveProperty("view"));
      expect(router.state.location.pathname).toBe(`/orgs/${ORG}/analytics`);
    });

    it("keep what was just opened when the measure changes before the board is drawn again", async () => {
      const { router } = await org("", "&view=list");
      const [opens, requests] = [await row(), screen.getByRole("radio", { name: "Requests" })];
      act(() => {
        fireEvent.click(opens);
        fireEvent.click(requests);
      });
      await waitFor(() => expect(search(router)).toMatchObject({ metric: "requests" }), SLOW);
      expect(search(router)).toMatchObject({ view: "list", open: PROJECT });
    });

    it("are gone once the page's own button undid them, and what was chosen in between stays", async () => {
      const { user, router } = await org("", "&view=list");
      const here = () => (router.history.location.state as { __TSR_index: number }).__TSR_index;
      const start = here();
      for (let i = 0; i < 2; i++) {
        await user.click(await row());
        await waitFor(() => expect(here()).toBe(start + 1), SLOW);
        await user.click(await screen.findByRole("tab", { name: "Members" }));
        await waitFor(() => expect(search(router)).toMatchObject({ into: "member" }));
        await user.click(screen.getByRole("button", { name: "All projects" }));
        await waitFor(() => expect(here()).toBe(start));
        expect(search(router)).not.toHaveProperty("open");
      }
      await user.click(await row());
      await user.click(await screen.findByRole("radio", { name: "Requests" }));
      await waitFor(() => expect(search(router)).toMatchObject({ open: PROJECT, metric: "requests" }));
      await user.click(screen.getByRole("button", { name: "All projects" }));
      await waitFor(() => expect(search(router)).not.toHaveProperty("open"));
      expect(search(router)).toMatchObject({ metric: "requests" });
    });
  });

  it("goes on into the next day while it stays open", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true, now: new Date("2026-10-15T23:58:30Z") });
    await renderApp(`/orgs/${ORG}/analytics?period=7d`);
    await waitFor(() => expect(asked().at(-1)).toMatchObject({ from: "2026-10-09", to: "2026-10-15" }));
    await act(() => vi.advanceTimersByTimeAsync(120_000));
    await waitFor(() => expect(asked().at(-1)).toMatchObject({ from: "2026-10-10", to: "2026-10-16" }));
  });

  it("names a project that is gone as deleted, never as a name of its own", async () => {
    await org("", "&view=list");
    expect(await screen.findByText("Deleted project")).toBeInTheDocument();
    expect(screen.queryByText("proj_gone")).not.toBeInTheDocument();
  });

  it("opens a project in the list, and its row leads to the requests with the same period", async () => {
    const { user, router } = await org("", "&view=list");
    await user.click(await screen.findByText("Checkout assistant", { selector: "[role=row] *" }));
    await waitFor(() => expect(router.state.location.search).toMatchObject({ open: PROJECT, view: "list" }), SLOW);
    expect(await screen.findByText("$30.00")).toBeInTheDocument();
    await user.click(screen.getByText("Claude Opus 5.6", { selector: "[role=row] *" }));
    await waitFor(() => expect(router.state.location.pathname).toBe(projectPath("logs")), SLOW);
    expect(router.state.location.search).toMatchObject({ model: "anthropic/claude-opus-5-6", from: "2026-10-06", to: "2026-10-08" });
  });

  it("has the main kind of failure in its sentence, and the kinds as the first split under More", async () => {
    const { user, router } = await org("", "&metric=errors");
    expect(await screen.findByText("2.7% of 150 requests, mostly rate limits")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "More" }));
    const items = (await screen.findAllByRole("menuitem")).map((x) => x.textContent);
    expect(items).toEqual(["Kinds of failure", "Provider keys", "Routes", "Apps", "Repositories", "Branches", "Tools"]);
    await user.click(screen.getByRole("menuitem", { name: "Kinds of failure" }));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/analytics/failures`));
    await user.click(await screen.findByRole("radio", { name: "Cost" }));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/analytics`));
    expect(router.state.location.search).toMatchObject({ metric: "cost" });
  });

  it("says how much came from the cache and what a request uses where tokens are measured", async () => {
    await org("", "&metric=tokens");
    expect(await screen.findByText("75% from the cache · 45 per request")).toBeInTheDocument();
  });

  it("says that apps reach back 90 days, keeps the sum, and leads to those days", async () => {
    const { user, router } = await renderApp(`/orgs/${ORG}/analytics/apps?from=2026-01-01&to=2026-10-08`);
    expect(await screen.findByText("Apps can be shown for up to 90 days")).toBeInTheDocument();
    expect(screen.getByText("$42.00")).toBeInTheDocument();
    expect(asked()[0]).toMatchObject({ by: "project" });
    await user.click(screen.getByRole("button", { name: "Show the last 90 days" }));
    await waitFor(() => expect(router.state.location.search).toEqual({ period: "90d" }));
    await waitFor(() => expect(asked().at(-1)).toMatchObject({ by: "client", then: "model" }));
  });

  it("asks for response times in the list only, and not for the board", async () => {
    await org("", "&view=list");
    await screen.findByText("$42.00");
    expect(asked().at(-1)).toMatchObject({ times: "true" });
  });

  it("leaves out response times over a longer period and says how far they go back", async () => {
    await renderApp(`/orgs/${ORG}/analytics?from=2026-01-01&to=2026-10-08&view=list`);
    expect(await screen.findByText("Response times go back 90 days.")).toBeInTheDocument();
    expect(asked().at(-1)).not.toHaveProperty("times");
  });

  it("shows no cost and offers none to who may not see it, also where the address asks for it", async () => {
    withRights(ALL_ORG_RIGHTS.filter((r) => r !== "costs.org.view"));
    await org("", "&metric=cost");
    expect(await screen.findByText("150")).toBeInTheDocument();
    expect(screen.queryByRole("radio", { name: "Cost" })).not.toBeInTheDocument();
    expect(asked()[0]).toMatchObject({ top_by: "requests" });
    expect(document.body).not.toHaveTextContent("$");
  });

  it("says when nothing was counted, and offers another try when the usage couldn't load", async () => {
    on("GET", ORG_SPLIT, usageSplit([]));
    await org();
    expect(await screen.findByText("Nothing in this period")).toBeInTheDocument();
  });

  it("loads the usage again after it failed", async () => {
    on("GET", ORG_SPLIT, apiError(500, "internal", "The database is away."));
    const { user } = await org();
    expect(await screen.findByText("The usage couldn't load")).toBeInTheDocument();
    on("GET", ORG_SPLIT, PROJECTS);
    await user.click(screen.getByRole("button", { name: "Try again" }));
    expect(await screen.findByText("$42.00")).toBeInTheDocument();
  });

  it("saves what stands on the board as a spreadsheet", async () => {
    const { user } = await org();
    await screen.findByText("$42.00");
    const files: Blob[] = [];
    vi.spyOn(URL, "createObjectURL").mockImplementation((b) => (files.push(b as Blob), "blob:csv"));
    vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(() => undefined);
    await user.click(screen.getByRole("button", { name: "Export" }));
    await waitFor(() => expect(files).toHaveLength(1));
    expect(await files[0]?.text()).toMatch(/Checkout assistant,proj_[a-z0-9]+,30\.00,/);
  });

  it("names every one in the spreadsheet, also those the board keeps together, and says so when they can't be had", async () => {
    const all = [PROJECT, "proj_b", "proj_c"].map((key, i) => ({ key, cost: 30 - i }));
    on("GET", ORG_SPLIT, ({ query }: { query: URLSearchParams }) =>
      query.get("top") === "500" ? usageSplit(all) : usageSplit(all.slice(0, 1), { other: part({ key: "", cost: 57 }), groups_total: 3 }),
    );
    const { user } = await org();
    await screen.findByText("2 others");
    const files: Blob[] = [];
    vi.spyOn(URL, "createObjectURL").mockImplementation((b) => (files.push(b as Blob), "blob:csv"));
    vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(() => undefined);
    await user.click(screen.getByRole("button", { name: "Export" }));
    await waitFor(() => expect(files).toHaveLength(1));
    const rows = ((await files[0]?.text()) ?? "").trim().split(/\r?\n/);
    expect(rows.slice(1).map((r) => r.split(",")[1])).toEqual([PROJECT, "proj_b", "proj_c"]);
    queryClient.clear();
    on("GET", ORG_SPLIT, apiError(500, "internal", "The database is away."));
    await user.click(screen.getByRole("button", { name: "Export" }));
    expect((await screen.findAllByText("The database is away.")).length).toBeGreaterThan(0);
    expect(files).toHaveLength(1);
  });

  it("names every part of an opened one in the spreadsheet, and how many more there are than one answer holds", async () => {
    const parts = ["a", "b", "c"].map((key, i) => ({ key: `lab/${key}`, name: `Model ${key}`, cost: 9 - i }));
    const beyond = part({ key: "", cost: 3 });
    on("GET", ORG_SPLIT, ({ query }: { query: URLSearchParams }) => {
      const answer = usageSplit([{ key: PROJECT, cost: 30, groups: query.get("then_top") === "500" ? parts : parts.slice(0, 1) }]);
      answer.groups = answer.groups.map((g) => ({ ...g, other: beyond, groups_total: 5 }));
      return answer;
    });
    const { user } = await org("", `&open=${PROJECT}`);
    await screen.findByText("Model a");
    const files: Blob[] = [];
    vi.spyOn(URL, "createObjectURL").mockImplementation((b) => (files.push(b as Blob), "blob:csv"));
    vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(() => undefined);
    await user.click(screen.getByRole("button", { name: "Export" }));
    await waitFor(() => expect(files).toHaveLength(1));
    expect(
      ((await files[0]?.text()) ?? "")
        .trim()
        .split(/\r?\n/)
        .slice(1)
        .map((r) => r.split(",")[0]),
    ).toEqual(["Model a", "Model b", "Model c", "2 others"]);
  });

  it.each([
    ["reliability", "", { metric: "errors" }],
    ["efficiency", "", { metric: "tokens", view: "list" }],
    ["models", "/models", {}],
    ["members", "/members", {}],
    ["provider-keys", "/provider-keys", {}],
    ["breakdown?by=client", "/apps", {}],
  ])("keeps the address %s of before working", async (old, path, search) => {
    const { router } = await renderApp(`/orgs/${ORG}/analytics/${old}${old.includes("?") ? "&" : "?"}period=7d`);
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/analytics${path}`));
    expect(router.state.location.search).toEqual({ period: "7d", ...search });
  });
});

describe("a project's Analytics", () => {
  atFixtureTime();
  beforeEach(() => {
    signedIn();
    projectData();
    on("GET", PROJECT_SPLIT, usageSplit(MODELS));
  });

  it("splits by model, and offers only what the person may see", async () => {
    withRights(ALL_ORG_RIGHTS, { projectRights: without("sources.view", "logs.metadata.view", "tools.view") });
    const { user } = await renderApp(projectPath(`analytics?${PERIOD}`));
    expect(await screen.findByText("$30.00")).toBeInTheDocument();
    expect(asked(PROJECT_SPLIT)[0]).toMatchObject({ by: "model" });
    expect(
      within(screen.getByRole("tablist"))
        .getAllByRole("tab")
        .map((x) => x.textContent),
    ).toEqual(["Models", "Keys", "Members"]);
    await user.click(screen.getByRole("button", { name: "More" }));
    expect((await screen.findAllByRole("menuitem")).map((x) => x.textContent)).toEqual(["Providers", "Provider keys", "Routes"]);
  });
});
