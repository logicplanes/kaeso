import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";
import { queryClient } from "~/query";
import { atFixtureTime } from "~/test/clock";
import { ALL_ORG_RIGHTS, exchangeRates, myMembership, ORG, PROJECT, signedIn, whoAmI, withRights } from "~/test/fixtures";
import { projectData, projectPath } from "~/test/fixtures/project";
import { part, usageSplit } from "~/test/fixtures/split";
import { apiError, on, requests } from "~/test/network";
import { asPhone, onScreen } from "~/test/phone";
import { renderApp } from "~/test/render";
import { askAhead } from "./address";

const SPLIT = "orgs/:org/usage/split";
const PERIOD = "from=2026-10-06&to=2026-10-08";
const MODELS = [
  { key: "anthropic/claude-opus-5-6", name: "Claude Opus 5.6", cost: 20, before: 10, requests: 40 },
  { key: "openai/gpt-6.2-sol", name: "GPT-6.2 Sol", cost: 10, before: 9, requests: 60 },
];
const asked = () => requests("GET", SPLIT).map((r) => Object.fromEntries(r.query));
const open = (search = "", path = "") => renderApp(`/orgs/${ORG}/analytics${path}?${PERIOD}${search}`);
const strip = () => screen.findByRole("slider", { name: "Point in time" });

/** Analytics as people go through it: pressing tiles, tabs, days and filters, on a desktop, in a small window and on a phone. */
describe("going through Analytics", () => {
  atFixtureTime();
  beforeEach(() => {
    vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(900);
    vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(520);
    signedIn();
    projectData();
    on("GET", SPLIT, usageSplit([{ key: PROJECT, cost: 30, before: 19, groups: MODELS }]));
  });

  it("opens a tile, splits it another way, and goes back to all", async () => {
    const { user, router } = await open();
    const search = () => router.state.location.search as Record<string, unknown>;
    await user.click(await screen.findByRole("button", { name: /^Checkout assistant, \$30\.00/ }));
    await waitFor(() => expect(search().open).toBe(PROJECT));
    await user.click(screen.getByRole("tab", { name: "Members" }));
    await waitFor(() => expect(search().into).toBe("member"));
    await user.click(screen.getByRole("tab", { name: "Models" }));
    await waitFor(() => expect(search().into).toBeUndefined());
    await user.click(await screen.findByRole("button", { name: /^Claude Opus 5\.6, \$20\.00/ }));
    await waitFor(() => expect(router.state.location.pathname).toBe(projectPath("logs")));
  });

  it("goes back from an open tile", async () => {
    const { user, router } = await open(`&open=${PROJECT}`);
    await user.click(await screen.findByRole("button", { name: "All projects" }));
    await waitFor(() => expect(router.state.location.search).not.toHaveProperty("open"));
  });

  it("changes the split, the figure and the view, and leads to the tools", async () => {
    const { user, router } = await open("&view=list");
    await user.click(await screen.findByRole("tab", { name: "Models" }));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/analytics/models`));
    await user.click(screen.getByRole("radio", { name: "Tokens" }));
    await waitFor(() => expect(router.state.location.search).toMatchObject({ metric: "tokens" }));
    await user.click(screen.getByRole("button", { name: "View as tiles" }));
    await waitFor(() => expect(router.state.location.search).not.toHaveProperty("view"));
    await user.click(screen.getByRole("button", { name: "More" }));
    await user.click(await screen.findByRole("menuitem", { name: "Tools" }));
    await waitFor(() => expect(router.state.location.pathname).not.toContain("analytics"));
  });

  it("holds a day by a press and lets it go by the next, beside the same day before and back", async () => {
    const { user, router } = await open();
    const slider = await strip();
    fireEvent.click(slider, { clientX: 450 });
    await waitFor(() => expect(router.state.location.search).toMatchObject({ at: "2026-10-07" }));
    expect(screen.getByText("a week earlier $19.00")).toBeInTheDocument();
    fireEvent.click(await strip(), { clientX: 450 });
    await waitFor(() => expect(router.state.location.search).not.toHaveProperty("at"));
    await user.click(screen.getByRole("link", { name: "a week earlier" }));
    await waitFor(() => expect(router.state.location.search).toMatchObject({ before: true }));
    fireEvent.pointerMove(await strip(), { clientX: 450 });
    expect(await screen.findByText("now $30.00")).toBeInTheDocument();
  });

  it("narrows to one model and widens again, and takes another period", async () => {
    on("GET", SPLIT, ({ query }: { query: URLSearchParams }) =>
      usageSplit(query.get("by") === "model" ? [...MODELS, { key: "", cost: 1 }] : [{ key: PROJECT, cost: 30, before: 19, groups: MODELS }]),
    );
    const { user, router } = await open();
    await user.click(await screen.findByRole("button", { name: "Add filter" }));
    await user.click(await screen.findByRole("menuitem", { name: "Models" }));
    // Its values open by themselves once they have loaded.
    expect(await screen.findByRole("group", { name: "Filter: Models" })).toBeInTheDocument();
    await user.click(await screen.findByText("Claude Opus 5.6", { selector: "[role=menu] *, [role=listbox] *, [role=dialog] *" }));
    await waitFor(() => expect(router.state.location.search).toMatchObject({ only: { model: "anthropic/claude-opus-5-6" } }));
    await waitFor(() => expect(asked().at(-1)).toMatchObject({ model: "anthropic/claude-opus-5-6" }));
    await user.click(await screen.findByRole("button", { name: /Remove/ }));
    await waitFor(() => expect(router.state.location.search).not.toHaveProperty("only"));
    await user.click(screen.getByRole("button", { name: /6.*8 Oct/ }));
    await user.click(await screen.findByRole("option", { name: "Last 7 days" }));
    await waitFor(() => expect(router.state.location.search).toMatchObject({ period: "7d" }));
  });

  it("opens the small ones together, and as a list shows all", async () => {
    const small = Array.from({ length: 5 }, (_, i) => ({ key: `proj_small_${i}`, cost: 0.2, before: 0.1, requests: 2, groups: [] }));
    on("GET", SPLIT, usageSplit([{ key: PROJECT, cost: 300, before: 190, groups: MODELS }, ...small]));
    const { user, router } = await open();
    await user.click(await screen.findByRole("button", { name: /5 more/ }));
    await waitFor(() => expect(router.state.location.search).toMatchObject({ open: "small ones" }));
    expect(await screen.findByText("$1.00")).toBeInTheDocument();
    expect(screen.queryByRole("tablist", { name: "Analytics views" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "View as list" }));
    await waitFor(() => expect(router.state.location.search).toEqual(expect.not.objectContaining({ open: "small ones" })));
  });

  it("names every one in a list, and every part of one it opens", async () => {
    const many = Array.from({ length: 40 }, (_, i) => ({ key: `app-${i}`, cost: 40 - i, requests: 1 }));
    on("GET", SPLIT, ({ query }: { query: URLSearchParams }) =>
      usageSplit(query.get("then") ? [{ key: "app-39", cost: 1, requests: 1, groups: MODELS }] : many),
    );
    const { user } = await open("&view=list", "/apps");
    await user.click(await screen.findByRole("gridcell", { name: "app-39" }));
    expect(screen.queryByText(/others?$/)).not.toBeInTheDocument();
    await waitFor(() => expect(asked()).toHaveLength(2));
    expect((await screen.findAllByRole("row")).map((r) => r.firstElementChild?.textContent)).toEqual(["Models", "Claude Opus 5.6", "GPT-6.2 Sol"]);
    expect(asked().map(({ by, then, top, then_top, also }) => ({ by, then, top, then_top, also }))).toEqual([
      { by: "client", top: "500" },
      // What only the request log knows can't be filtered by, so the one that is open is asked for by name.
      { by: "client", then: "model", top: "1", then_top: "500", also: "app-39" },
    ]);
  });

  it("has a tile for one that is open, also where a list led to one too small for the board", async () => {
    const { user } = await open("&open=anthropic%2Fclaude-opus-5-6&view=list", "/models");
    await user.click(await screen.findByRole("button", { name: "View as tiles" }));
    await waitFor(() => expect(asked().at(-1)).toMatchObject({ by: "model", top: "20", also: "anthropic/claude-opus-5-6" }));
  });

  it("asks for nothing anew when a tile opens that the board has", async () => {
    const { user, router } = await open();
    const tile = await screen.findByRole("button", { name: /^Checkout assistant, \$30\.00/ });
    const before = asked().length;
    await user.click(tile);
    await waitFor(() => expect(router.state.location.search).toMatchObject({ open: PROJECT }));
    await screen.findByRole("button", { name: "All projects" });
    expect(asked()).toHaveLength(before);
  });

  it("draws what a tile leaves out as its others, which lead nowhere", async () => {
    const answer = usageSplit([{ key: PROJECT, cost: 100, groups: MODELS }]);
    const rest = { ...part({ key: "", cost: 70, requests: 9 }), key: null };
    on("GET", SPLIT, { ...answer, groups: answer.groups.map((g) => ({ ...g, other: rest, groups_total: 9 })) });
    const { user } = await open(`&open=${PROJECT}`);
    expect(await screen.findByText("Others")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^Others/ })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "View as list" }));
    expect(await screen.findByText("7 others")).toBeInTheDocument();
  });

  it("says since when for all time, and that it is less than before", async () => {
    on("GET", "orgs/:org/usage/span", { first_day: "2026-09-01", last_day: "2026-10-15" });
    const { compared_until: _, ...answer } = usageSplit([{ key: PROJECT, cost: 30, before: 0 }], { before_counted: "none" });
    on("GET", SPLIT, { ...answer, compared_until: null });
    const { unmount } = await renderApp(`/orgs/${ORG}/analytics?period=all`);
    expect(await screen.findByText(/^Since 1 Sep/)).toBeInTheDocument();
    unmount();
    queryClient.clear();
    on("GET", SPLIT, usageSplit([{ key: PROJECT, cost: 10, before: 20 }]));
    await open();
    expect(await screen.findByText(/50% less than/)).toBeInTheDocument();
  });

  it("says that nothing before was counted, also with a day held", async () => {
    on("GET", SPLIT, usageSplit([{ key: PROJECT, cost: 30 }], { before_counted: "none" }));
    const { unmount } = await open();
    expect(await screen.findByText("Nothing before to compare with")).toBeInTheDocument();
    unmount();
    queryClient.clear();
    await open("&at=2026-10-07");
    expect(await screen.findByText("7 Oct 2026")).toBeInTheDocument();
    expect(screen.queryByText(/earlier/)).not.toBeInTheDocument();
  });

  it("names the one day that made the most of a rise", async () => {
    const spike = usageSplit([{ key: PROJECT, cost: 100, before: 20 }], { last_partial: false });
    const days = ["2026-10-02", "2026-10-03", "2026-10-04", "2026-10-05", "2026-10-06", "2026-10-07"];
    const flat = (v: number[]) => ({
      ...spike.total.steps,
      cost: v.map(String),
      requests: v,
      errors: v.map(() => 0),
      input_tokens: v,
      output_tokens: v,
      cache_read_tokens: v,
      cache_write_tokens: v,
    });
    const steps = { steps: flat([5, 5, 5, 75, 5, 5]), steps_before: flat([3, 3, 3, 3, 4, 4]) };
    on("GET", SPLIT, {
      ...spike,
      steps: days,
      steps_before: days,
      total: { ...spike.total, ...steps },
      groups: [...spike.groups, { ...spike.groups[0], key: "proj_support" }].map((g) => ({ ...g, ...steps })),
    });
    await open();
    expect(await screen.findByText(/^5 Oct 2026: \$70\.00 more than usual, most of it Checkout assistant/)).toBeInTheDocument();
  });

  it("says why there is no board of tokens or of a cost nobody knows", async () => {
    const free = usageSplit([{ key: PROJECT, cost: 0, before: 0, requests: 5 }]);
    on("GET", SPLIT, { ...free, total: { ...free.total, unpriced: 5 } });
    const { unmount } = await open();
    expect(await screen.findByText("No price is known for these requests")).toBeInTheDocument();
    unmount();
    queryClient.clear();
    const none = { ...free.total.sum, input_tokens: 0, output_tokens: 0, cache_read_tokens: 0 };
    on("GET", SPLIT, { ...free, total: { ...free.total, sum: none } });
    await renderApp(`/orgs/${ORG}/analytics?from=2026-10-05&to=2026-10-08&metric=tokens`);
    expect(await screen.findByText("No tokens in this period")).toBeInTheDocument();
  });

  it("chooses the figure from a list on a phone, where the tabs stand under the bar", async () => {
    asPhone();
    const { user, router } = await open();
    await user.click(await screen.findByRole("combobox", { name: "Measure" }));
    await user.click(await screen.findByRole("option", { name: "Requests" }));
    await waitFor(() => expect(router.state.location.search).toMatchObject({ metric: "requests" }));
  });

  it("keeps the chosen tab whole in a small window, and its other controls as icons", async () => {
    onScreen({ width: 560 });
    const box = (left: number, width: number) => ({ left, width, right: left + width, top: 0, height: 40, bottom: 40, x: left, y: 0 }) as DOMRect;
    vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
      return this.matches("header") ? box(0, 480) : this.matches(".page-head-actions") ? box(360, 110) : box(120, 100);
    });
    vi.stubGlobal(
      "ResizeObserver",
      class {
        constructor(private tell: (entries: unknown[]) => void) {}
        observe = (part: Element) => void (part.matches("header") && this.tell([]));
        unobserve = () => {};
        disconnect = () => {};
      },
    );
    onTestFinished(() => void vi.unstubAllGlobals());
    const { user } = await open(`&open=${PROJECT}`);
    expect(await screen.findByRole("button", { name: "All projects" })).toHaveTextContent("");
    expect(within(await screen.findByRole("tablist", { name: "Split by" })).getAllByRole("tab")).toHaveLength(1);
    expect(screen.getByRole("button", { name: "Export" })).toHaveTextContent("");
    await user.click(screen.getByRole("button", { name: "More" }));
    expect((await screen.findAllByRole("menuitem")).map((x) => x.textContent)).toContain("Members");
  });

  it("asks for months over years, and for the usual split where one isn't offered", async () => {
    const { unmount } = await renderApp(`/orgs/${ORG}/analytics?from=2024-01-01&to=2026-10-08`);
    await waitFor(() => expect(asked()[0]).toMatchObject({ step: "month" }));
    unmount();
    queryClient.clear();
    signedIn({ session: whoAmI({ request_logs: false }) });
    await open("", "/apps");
    await waitFor(() => expect(asked().at(-1)).toMatchObject({ by: "project", step: "day" }));
  });

  it("keeps the sum of an open tile whose parts the log doesn't reach", async () => {
    on("GET", SPLIT, usageSplit([{ key: PROJECT, cost: 30 }]));
    await renderApp(`/orgs/${ORG}/analytics?from=2026-01-01&to=2026-10-08&open=${PROJECT}&into=client`);
    expect(await screen.findByText("Apps can be shown for up to 90 days")).toBeInTheDocument();
    expect(screen.getByText("$30.00")).toBeInTheDocument();
  });

  it("leads to no requests where no project stands on the way, nor to those of one that is gone", async () => {
    on("GET", SPLIT, usageSplit([{ key: "openai/gpt-6.2-sol", cost: 30, groups: [{ key: "user:usr_grace", cost: 30 }] }]));
    const { unmount } = await open("&open=openai%2Fgpt-6.2-sol&into=member&view=list", "/models");
    await waitFor(() => expect(screen.getAllByRole("row")).toHaveLength(2));
    expect(screen.getAllByRole("row")[1]).not.toHaveClass("cursor-pointer");
    unmount();
    queryClient.clear();
    on("GET", SPLIT, usageSplit([{ key: "proj_gone", cost: 30, groups: MODELS }]));
    await open("&open=proj_gone");
    expect(await screen.findByText("Claude Opus 5.6")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^Claude Opus 5\.6/ })).not.toBeInTheDocument();
  });

  it("says that the right is missing, and offers no tools to who may not see them", async () => {
    withRights(ALL_ORG_RIGHTS.filter((r) => r !== "usage.org.view"));
    const { unmount } = await open();
    expect(await screen.findByText("You can't see this organization's usage")).toBeInTheDocument();
    expect(asked()).toHaveLength(0);
    unmount();
    queryClient.clear();
    withRights(ALL_ORG_RIGHTS.filter((r) => r !== "mcp_servers.view"));
    const { user } = await open();
    await user.click(await screen.findByRole("button", { name: "More" }));
    expect((await screen.findAllByRole("menuitem")).map((x) => x.textContent)).not.toContain("Tools");
  });

  it("asks for nothing ahead for all time while its first day isn't known", async () => {
    on("GET", "orgs/:org/usage/span", apiError(500, "internal", "The database is away."));
    await renderApp(`/orgs/${ORG}/analytics?period=all`);
    expect(await screen.findByRole("heading", { name: "Analytics" })).toBeInTheDocument();
  });

  it("changes a project's period in place", async () => {
    on("GET", "orgs/:org/projects/:project/usage/split", usageSplit(MODELS));
    const { user, router } = await renderApp(`${projectPath("analytics")}?${PERIOD}`);
    await user.click(await screen.findByRole("button", { name: /6.*8 Oct/ }));
    await user.click(await screen.findByRole("option", { name: "Last 7 days" }));
    await waitFor(() => expect(router.state.location.search).toMatchObject({ period: "7d" }));
    expect(await screen.findByText("$30.00")).toBeInTheDocument();
  });

  it("splits an open tile another way while others stand aside, and brings them back with their new fields", async () => {
    // The router draws a page that fell over anew, so only the console tells.
    const errors = vi.spyOn(console, "error").mockImplementation(() => {});
    const crowd = (name: string) => [90, ...Array.from({ length: 9 }, () => 0.2)].map((cost, i) => ({ key: `${name}-${i}`, cost, before: 1 }));
    on("GET", SPLIT, ({ query }: { query: URLSearchParams }) =>
      query.get("then") === "member"
        ? usageSplit([
            { key: PROJECT, cost: 100, groups: [{ key: "user:usr_ada", cost: 100 }] },
            { key: "proj_support", cost: 91.8, groups: [{ key: "user:usr_grace", cost: 91.8 }] },
          ])
        : usageSplit([
            { key: PROJECT, cost: 100, groups: MODELS },
            { key: "proj_support", cost: 91.8, groups: crowd("openai/small") },
          ]),
    );
    const { user, router } = await open();
    expect(await screen.findByText(/^\d more$/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: /^Checkout assistant, / }));
    await user.click(await screen.findByRole("tab", { name: "Members" }));
    await waitFor(() => expect(router.state.location.search).toMatchObject({ into: "member" }));
    await waitFor(() => expect(asked().at(-1)).toMatchObject({ then: "member" }));
    await waitFor(() => expect(screen.queryByText("Claude Opus 5.6")).not.toBeInTheDocument());
    await user.click(screen.getByRole("button", { name: "All projects" }));
    expect(await screen.findByRole("button", { name: /^Support triage, \$91\.80/ })).toBeInTheDocument();
    // The second time both answers are there, so the other tile stays in the page while its fields change.
    await user.click(screen.getByRole("button", { name: /^Checkout assistant, / }));
    await user.click(await screen.findByRole("tab", { name: "Members" }));
    await waitFor(() => expect(screen.queryByText("Claude Opus 5.6")).not.toBeInTheDocument());
    await user.click(screen.getByRole("button", { name: "All projects" }));
    expect(await screen.findByRole("button", { name: /^Support triage, \$91\.80/ })).toBeInTheDocument();
    expect(errors.mock.calls.flat().map(String).join()).not.toContain("TypeError");
  });

  it("shows the whole again where the hour pointed at is of a day that is over", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true, now: new Date("2026-10-15T23:58:30Z") });
    const hours = (day: string, count: number) => Array.from({ length: count }, (_, i) => `${day}T${String(i).padStart(2, "0")}:00:00Z`);
    on("GET", SPLIT, ({ query }: { query: URLSearchParams }) => {
      const day = query.get("from") ?? "";
      const count = day === "2026-10-15" ? 24 : 1;
      const answer = usageSplit([{ key: PROJECT, cost: count, before: 0 }], {
        step: "hour",
        from: day,
        to: day,
        steps: hours(day, count),
        steps_before: hours("2026-10-08", count),
      });
      const each = Array.from({ length: count }, () => 1);
      const steps = {
        requests: each,
        errors: each,
        input_tokens: each,
        output_tokens: each,
        cache_read_tokens: each,
        cache_write_tokens: each,
        cost: each.map(String),
        tool_calls: null,
      };
      return { ...answer, total: { ...answer.total, steps, steps_before: steps }, groups: answer.groups.map((g) => ({ ...g, steps, steps_before: steps })) };
    });
    await renderApp(`/orgs/${ORG}/analytics?period=today`);
    fireEvent.pointerMove(await strip(), { clientX: 890 });
    expect(await screen.findByText(/^15 Oct 2026, 2\d:00$/)).toBeInTheDocument();
    await act(() => vi.advanceTimersByTimeAsync(120_000));
    await waitFor(() => expect(asked().at(-1)).toMatchObject({ from: "2026-10-16" }));
    await waitFor(() => expect(screen.queryByText(/^15 Oct 2026, 2\d:00$/)).not.toBeInTheDocument());
    expect((await screen.findAllByText("$1.00")).length).toBeGreaterThan(0);
  });

  it("says at which day's rate dollars became another currency, also before the first known one", async () => {
    signedIn({ memberships: [myMembership({ org_currency: "EUR" })] });
    on("GET", "me/exchange-rates", exchangeRates());
    const { unmount } = await open("&view=list");
    expect(await screen.findByText(/^In EUR at each day's ECB rate; the latest is of 13 Nov 2026/)).toBeInTheDocument();
    unmount();
    queryClient.clear();
    signedIn({ memberships: [myMembership({ org_currency: "EUR" })] });
    await renderApp(`/orgs/${ORG}/analytics?from=2026-08-01&to=2026-10-08&view=list`);
    expect(await screen.findByText(/^In EUR at each day's ECB rate; before 20 Aug 2026/)).toBeInTheDocument();
  });

  it("takes a project's old addresses to where they are now", async () => {
    on("GET", "orgs/:org/projects/:project/usage/split", usageSplit(MODELS));
    const { router, unmount } = await renderApp(projectPath("analytics/breakdown?by=member"));
    await waitFor(() => expect(router.state.location.pathname).toBe(projectPath("analytics/members")));
    unmount();
    const other = await renderApp(projectPath("analytics/reliability"));
    await waitFor(() => expect(other.router.state.location.pathname).toBe(projectPath("analytics")));
    expect(other.router.state.location.search).toMatchObject({ metric: "errors" });
  });

  it("leaves it to the page to say what couldn't be asked for ahead", async () => {
    vi.spyOn(queryClient, "getQueryData").mockImplementation(() => {
      throw new Error("Not now");
    });
    await expect(askAhead(queryClient, { org: ORG }, "model", {})).resolves.toBeUndefined();
  });

  it("knows no split it doesn't have, in the organization as in a project", async () => {
    const { unmount } = await open("", "/weather");
    expect(await screen.findByText("This page doesn't exist")).toBeInTheDocument();
    unmount();
    await renderApp(projectPath("analytics/weather"));
    expect(await screen.findByText("This page doesn't exist")).toBeInTheDocument();
  });
});
