import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it, onTestFinished, vi } from "vitest";
import { setViewAs } from "~/auth/view-as";
import type { TimelineBucket, UsageRow } from "~/api/generated/types";
import { atFixtureTime } from "~/test/clock";
import { ORG, OTHER_PROJECT, PROJECT, project, signedIn, whoAmI, withRights, without } from "~/test/fixtures";
import { member, usageRow as orgRow } from "~/test/fixtures/org";
import {
  apiKey,
  catalogueModel,
  externalSource,
  limit,
  listed,
  projectData,
  projectMember,
  projectPath,
  serviceAccount,
  usageRow,
} from "~/test/fixtures/project";
import { PROJECT_SERVERS, projectServer } from "~/test/fixtures/mcp";
import { apiError, on, page, requests } from "~/test/network";
import { chosenFigure } from "~/test/charted";
import { asPhone } from "~/test/phone";
import { renderApp } from "~/test/render";

const USAGE = "orgs/:org/projects/:project/usage";
const ORG_USAGE = "orgs/:org/usage";
const PERIOD = "from=2026-10-01&to=2026-10-14";

type Rows = Partial<Record<string, UsageRow[]>>;

function bucket(start: string, overrides: Partial<TimelineBucket> = {}): TimelineBucket {
  return {
    start,
    requests: 40,
    errors: 4,
    input_tokens: 1000,
    output_tokens: 600,
    cache_read_tokens: 500,
    cache_write_tokens: 50,
    reasoning_tokens: 100,
    cost: "2",
    converted_cost: overrides.cost !== undefined ? overrides.cost : "2",
    currency: "USD",
    duration_p50_ms: 900,
    duration_p95_ms: 2400,
    duration_max_ms: 3100,
    ttfb_p50_ms: 300,
    ttfb_p95_ms: 800,
    ...overrides,
  };
}

function usage(path: string, now: Rows, before: Rows = {}, from = "2026-10-01"): void {
  on("GET", path, ({ query }: { query: URLSearchParams }) => {
    const rows = query.get("from") === from ? now : before;
    return { data: rows[query.get("group_by") ?? "day"] ?? [] };
  });
}

const cell = (title: string | RegExp) => screen.getByRole("heading", { name: title }).closest("section") as HTMLElement;
const tab = (name: RegExp) => screen.getByRole("tab", { name });
const view = async (name: string) => fireEvent.click(await screen.findByRole("tab", { name }));

const THIS_PERIOD: Rows = {
  day: [
    usageRow({ key: "2026-10-13", requests: 40, errors: 4, cache_read_tokens: 500, cache_write_tokens: 50, reasoning_tokens: 100, cost: "2", tool_calls: 6 }),
  ],
  model: [
    usageRow({ key: "anthropic/claude-sonnet-4-5", requests: 30, errors: 3, cost: "1.5", tool_calls: 4, cache_read_tokens: 400 }),
    usageRow({ key: "openai/gpt-5.4-mini", requests: 8, errors: 1, cost: "0.5", tool_calls: 2 }),
    usageRow({ key: "anthropic/", requests: 2, errors: 0, cost: null }),
  ],
  key: [usageRow({ key: "key_web", requests: 25 }), usageRow({ key: "playground", requests: 15 })],
};
const BEFORE: Rows = {
  day: [usageRow({ key: "2026-09-20", requests: 20, errors: 1, cost: "1", tool_calls: 2 })],
  model: [usageRow({ key: "anthropic/claude-sonnet-4-5", requests: 15, errors: 1, cost: "0.5" })],
};

describe("the analytics control room", () => {
  it("shows tool calls where the project has MCP servers, at zero too, from the first frame", async () => {
    signedIn();
    projectData({});
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    on("GET", PROJECT_SERVERS, { data: [projectServer()] });
    on("GET", USAGE, () => new Promise(() => {}));
    on("GET", `${USAGE}/timeline`, () => new Promise(() => {}));
    await renderApp(projectPath(`analytics?${PERIOD}`));
    // The numbers never come, so the tab is decided by the servers alone, before them.
    expect(within(screen.getByRole("tablist", { name: "Metric to chart" })).getAllByRole("tab")).toHaveLength(5);
    expect(tab(/^Tool calls/)).toBeInTheDocument();
  });

  it("goes on with the clock, keeping the chart it has until the next minute's hours are in", async () => {
    vi.useFakeTimers({ toFake: ["Date", "setInterval", "clearInterval"] });
    vi.setSystemTime(new Date("2026-10-14T10:20:30Z"));
    onTestFinished(() => void vi.useRealTimers());
    signedIn();
    projectData({});
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    on("GET", PROJECT_SERVERS, { data: [] });
    usage(USAGE, { day: [usageRow({ key: "2026-10-13", requests: 40 })] });
    const ends: string[] = [];
    on("GET", `${USAGE}/timeline`, ({ query }: { query: URLSearchParams }) => {
      const to = query.get("to") ?? "";
      if (query.get("from") === "2026-10-13T00:00:00.000Z" && !query.has("group_by")) ends.push(to);
      return to > "2026-10-14T10:22" ? new Promise(() => {}) : { data: [bucket("2026-10-14T09:00:00Z")] };
    });
    await renderApp(projectPath("analytics?from=2026-10-13&to=2026-10-14"));
    const chart = await screen.findByRole("group", { name: /^Requests/ });
    await waitFor(() => expect(ends).toEqual(["2026-10-14T10:21:00.000Z"]));
    await act(() => vi.advanceTimersByTimeAsync(61_000));
    await waitFor(() => expect(ends).toEqual(["2026-10-14T10:21:00.000Z", "2026-10-14T10:22:00.000Z"]));
    expect(chart).toBeInTheDocument();
  });

  it("leaves tool calls out of a project without MCP servers or calls, instead of a lasting zero", async () => {
    signedIn();
    projectData({});
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    on("GET", PROJECT_SERVERS, { data: [] });
    usage(USAGE, { day: [usageRow({ key: "2026-10-13", requests: 40 })] });
    on("GET", `${USAGE}/timeline`, { data: [] });
    await renderApp(projectPath(`analytics?${PERIOD}`));
    await waitFor(() => expect(chosenFigure()).toHaveTextContent(/^Requests40/));
    expect(within(screen.getByRole("tablist", { name: "Metric to chart" })).getAllByRole("tab")).toHaveLength(4);
    expect(screen.queryByRole("tab", { name: /^Tool calls/ })).not.toBeInTheDocument();
  });

  it("keeps the line of the chart's note while its numbers load, so the chart doesn't drop when the note arrives", async () => {
    signedIn();
    projectData({});
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    on("GET", USAGE, () => new Promise(() => {}));
    on("GET", `${USAGE}/timeline`, () => new Promise(() => {}));
    await renderApp(projectPath(`analytics?${PERIOD}`));
    const chart = cell("Per day, UTC");
    const placeholder = chart.querySelector("span[aria-hidden].inline-block");
    expect(placeholder).toBeInTheDocument();
    // Two lines' room on a phone, loading as loaded, so a note that wraps there doesn't push the chart down.
    expect(placeholder?.parentElement).toHaveClass("line-clamp-2", "min-h-36");
    // The legend's words don't wait for the numbers, so its line is there from the start.
    expect(
      within(chart)
        .getAllByRole("listitem")
        .map((i) => i.textContent),
    ).toEqual(["Previous 14 days"]);
  });

  it("keeps the line of the note and the place of View as table when the period and the one before had no requests", async () => {
    signedIn();
    projectData({});
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage(USAGE, {});
    on("GET", `${USAGE}/timeline`, { data: [] });
    await renderApp(projectPath(`analytics?${PERIOD}`));
    const chart = cell("Per day, UTC");
    await waitFor(() => expect(chart).toHaveTextContent("No requests in this period"));
    expect(within(chart).queryByText("This period", { selector: "li > span" })).toBeNull();
    expect(chart.querySelector(".line-clamp-2")?.textContent).toBe("\u00a0");
    // Beside the chart's title, so nothing under it moves; it has nothing to show yet.
    expect(within(chart).getByRole("button", { name: "View as table" })).toBeDisabled();
  });

  it("names no earlier period on one without a comparison, in a line that stays as high", async () => {
    signedIn();
    projectData({});
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage(USAGE, {});
    on("GET", `${USAGE}/timeline`, { data: [] });
    await renderApp(projectPath("analytics?period=all"));
    const chart = (await screen.findByText(/^Per /)).closest("section") as HTMLElement;
    await waitFor(() => expect(chart).toHaveTextContent("No requests in this period"));
    expect(within(chart).queryByText(/^vs\. /, { selector: "li > span" })).toBeNull();
    expect(within(chart).getByRole("button", { name: "View as table" }).parentElement).toHaveClass("h-24");
  });

  it("leads with the totals and their change, charts the chosen one by the day and ranks what drives it", async () => {
    signedIn();
    projectData({ models: [catalogueModel()], keys: [apiKey()] });
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage(USAGE, THIS_PERIOD, BEFORE);
    on("GET", `${USAGE}/timeline`, { data: [bucket("2026-10-13T09:00:00Z")] });
    const { user, router } = await renderApp(projectPath(`analytics?${PERIOD}`));

    expect(await screen.findByRole("heading", { name: "Per day, UTC" })).toBeInTheDocument();
    await waitFor(() => expect(chosenFigure()).toHaveTextContent(/^Requests40/));
    expect(requests("GET", `${USAGE}/timeline`).map((r) => r.query.get("step"))).toEqual(expect.arrayContaining(["hour"]));
    const chart = cell("Per day, UTC");
    expect(chart).toHaveTextContent("3 per day on average; highest 40, 13 Oct");
    expect(within(chart).getByText("3 per day on average; highest 40, 13 Oct")).toHaveClass("line-clamp-2", "min-h-36");
    expect(
      within(chart)
        .getAllByRole("listitem")
        .map((i) => i.textContent),
    ).toEqual(["Previous 14 days"]);
    expect(chart).not.toHaveTextContent("Failed requests");

    const keys = within(cell("Keys by requests")).getByRole("list");
    await waitFor(() =>
      expect(
        within(keys)
          .getAllByRole("button")
          .map((b) => b.textContent),
      ).toEqual([expect.stringContaining("checkout-web"), expect.stringContaining("Playground")]),
    );
    const models = within(cell("Models by requests")).getAllByRole("button");
    expect(models[0]).toHaveTextContent(/Claude Sonnet 4\.5.*75%30$/);
    expect(models[1]).toHaveTextContent(/gpt-5\.4-mini.*20%New8$/);
    expect(models[2]).toHaveTextContent("No model");
    expect(within(cell("Models by requests")).getByRole("link", { name: "Show all 3" })).toHaveAttribute(
      "href",
      projectPath("analytics/models?from=2026-10-01&to=2026-10-14"),
    );

    await user.click(tab(/^Tokens/));
    expect(await screen.findByRole("figure", { name: "Tokens" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Models by tokens" })).toBeInTheDocument();

    await user.click(tab(/^Cost(?! and)/));
    expect(await screen.findByRole("heading", { name: "Models by cost" })).toBeInTheDocument();
    expect(cell("Models by cost")).toHaveTextContent(/Claude Sonnet 4\.5.*75%.*\$1\.50/);
    expect(chosenFigure()).toHaveTextContent(/^Cost.*\$2\.00$/);

    await user.click(tab(/^Error rate/));
    expect(await screen.findByRole("figure", { name: "Error rate" })).toBeInTheDocument();
    expect(cell("Per day, UTC")).toHaveTextContent("Highest: 10%, 13 Oct");
    expect(cell("Models by failed requests")).toHaveTextContent(/Claude Sonnet 4\.5.*10%3gpt/);

    await user.click(tab(/^Tool calls/));
    expect(await screen.findByRole("heading", { name: "Models by tool calls" })).toBeInTheDocument();

    await user.click(within(cell("Models by tool calls")).getByRole("button", { name: /gpt-5\.4-mini/ }));
    await waitFor(() => expect(router.state.location.pathname).toBe(projectPath("logs")));
    expect(router.state.location.searchStr).toBe("?model=gpt-5.4-mini&provider=openai&from=2026-10-01&to=2026-10-14&utc=true");
  });

  it("holds Analytics' figures against the period before as the overview does, with the requests that failed", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage(
      USAGE,
      { day: [usageRow({ key: "2026-10-14", requests: 400, errors: 20, cost: "3" })] },
      { day: [usageRow({ key: "2026-09-20", requests: 200, errors: 20, cost: "2" })] },
    );
    await renderApp(projectPath(`analytics?${PERIOD}`));
    // The period is over, so its last day counts.
    await waitFor(() => expect(tab(/^Requests/)).toHaveTextContent(/^Requests400↑100%$/));
    expect(tab(/^Requests/)).toHaveAccessibleDescription("↑100%: 1 Oct to 14 Oct against 17 Sep to 30 Sep");
    expect(tab(/^Cost(?! and)/)).toHaveTextContent(/^Cost\$3\.00↑50%$/);
    expect(tab(/^Error rate/)).toHaveTextContent(/^Error rate20 failed5%↓5 pt better$/);
    expect(screen.getByText("Previous 14 days", { selector: "li > span" })).toBeInTheDocument();
  });

  describe("in a period up to today, which still runs", () => {
    atFixtureTime();

    // Today is a tenth of the period and stays out of every change: 1,100 on the whole days against 1,000, up by 10%.
    const RUNNING = "from=2026-10-02&to=2026-10-15";
    const row = (key: string, requests: number, errors: number, overrides: Partial<UsageRow> = {}) => usageRow({ key, requests, errors, ...overrides });
    const answers = (by: string, keys: [string, string]) =>
      on("GET", USAGE, ({ query }: { query: URLSearchParams }) => {
        const [from, to, group] = ["from", "to", "group_by"].map((name) => query.get(name));
        const today = from === to;
        const now = from === "2026-10-02";
        if (group === "day")
          return { data: now ? [row("2026-10-05", 1_100, 33), row("2026-10-15", 200, 100)] : [row("2026-09-20", 1_000, 20), row("2026-10-01", 500, 0)] };
        if (group !== by) return { data: [] };
        if (today) return { data: [row(keys[0], 200, 100)] };
        // The days before end a day earlier too.
        if (now) return { data: [row(keys[0], 1_300, 133)] };
        return { data: to === "2026-09-30" ? [row(keys[0], 1_000, 20)] : [row(keys[0], 1_500, 20)] };
      });
    const asked = (by: string) =>
      requests("GET", USAGE)
        .filter((r) => r.query.get("group_by") === by)
        .map((r) => `${r.query.get("from")} ${r.query.get("to")}`)
        .sort();

    it("gives a row the change of the figure above it, and asks for no more than today and the days before", async () => {
      signedIn();
      projectData();
      on("GET", "orgs/:org/projects/:project/logs", listed([]));
      answers("source", ["gateway", "gateway"]);
      const { user } = await renderApp(projectPath(`analytics/breakdown?${RUNNING}&by=source`));
      await waitFor(() => expect(tab(/^Requests/)).toHaveTextContent(/^Requests1,300↑10%$/));
      await waitFor(() => expect(cell("Requests by source")).toHaveTextContent(/100%↑10%1,300$/));
      expect(asked("source")).toEqual(["2026-09-18 2026-09-30", "2026-10-02 2026-10-15", "2026-10-15 2026-10-15"]);
      // A rate's change is in points, beside the row as beside the figure: 3% of 1,100 after 2% of 1,000.
      await user.click(tab(/^Error rate/));
      expect(tab(/^Error rate/)).toHaveTextContent(/10\.2%↑1 pt worse$/);
      expect(cell("Failed requests by source")).toHaveTextContent(/10\.2%↑1 pt worse133$/);
    });

    it("counts whole days in the rankings, in what changed the most and in the table too", async () => {
      signedIn();
      projectData({ models: [catalogueModel()] });
      on("GET", "orgs/:org/projects/:project/logs", listed([]));
      answers("model", ["openai/gpt-5.4-mini", ""]);
      await renderApp(projectPath(`analytics/models?${RUNNING}`));
      await waitFor(() => expect(cell("Changed the most")).toHaveTextContent(/gpt-5\.4-mini.*↑10%\+100$/));
      expect(within(screen.getByRole("grid", { name: "Models in the period" })).getAllByRole("row")[1]).toHaveTextContent(/gpt-5\.4-mini.*1,300↑10%100%/);
      await view("Overview");
      await waitFor(() => expect(cell("Models by requests")).toHaveTextContent(/gpt-5\.4-mini.*100%↑10%1,300$/));
    });
  });

  describe("when another period is chosen", () => {
    atFixtureTime();

    // 14 days with 300 requests, then 30 days with 900, whose every answer waits until it is let through.
    function slowMonth() {
      let answer = () => {};
      const answered = new Promise<void>((resolve) => (answer = resolve));
      const key: Record<string, string> = {
        day: "2026-10-14",
        model: "openai/gpt-5.4-mini",
        member: "user:usr_ada",
        route: "openai_chat:openai_chat:openai",
        key: "key_web",
      };
      on("GET", USAGE, async ({ query }: { query: URLSearchParams }) => {
        const [from = "", by = "day"] = [query.get("from") ?? "", query.get("group_by") ?? "day"];
        const month = from === "2026-09-16" || from === "2026-08-17";
        if (month) await answered;
        const requests = { "2026-10-02": 300, "2026-09-18": 200, "2026-09-16": 900, "2026-08-17": 600 }[from];
        return { data: requests ? [usageRow({ key: by === "day" && requests < 700 && requests !== 300 ? from : (key[by] ?? ""), requests })] : [] };
      });
      return { answer: () => act(answer) };
    }

    it.each([
      ["Overview", "analytics", "Models by requests"],
      ["Models", "analytics/models", "Share of requests"],
      ["Members, which no other tab reads", "analytics/members", "Share of requests"],
      ["a breakdown", "analytics/breakdown", "Requests by route"],
    ])("changes %s as a whole, and never shows the old figures as the new period's", async (_name, path, list) => {
      signedIn();
      projectData({ models: [catalogueModel()] });
      on("GET", "orgs/:org/projects/:project/logs", listed([]));
      on("GET", `${USAGE}/timeline`, { data: [] });
      const { answer } = slowMonth();
      const { user } = await renderApp(projectPath(`${path}?from=2026-10-02&to=2026-10-15${path.endsWith("breakdown") ? "&by=route" : ""}`));
      const rows = () => within(screen.getByRole("list", { name: list }));
      await waitFor(() => expect(rows().getAllByRole("listitem")[0]).toHaveTextContent(/300$/));

      await user.click(screen.getByRole("button", { description: "Period" }));
      await user.click(within(await screen.findByRole("dialog", { name: "Choose a date range" })).getByRole("option", { name: "Last 30 days" }));
      // The choice shows at once, over the page of the 14 days, which steps back.
      expect(screen.getByRole("button", { description: "Period" })).toHaveTextContent("Last 30 days");
      // Then placeholders: neither the old rows nor a figure of nothing stand for the new period.
      await waitFor(() => expect(screen.getByRole("list", { name: list })).toHaveAttribute("aria-busy", "true"));
      const main = screen.getByRole("main");
      expect(main).not.toHaveTextContent(/\b300\b/);
      expect(main).not.toHaveTextContent("on average");
      expect(main).not.toHaveTextContent("No requests in this period");
      expect(main.querySelector("path[data-partial], [data-latest]")).toBeNull();
      answer();
      await waitFor(() => expect(rows().getAllByRole("listitem")[0]).toHaveTextContent(/900$/));
      expect(main).not.toHaveTextContent(/\b300\b/);
    });

    it("goes straight to the next period when its answer is quick, without placeholders between", async () => {
      signedIn();
      projectData({ models: [catalogueModel()] });
      on("GET", "orgs/:org/projects/:project/logs", listed([]));
      on("GET", `${USAGE}/timeline`, { data: [] });
      const { answer } = slowMonth();
      const { user } = await renderApp(projectPath("analytics/models?from=2026-10-02&to=2026-10-15"));
      const row = () => screen.getByRole("list", { name: "Share of requests" });
      await waitFor(() => expect(row()).toHaveTextContent(/300$/));
      answer();
      let bare = false;
      const watch = new MutationObserver(() => (bare ||= screen.queryByRole("list", { name: "Share of requests" })?.getAttribute("aria-busy") === "true"));
      watch.observe(screen.getByRole("main"), { childList: true, subtree: true, attributes: true });
      await user.click(screen.getByRole("button", { description: "Period" }));
      await user.click(within(await screen.findByRole("dialog", { name: "Choose a date range" })).getByRole("option", { name: "Last 30 days" }));
      await waitFor(() => expect(row()).toHaveTextContent(/900$/));
      watch.disconnect();
      expect(bare).toBe(false);
    });
  });

  it("draws no value for a rate on a day without requests, instead of a fall to zero", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage(USAGE, { day: [usageRow({ key: "2026-10-12", requests: 40, errors: 4, input_tokens: 500, cache_read_tokens: 500, cache_write_tokens: 0 })] });
    const { user } = await renderApp(projectPath(`analytics?${PERIOD}&metric=errors`));
    const days = async (title: string) => {
      const chart = await waitFor(() => cell(title));
      await user.click(await within(chart).findByRole("button", { name: "View as table" }));
      return (await within(chart).findAllByRole("row")).slice(-3).map((r) => within(r).getAllByRole("cell").at(-1)?.textContent);
    };
    await waitFor(() => expect(chosenFigure()).toHaveTextContent(/^Error rate/));
    await waitFor(() => expect(within(cell("Per day, UTC")).getByRole("button", { name: "View as table" })).toBeEnabled());
    expect(await days("Per day, UTC")).toEqual(["10%", "–", "–"]);
    await view("Cost and efficiency");
    expect(await days("Cache hit")).toEqual(["50%", "–", "–"]);
  });

  it("holds nothing against days in which the project had only begun, in the rows as in the figures", async () => {
    signedIn();
    projectData({ models: [catalogueModel()] });
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    on("GET", `${USAGE}/span`, { first_day: "2026-09-20", last_day: "2026-10-14" });
    usage(USAGE, { model: [usageRow({ key: "openai/gpt-5.4-mini", requests: 400 })] }, { model: [usageRow({ key: "openai/gpt-5.4-mini", requests: 200 })] });
    await renderApp(projectPath(`analytics/models?${PERIOD}`));
    await waitFor(() => expect(cell("Changed the most")).toHaveTextContent("Too new to compare"));
    expect(within(screen.getByRole("grid", { name: "Models in the period" })).getAllByRole("row")[1]).toHaveTextContent(/400—100%/);
  });

  it("gives the figures of Reliability and Cost their change, what they come to per request, and the line of the days before", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage(
      USAGE,
      { day: [usageRow({ key: "2026-10-13", requests: 400, errors: 20, cost: "3", converted_cost: "3" })] },
      { day: [usageRow({ key: "2026-09-29", requests: 200, errors: 20, cost: "2", converted_cost: "2" })] },
    );
    on("GET", `${USAGE}/timeline`, { data: [] });
    const { user } = await renderApp(projectPath(`analytics/reliability?${PERIOD}`));
    const drawn = async (title: string) => {
      const chart = cell(title);
      await user.click(within(chart).getByRole("button", { name: "View as table" }));
      const rows = await within(chart).findAllByRole("row");
      return rows.map((r) => r.textContent).filter((r) => /This period|13 Oct/.test(r ?? ""));
    };
    await waitFor(() => expect(cell("Failed requests")).toHaveTextContent(/^Failed requests20↓5 pt better5% of requestsPer day, UTCPrevious 14 days/));
    expect(await drawn("Failed requests")).toEqual(["TimeThis periodPrevious 14 days", "13 Oct2020"]);
    await view("Cost and efficiency");
    await waitFor(() => expect(cell("Cost")).toHaveTextContent(/^Cost\$3\.00↑50%\$0\.0075 per requestPer day, UTCPrevious 14 days/));
    expect(await drawn("Cost")).toEqual(["TimeThis periodPrevious 14 days", "13 Oct$3.00$2.00"]);
  });

  it("keeps a list only the room of its rows, also while another period loads, and draws no plates behind nearly equal hours", async () => {
    signedIn();
    projectData({ keys: [apiKey()] });
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    let wait = false;
    on("GET", USAGE, ({ query }: { query: URLSearchParams }) =>
      wait
        ? new Promise(() => {})
        : { data: query.get("group_by") === "key" ? [usageRow({ key: "key_web", requests: 25 }), usageRow({ key: "playground", requests: 15 })] : [] },
    );
    on("GET", `${USAGE}/timeline`, { data: [bucket("2026-10-13T09:00:00Z"), bucket("2026-10-12T09:00:00Z")] });
    const { router } = await renderApp(projectPath(`analytics/keys?${PERIOD}`));
    const list = () => screen.getByRole("list", { name: "Share of requests" });
    await waitFor(() => expect(within(list()).getAllByRole("button")).toHaveLength(2));
    // Two rows and the room of a third, where there was the room of five.
    expect(list().nextElementSibling?.children).toHaveLength(1);
    wait = true;
    await router.navigate({ href: projectPath("analytics/keys?from=2026-09-01&to=2026-09-10") });
    await waitFor(() => expect(list()).toHaveAttribute("aria-busy", "true"));
    expect(list().children).toHaveLength(3);
    wait = false;
    await router.navigate({ href: projectPath(`analytics/reliability?${PERIOD}`) });
    const slowest = await screen.findByRole("list", { name: "Slowest hours, 95th percentile" });
    await waitFor(() => expect(within(slowest).getAllByRole("button")).toHaveLength(2));
    expect(slowest.querySelector(".rank-share")).toBeNull();
  });

  it("says in Analytics too that a project is too new to compare", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    on("GET", `${USAGE}/span`, { first_day: "2026-09-20", last_day: "2026-10-14" });
    usage(USAGE, { day: [usageRow({ key: "2026-10-14", requests: 400 })] }, { day: [usageRow({ key: "2026-09-20", requests: 200 })] });
    await renderApp(projectPath(`analytics?${PERIOD}`));
    await waitFor(() => expect(tab(/^Requests/)).toHaveAccessibleDescription("Too new to compare"));
    expect(tab(/^Requests/)).toHaveTextContent(/^Requests400$/);
  });

  it.each([
    ["en", "Models by requests", "Show all 3"],
    ["de", "Modelle nach Anfragen", "Alle 3 anzeigen"],
    ["zh-CN", "按请求排列的模型", "显示全部 3 项"],
  ] as const)("writes how many there are as one sentence in %s, with room for one more figure around it, not in it", async (locale, title, sentence) => {
    signedIn({ session: whoAmI({ locale }) });
    projectData();
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage(USAGE, THIS_PERIOD);
    await renderApp(projectPath(`analytics?${PERIOD}`), { locale });
    const link = await waitFor(() => within(cell(title)).getByRole("link", { name: sentence }));
    // The room for a second figure is kept by a hidden sentence behind this one; in the sentence it stood between the words.
    const words = link.querySelector("[aria-hidden]")?.previousElementSibling;
    expect(words?.textContent).toBe(sentence);
    expect(words?.children).toHaveLength(0);
  });

  it("names a model by the project's name for it, else by KPMR's, else by its id", async () => {
    signedIn();
    projectData({ models: [catalogueModel()], keys: [apiKey()] });
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage(USAGE, {
      ...THIS_PERIOD,
      model: [
        usageRow({ key: "google/gemini-4-carbon-high", name: "Gemini 4 Carbon (high)", requests: 30 }),
        usageRow({ key: "anthropic/claude-sonnet-4-5", name: "Sonnet as KPMR says", requests: 20 }),
        usageRow({ key: "acme/house-model", requests: 10 }),
        usageRow({ key: "/gpt-oss-20b", name: "GPT OSS 20B", requests: 5 }),
      ],
    });
    on("GET", `${USAGE}/timeline`, { data: [bucket("2026-10-13T09:00:00Z")] });
    await renderApp(projectPath(`analytics?${PERIOD}`));

    await waitFor(() => expect(within(cell("Models by requests")).getAllByRole("button")).toHaveLength(4));
    const [carbon, sonnet, house, oss] = within(cell("Models by requests")).getAllByRole("button");
    expect(carbon).toHaveTextContent(/Gemini 4 Carbon \(high\)gemini-4-carbon-high/);
    expect(sonnet).toHaveTextContent(/Claude Sonnet 4\.5claude-sonnet-4-5/);
    expect(sonnet).not.toHaveTextContent("Sonnet as KPMR says");
    expect(house).toHaveTextContent(/^house-model/);
    expect(oss).toHaveTextContent(/GPT OSS 20Bgpt-oss-20b/);
    expect(oss?.querySelector("[role=img]")).toBeNull();

    await view("Models");
    await waitFor(() => {
      const table = screen.getByLabelText("Models in the period", { selector: "[role=grid], [role=table]" });
      expect(within(table).getByText("Gemini 4 Carbon (high)")).toBeInTheDocument();
      expect(within(table).getByText("gemini-4-carbon-high")).toBeInTheDocument();
      expect(within(table).getByText("GPT OSS 20B").closest("[role=row]")?.querySelector("[role=img]")).toBeNull();
    });
  });

  it("shows the chart's numbers as a table from the line over it, and keeps that when another figure is chosen", async () => {
    signedIn();
    projectData({ models: [catalogueModel()], keys: [apiKey()] });
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage(USAGE, THIS_PERIOD, BEFORE);
    on("GET", `${USAGE}/timeline`, { data: [bucket("2026-10-13T09:00:00Z")] });
    const { user } = await renderApp(projectPath(`analytics?${PERIOD}`));
    await waitFor(() => expect(chosenFigure()).toHaveTextContent(/^Requests40/));
    await user.click(screen.getByRole("button", { name: "View as table" }));
    expect(within(screen.getByRole("figure", { name: "Requests" })).getByRole("cell", { name: "13 Oct" })).toBeInTheDocument();
    await user.click(tab(/^Tokens/));
    expect(within(await screen.findByRole("figure", { name: "Tokens" })).getByRole("cell", { name: "13 Oct" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "View as chart" }));
    expect(screen.getByRole("group", { name: "Tokens" })).toBeInTheDocument();
  });

  it("on a phone, leads from the figures straight to the rankings, whose own titles say what they rank", async () => {
    asPhone();
    signedIn();
    projectData({ models: [catalogueModel()], keys: [apiKey()] });
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage(USAGE, THIS_PERIOD, BEFORE);
    on("GET", `${USAGE}/timeline`, { data: [bucket("2026-10-13T09:00:00Z")] });
    await renderApp(projectPath(`analytics?${PERIOD}`));
    expect(await screen.findByRole("heading", { name: "Models by requests", level: 2 })).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "Top usage" })).toBeNull();
    expect(screen.getByText("Previous 14 days", { selector: "li > span" })).toBeInTheDocument();
  });

  it("counts the requests the spend leaves out because no price covers them", async () => {
    signedIn();
    projectData({ models: [catalogueModel()], keys: [apiKey()] });
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage(USAGE, { ...THIS_PERIOD, day: [usageRow({ key: "2026-10-13", requests: 40, cost: "2", unpriced: 3 })] }, BEFORE);
    on("GET", `${USAGE}/timeline`, () => ({ data: [bucket("2026-10-13T09:00:00Z")] }));
    await renderApp(projectPath(`analytics?${PERIOD}`));

    fireEvent.click(await screen.findByRole("tab", { name: /^Cost(?! and)/ }));
    await waitFor(() => expect(chosenFigure()).toHaveTextContent(/3 without a price.*\$2\.00/));
    await view("Cost and efficiency");
    expect(await waitFor(() => cell("Cost by model"))).toHaveTextContent("3 requests without a price aren't included.");
  });

  it("names a source among the keys and opens what it reported", async () => {
    signedIn();
    projectData({ keys: [apiKey()], sources: [externalSource()] });
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage(USAGE, {
      ...THIS_PERIOD,
      key: [
        usageRow({ key: "source:src_claude", requests: 25 }),
        usageRow({ key: "playground", requests: 15 }),
        usageRow({ key: "source:src_gone", requests: 5 }),
      ],
    });
    const { user, router } = await renderApp(projectPath(`analytics?${PERIOD}&metric=tokens`));
    const keys = within(cell("Keys by tokens")).getByRole("list");
    expect(await within(keys).findByRole("button", { name: /A source/ })).toBeInTheDocument();
    await user.click(await within(keys).findByRole("button", { name: /Claude Code, Ada's laptop \(source\)/ }));
    await waitFor(() => expect(router.state.location.searchStr).toBe("?source_id=src_claude&from=2026-10-01&to=2026-10-14&utc=true"));
    await router.navigate({ href: projectPath(`analytics?${PERIOD}`) });
    await user.click(await screen.findByRole("tab", { name: "Keys" }));
    expect(await screen.findByRole("heading", { name: "Share of requests" })).toBeInTheDocument();
    expect(cell("Share of requests")).toHaveTextContent(/Claude Code, Ada's laptop \(source\).*56%.*25.*Playground.*33%.*15.*A source.*11%.*5/);
  });

  it("opens the period's failed requests of a model from the ranks, and of a key its requests", async () => {
    signedIn();
    projectData({ keys: [apiKey()] });
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage(USAGE, THIS_PERIOD);
    const { user, router } = await renderApp(projectPath(`analytics?${PERIOD}&metric=tokens`));
    expect(await screen.findByRole("figure", { name: "Tokens" })).toBeInTheDocument();
    expect(within(cell("Per day, UTC")).queryByText("Previous 14 days")).not.toBeInTheDocument();
    const keys = within(cell("Keys by tokens")).getByRole("list");
    await user.click(await within(keys).findByRole("button", { name: /checkout-web/ }));
    await waitFor(() => expect(router.state.location.searchStr).toBe("?key=key_web&from=2026-10-01&to=2026-10-14&utc=true"));

    await router.navigate({ href: projectPath(`analytics?${PERIOD}&metric=errors`) });
    const failing = await screen.findByRole("list", { name: "Models by failed requests" });
    // Show all counts what its view lists: every model with requests, not only those that failed.
    expect(within(failing).getAllByRole("button")).toHaveLength(2);
    expect(within(cell("Models by failed requests")).getByRole("link", { name: "Show all 3" })).toBeInTheDocument();
    await user.click(await within(failing).findByRole("button", { name: /gpt-5\.4-mini/ }));
    await waitFor(() => expect(router.state.location.searchStr).toBe("?model=gpt-5.4-mini&provider=openai&failed=true&from=2026-10-01&to=2026-10-14&utc=true"));
  });

  it("says what failed and when answers were slowest, and opens the request logs for each", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage(USAGE, THIS_PERIOD, BEFORE);
    on("GET", `${USAGE}/timeline`, ({ query }: { query: URLSearchParams }) =>
      query.get("group_by") === "error_kind"
        ? {
            data: [
              bucket("2026-10-13T09:00:00Z", { key: "rate_limited", requests: 3 }),
              bucket("2026-10-13T10:00:00Z", { key: "rate_limited", requests: 2 }),
              bucket("2026-10-13T10:00:00Z", { key: "", requests: 1 }),
            ],
          }
        : {
            data: [
              bucket("2026-10-13T09:00:00Z", { requests: 30, duration_p95_ms: 2400 }),
              bucket("2026-10-12T22:00:00Z", { requests: 12, duration_p95_ms: 8000 }),
              bucket("2026-10-11T03:00:00Z", { requests: 2, duration_p95_ms: 60_000 }),
              bucket("2026-10-10T08:00:00Z", { requests: 40, duration_p50_ms: null, duration_p95_ms: null, duration_max_ms: null }),
            ],
          },
    );
    const { user, router } = await renderApp(projectPath(`analytics?${PERIOD}`));

    await view("Reliability");
    const failed = await waitFor(() => cell("Failed requests"));
    await waitFor(() => expect(failed).toHaveTextContent(/410% of requests/));
    expect(within(failed).getByRole("link", { name: "Failed requests" })).toHaveAttribute(
      "href",
      projectPath("logs?failed=true&from=2026-10-01&to=2026-10-14&utc=true"),
    );
    expect(
      requests("GET", `${USAGE}/timeline`)
        .filter((r) => r.query.get("group_by") === "error_kind")
        .map((r) => r.query.get("failed")),
    ).toContain("true");

    const kinds = within(cell("Failures by kind")).getAllByRole("button");
    await waitFor(() => expect(kinds.map((b) => b.textContent)).toEqual(["Rate limited83%5", "Other failures17%1"]));
    const slowest = within(cell("Slowest hours, 95th percentile")).getAllByRole("button");
    expect(
      slowest.map((b) => b.textContent),
      "day first, on a 24-hour clock, as every other date",
    ).toEqual([expect.stringMatching(/^12 Oct\D+22:00(?! ?[AP]M)12 requests8\.0 s/), expect.stringMatching(/^13 Oct\D+09:00(?! ?[AP]M)30 requests2\.4 s/)]);

    await user.click(kinds[0] as HTMLElement);
    await waitFor(() => expect(router.state.location.searchStr).toBe("?failed=true&error=rate_limited&from=2026-10-01&to=2026-10-14&utc=true"));
    await router.navigate({ href: projectPath(`analytics/reliability?${PERIOD}`) });
    await user.click(await within(await screen.findByRole("list", { name: "Failures by kind" })).findByRole("button", { name: /Other failures/ }));
    await waitFor(() => expect(router.state.location.searchStr).toBe("?failed=true&from=2026-10-01&to=2026-10-14&utc=true"));
    await router.navigate({ href: projectPath(`analytics/reliability?${PERIOD}`) });
    await user.click(await within(await screen.findByRole("list", { name: "Slowest hours, 95th percentile" })).findByRole("button", { name: /12 Oct/ }));
    await waitFor(() => expect(router.state.location.searchStr).toBe("?from=2026-10-12&to=2026-10-12&utc=true&min_duration_ms=8000"));
  });

  it("writes the kinds' shares so that they add up", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage(USAGE, THIS_PERIOD);
    on("GET", `${USAGE}/timeline`, ({ query }: { query: URLSearchParams }) => ({
      data:
        query.get("group_by") === "error_kind"
          ? Object.entries({ rate_limited: 3, provider_error: 3, timeout: 1, invalid_request: 1 }).map(([key, n]) =>
              bucket("2026-10-13T09:00:00Z", { key, requests: n }),
            )
          : [],
    }));
    await renderApp(projectPath(`analytics?${PERIOD}`));
    await view("Reliability");
    const kinds = await within(await screen.findByRole("list", { name: "Failures by kind" })).findAllByRole("button");
    const shares = kinds.map((b) => Number(/(\d+)%/.exec(b.textContent ?? "")?.[1]));
    expect(shares).toEqual([38, 38, 12, 12]);
  });

  it("keeps the slowest hour of a quiet period, and says how the cache and the tokens of a request did", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage(USAGE, THIS_PERIOD, { day: [usageRow({ key: "2026-09-20", requests: 20, input_tokens: 1000, cache_read_tokens: 250 })] });
    on("GET", `${USAGE}/timeline`, ({ query }: { query: URLSearchParams }) => ({
      data: query.get("group_by") ? [] : [bucket("2026-10-11T03:00:00Z", { requests: 2, duration_p95_ms: 60_000 })],
    }));
    await renderApp(projectPath(`analytics?${PERIOD}`));

    await view("Reliability");
    await waitFor(() => expect(within(cell("Slowest hours, 95th percentile")).getByRole("button")).toHaveTextContent(/11 Oct.*2 requests1 min/));
    expect(cell("Failures by kind")).toHaveTextContent("No failed requests");
    await view("Cost and efficiency");
    await waitFor(() => expect(cell("Cache hit")).toHaveTextContent(/%.*500 input tokens from cache/));
    expect(cell("Tokens per request")).toHaveTextContent(/ in, .* out/);
  });

  describe("on the current day", () => {
    atFixtureTime();

    it("charts today by the hour", async () => {
      signedIn();
      projectData();
      on("GET", "orgs/:org/projects/:project/logs", listed([]));
      usage(USAGE, { day: [usageRow({ key: "2026-10-15", requests: 40 })] }, {}, "2026-10-15");
      on("GET", `${USAGE}/timeline`, { data: [bucket("2026-10-15T10:00:00Z", { cost: null }), bucket("2026-10-15T11:00:00Z")] });
      await renderApp(projectPath("analytics?period=today"));

      expect(await screen.findByRole("heading", { name: "Per hour, UTC" })).toBeInTheDocument();
      await waitFor(() => expect(chosenFigure()).toHaveTextContent(/^RequestsSo far today40/));
      expect(new Set(requests("GET", `${USAGE}/timeline`).map((r) => r.query.get("step")))).toEqual(new Set(["hour"]));
      await view("Reliability");
      expect(await screen.findByRole("heading", { name: "Failed requests" })).toBeInTheDocument();
      await view("Cost and efficiency");
      expect(await screen.findByRole("heading", { name: "Cache hit" })).toBeInTheDocument();
    });

    it("sets today against the 13 days before when request logs are off, and ranks the failures by model", async () => {
      signedIn({ session: whoAmI({ request_logs: false }) });
      projectData();
      usage(
        USAGE,
        { day: [usageRow({ key: "2026-10-15", requests: 40 })], model: [usageRow({ key: "openai/gpt-5.4-mini", requests: 8, errors: 2 })] },
        { day: [usageRow({ key: "2026-10-10", requests: 12 }), usageRow({ key: "2026-10-15", requests: 40 })] },
        "2026-10-15",
      );
      const { user } = await renderApp(projectPath("analytics?period=today"));

      expect(await screen.findByRole("heading", { name: "Per day, the last 14 days, UTC" })).toBeInTheDocument();
      // Two colours stand in this chart, so it names them.
      await waitFor(() =>
        expect(within(cell("Per day, the last 14 days, UTC")).getByRole("list", { name: "Legend" })).toHaveTextContent(/Earlier days.*15 Oct/),
      );
      expect(requests("GET", `${USAGE}/timeline`)).toHaveLength(0);
      await view("Reliability");
      await waitFor(() => expect(cell("Failed requests by model")).toHaveTextContent(/gpt-5\.4-mini.*25%.*2/));
      expect(within(cell("Failed requests by model")).queryByRole("button")).not.toBeInTheDocument();
      expect(screen.queryByRole("heading", { name: "Slowest hours, 95th percentile" })).not.toBeInTheDocument();
      expect(screen.queryByRole("link", { name: "Failed requests" })).not.toBeInTheDocument();
      await view("Cost and efficiency");
      expect(await screen.findByRole("heading", { name: "Cache hit" })).toBeInTheDocument();
      await view("Overview");
      await user.click(await screen.findByRole("tab", { name: /^Tokens/ }));
      expect(await screen.findByRole("figure", { name: "Tokens" })).toBeInTheDocument();
    });

    it("charts days once the hourly log of the period has expired", async () => {
      signedIn();
      projectData();
      on("GET", "orgs/:org/projects/:project/logs", listed([]));
      usage(USAGE, { day: [usageRow({ key: "2026-06-01", requests: 40 }), usageRow({ key: "2026-06-02", requests: 30 })] }, {}, "2026-06-01");
      on("GET", `${USAGE}/timeline`, { data: [bucket("2026-06-02T10:00:00Z", { requests: 30 })] });
      await renderApp(projectPath("analytics?from=2026-06-01&to=2026-06-02"));
      expect(await screen.findByRole("heading", { name: "Per day, UTC" })).toBeInTheDocument();
      expect(chosenFigure()).toHaveTextContent(/^Requests70/);
    });

    it("leaves the period before out once only its hourly log has expired", async () => {
      signedIn();
      projectData();
      on("GET", "orgs/:org/projects/:project/logs", listed([]));
      usage(USAGE, { day: [usageRow({ key: "2026-10-14", requests: 40 })] }, { day: [usageRow({ key: "2026-10-13", requests: 20 })] }, "2026-10-14");
      on("GET", `${USAGE}/timeline`, ({ query }: { query: URLSearchParams }) => ({
        data: query.get("from")?.startsWith("2026-10-14") ? [bucket("2026-10-14T10:00:00Z")] : [],
      }));
      await renderApp(projectPath("analytics?from=2026-10-14&to=2026-10-14"));
      const chart = await screen.findByRole("heading", { name: "Per hour, UTC" });
      await waitFor(() => expect(chosenFigure()).toHaveTextContent(/^Requests40/));
      await waitFor(() => expect(within(chart.closest("section") as HTMLElement).queryAllByRole("listitem")).toHaveLength(0));
    });

    it("keeps the hours of the period before when its last day had requests only later than now", async () => {
      signedIn();
      projectData();
      on("GET", "orgs/:org/projects/:project/logs", listed([]));
      const before = [usageRow({ key: "2026-10-12", requests: 20 }), usageRow({ key: "2026-10-13", requests: 5 })];
      usage(USAGE, { day: [usageRow({ key: "2026-10-14", requests: 40 })] }, { day: before }, "2026-10-14");
      on("GET", `${USAGE}/timeline`, ({ query }: { query: URLSearchParams }) => ({
        data: query.get("from")?.startsWith("2026-10-14") ? [bucket("2026-10-14T10:00:00Z")] : [bucket("2026-10-12T10:00:00Z")],
      }));
      await renderApp(projectPath("analytics?from=2026-10-14&to=2026-10-15"));
      const chart = await screen.findByRole("heading", { name: "Per hour, UTC" });
      await waitFor(() => expect(chosenFigure()).toHaveTextContent(/^Requests40/));
      expect(within(chart.closest("section") as HTMLElement).getAllByRole("listitem")).toHaveLength(1);
    });

    it("says there were no requests when those of the period before came only later than now", async () => {
      signedIn();
      projectData();
      on("GET", "orgs/:org/projects/:project/logs", listed([]));
      usage(USAGE, {}, { day: [usageRow({ key: "2026-10-13", requests: 5 })] }, "2026-10-14");
      on("GET", `${USAGE}/timeline`, { data: [] });
      await renderApp(projectPath("analytics?from=2026-10-14&to=2026-10-15"));
      await waitFor(() => expect(cell("Per hour, UTC")).toHaveTextContent("No requests in this period"));
      expect(within(cell("Per hour, UTC")).queryAllByRole("listitem")).toHaveLength(0);
    });

    it("says there were no requests when those of the period before fall in a week the chart has no place for", async () => {
      signedIn();
      projectData();
      on("GET", "orgs/:org/projects/:project/logs", listed([]));
      usage(USAGE, {}, { week: [usageRow({ key: "2026-06-01", requests: 20 })] }, "2026-06-02");
      await renderApp(projectPath("analytics?from=2026-06-02&to=2026-09-09"));
      await waitFor(() => expect(cell("Per week, UTC")).toHaveTextContent("No requests in this period"));
    });

    it("draws the period before when this one had no requests", async () => {
      signedIn();
      projectData();
      on("GET", "orgs/:org/projects/:project/logs", listed([]));
      usage(USAGE, {}, BEFORE);
      on("GET", `${USAGE}/timeline`, { data: [] });
      await renderApp(projectPath(`analytics?${PERIOD}`));
      await waitFor(() => expect(chosenFigure()).toHaveTextContent(/^Requests0/));
      expect(cell("Per day, UTC")).toHaveTextContent("This period");
      expect(cell("Per day, UTC")).not.toHaveTextContent("No requests in this period");
    });

    it("falls back to days when the timeline can't load", async () => {
      signedIn();
      projectData();
      on("GET", "orgs/:org/projects/:project/logs", listed([]));
      usage(USAGE, { day: [usageRow({ key: "2026-10-14", requests: 40 })] }, {}, "2026-10-09");
      on("GET", `${USAGE}/timeline`, () => apiError(500, "api_error", "ClickHouse is down."));
      await renderApp(projectPath("analytics?period=7d"));
      expect(await screen.findByRole("heading", { name: "Per day, UTC" })).toBeInTheDocument();
      await view("Reliability");
      expect(await screen.findByRole("heading", { name: "Failed requests by model" })).toBeInTheDocument();
    });

    it("charts weeks beyond a quarter and still forecasts the month, with the budget and the cost by model", async () => {
      signedIn();
      projectData({ limits: [limit()], models: [catalogueModel()] });
      on("GET", "orgs/:org/projects/:project/logs", listed([]));
      const priced = ["a", "b", "c", "d", "e"].map((m, i) => usageRow({ key: `openai/model-${m}`, requests: 10, cost: String(5 - i) }));
      on("GET", USAGE, ({ query }: { query: URLSearchParams }) => {
        const by = query.get("group_by");
        if (by === "model") return { data: priced };
        if (by === "week") return { data: [usageRow({ key: "2026-10-12", cost: "8" })] };
        return { data: [usageRow({ key: "2026-10-01", cost: "3" }), usageRow({ key: "2026-10-10", cost: "7" }), usageRow({ key: "2026-10-15", cost: "1" })] };
      });
      await renderApp(projectPath("analytics?period=6m"));

      expect(await screen.findByRole("heading", { name: "Per week, UTC" })).toBeInTheDocument();
      expect(requests("GET", `${USAGE}/timeline`)).toHaveLength(0);
      await view("Cost and efficiency");
      const spend = (await screen.findByRole("heading", { name: "Forecast for October" })).closest("section") as HTMLElement;
      await waitFor(() => expect(spend).toHaveTextContent("$11.00 so far, at the last 7 days' pace"));
      expect(spend).toHaveTextContent("$12.50 of $50.00");
      expect(within(spend).getByRole("link", { name: "Limits" })).toHaveAttribute("href", projectPath("limits"));
      expect(screen.getByRole("list", { name: "Cost by model" })).toHaveTextContent(/model-a.*model-b.*model-c.*model-d/);
      await view("Overview");
      expect(within(await waitFor(() => cell("Models by requests"))).getByRole("link", { name: /^Show all \d+$/ })).toHaveAttribute(
        "href",
        projectPath("analytics/models?period=6m"),
      );
    });
  });

  it("says when a period cost nothing, and counts the rows behind Show all", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage(USAGE, {
      day: [usageRow({ key: "2026-10-13", requests: 6, cost: "0" })],
      model: ["a", "b", "c", "d", "e", "f"].map((m) => usageRow({ key: `openai/model-${m}`, requests: 1, cost: "0" })),
    });
    on("GET", `${USAGE}/timeline`, { data: [] });
    await renderApp(projectPath(`analytics?${PERIOD}`));

    expect(await within(await waitFor(() => cell("Models by requests"))).findByRole("link", { name: "Show all 6" })).toBeInTheDocument();
    expect(within(cell("Models by requests")).getAllByRole("listitem")).toHaveLength(5);
    await view("Cost and efficiency");
    expect(await screen.findByText("No cost in this period")).toBeInTheDocument();
    await view("Reliability");
    await waitFor(() => expect(cell("Slowest hours, 95th percentile")).toHaveTextContent("Nothing in this period"));
  });

  it("keeps a noun's capital in a German heading", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage(USAGE, THIS_PERIOD);
    on("GET", `${USAGE}/timeline`, { data: [] });
    await renderApp(projectPath(`analytics?${PERIOD}`), { locale: "de" });
    expect(await screen.findByRole("heading", { name: "Modelle nach Anfragen" })).toBeInTheDocument();
  });

  it("ranks an organization's projects and opens one from either list", async () => {
    signedIn();
    usage(ORG_USAGE, {
      project: [orgRow(PROJECT, { requests: 30, errors: 3 }), orgRow(OTHER_PROJECT, { requests: 10, errors: 1 }), orgRow("proj_gone", { requests: 1 })],
      model: [orgRow("anthropic/claude-sonnet-4-5", { requests: 30 })],
    });
    on("GET", `${ORG_USAGE}/timeline`, () => apiError(500, "api_error", "ClickHouse is down."));
    const { user, router } = await renderApp(`/orgs/${ORG}/analytics?${PERIOD}&metric=errors`);

    expect(await screen.findByRole("heading", { name: "Projects by failed requests" })).toBeInTheDocument();
    await user.click(tab(/^Requests/));
    await waitFor(() => expect(within(cell("Projects by requests")).getAllByRole("button")[2]).toHaveTextContent("proj_gone"));
    expect(within(cell("Projects by requests")).getByRole("link", { name: /^Show all \d+$/ })).toHaveAttribute(
      "href",
      `/orgs/${ORG}/analytics/projects?from=2026-10-01&to=2026-10-14`,
    );
    expect(within(cell("Models by requests")).queryByRole("button")).not.toBeInTheDocument();
    await view("Reliability");
    const failed = await waitFor(() => cell("Failed requests by project"));
    await waitFor(() => expect(within(failed).getAllByRole("button")[0]).toHaveTextContent(/Checkout assistant.*10%/));
    await user.click(within(failed).getByRole("button", { name: /Support triage/ }));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${OTHER_PROJECT}`));

    await router.navigate({ href: `/orgs/${ORG}/analytics?${PERIOD}` });
    await user.click(await within(await waitFor(() => cell("Projects by requests"))).findByRole("button", { name: /Checkout assistant/ }));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${PROJECT}`));
  });

  it.each([
    ["requests", ["Share of requests", "Share of cost", "Highest error rate"], "Checkout assistant"],
    ["cost", ["Share of cost", "Share of requests", "Highest error rate"], "Support triage"],
    ["tokens", ["Share of tokens", "Share of cost", "Highest error rate"], "Support triage"],
    ["errors", ["Highest error rate", "Share of requests", "Share of cost"], "Support triage"],
  ])("ranks the projects by the %s someone came with", async (metric, cards, first) => {
    signedIn();
    usage(ORG_USAGE, {
      project: [
        orgRow(PROJECT, { requests: 300, errors: 3, cost: "1", input_tokens: 10 }),
        orgRow(OTHER_PROJECT, { requests: 100, errors: 9, cost: "4", input_tokens: 9_000 }),
      ],
    });
    on("GET", `${ORG_USAGE}/timeline`, { data: [] });
    await renderApp(`/orgs/${ORG}/analytics/projects?${PERIOD}&metric=${metric}`);
    const table = await screen.findByRole("grid", { name: "Projects in the period" });
    await waitFor(() => expect(within(table).getAllByRole("row")[1]).toHaveTextContent(first));
    expect(
      screen
        .getAllByRole("heading", { level: 2 })
        .map((h) => h.textContent)
        .slice(0, 3),
    ).toEqual(cards);
  });

  it("lists an organization's failures by kind without links, since request logs belong to projects", async () => {
    signedIn();
    usage(ORG_USAGE, { day: [orgRow("2026-10-13", { requests: 30, errors: 3 })], project: [orgRow(PROJECT, { requests: 30, errors: 3 })] });
    on("GET", `${ORG_USAGE}/timeline`, ({ query }: { query: URLSearchParams }) => ({
      data: [bucket("2026-10-13T09:00:00Z", query.get("group_by") ? { key: "provider_error", requests: 3 } : { requests: 30 })],
    }));
    await renderApp(`/orgs/${ORG}/analytics/reliability?${PERIOD}`);

    await waitFor(() => expect(cell("Failures by kind")).toHaveTextContent(/Provider error100%3/));
    expect(within(cell("Failures by kind")).queryByRole("button")).not.toBeInTheDocument();
    expect(within(cell("Slowest hours, 95th percentile")).queryByRole("button")).not.toBeInTheDocument();
    expect(cell("Slowest hours, 95th percentile")).toHaveTextContent(/13 Oct.*30 requests/);
  });
});

describe("a view whose lists have a length nobody knows yet", () => {
  const titles = () => screen.getAllByRole("heading", { level: 2 }).map((h) => h.textContent);
  const beside = (title: string) => cell(title).className.split(" ").includes("hidden");

  /** Answers that wait until the test lets them come, by what they are grouped by and whether they are of the period or the days before. */
  function held(path: string, answer: (by: string, now: boolean, timeline: boolean) => unknown) {
    const open = new Set<string>();
    const waiting: [string, () => void][] = [];
    const wait = (name: string, value: unknown) => (open.has(name) ? value : new Promise((resolve) => void waiting.push([name, () => resolve(value)])));
    for (const timeline of [false, true])
      on("GET", timeline ? `${path}/timeline` : path, ({ query }: { query: URLSearchParams }) => {
        const by = query.get("group_by") ?? (timeline ? "hour" : "day");
        const now = timeline || query.get("from") === "2026-10-01";
        return wait(now ? by : `${by} before`, answer(by, now, timeline));
      });
    return (...names: string[]) =>
      act(async () => {
        for (const name of names) open.add(name);
        for (const [name, come] of waiting) if (open.has(name)) come();
        await Promise.resolve();
      });
  }
  const models = (_by: string, now: boolean) => ({
    data: now ? [usageRow({ key: "openai/gpt-5.4-mini", requests: 300, errors: 30, cost: "3" })] : [usageRow({ key: "openai/gpt-5.4-mini", requests: 200 })],
  });
  const failures = (by: string, _now: boolean, timeline: boolean) =>
    timeline
      ? { data: [bucket("2026-10-13T09:00:00Z", by === "error_kind" ? { key: "rate_limited", requests: 3 } : { requests: 30 })] }
      : { data: THIS_PERIOD[by] ?? [] };
  const project = () => {
    signedIn();
    projectData({ models: [catalogueModel()] });
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
  };

  it("draws the first two cards of a ranking beside each other, and what stands under them once their rows and the days before are in", async () => {
    project();
    const come = held(USAGE, models);
    await renderApp(projectPath(`analytics/models?${PERIOD}`));
    await screen.findByRole("list", { name: "Share of requests" });
    expect(titles()).toEqual(["Share of requests", "Share of cost"]);
    // Where there is one column the second would stand under the first.
    expect([beside("Share of requests"), beside("Share of cost")]).toEqual([false, true]);
    expect(screen.queryByRole("grid")).toBeNull();

    // What stopped has a row only among what changed, so the rows alone don't say how long the lists get.
    await come("model", "day", "day before");
    expect(titles()).toEqual(["Share of requests", "Share of cost"]);
    expect(screen.queryByRole("grid")).toBeNull();

    await come("model before");
    expect(await screen.findByRole("grid", { name: "Models in the period" })).toHaveTextContent("gpt-5.4-mini");
    expect(titles()).toEqual(["Share of requests", "Share of cost", "Highest error rate", "Changed the most"]);
    expect(beside("Share of cost")).toBe(false);
  });

  it("draws only the first card of a ranking on a phone until then, and keeps them all while another period loads", async () => {
    asPhone();
    project();
    const come = held(USAGE, models);
    const { router } = await renderApp(projectPath(`analytics/models?${PERIOD}`));
    await screen.findByRole("list", { name: "Share of requests" });
    expect(titles()).toEqual(["Share of requests"]);
    await come("model", "day", "day before", "model before");
    const all = ["Share of requests", "Share of cost", "Highest error rate", "Changed the most"];
    await waitFor(() => expect(titles()).toEqual(all));

    on("GET", USAGE, () => new Promise(() => {}));
    await router.navigate({ href: projectPath("analytics/models?from=2026-09-01&to=2026-09-10") });
    await waitFor(() => expect(screen.getByRole("list", { name: "Share of requests" })).toHaveAttribute("aria-busy", "true"));
    expect(titles()).toEqual(all);
    expect(screen.getByRole("grid", { name: "Models in the period" })).toBeInTheDocument();
  });

  it("offers a retry in every card and the table when a ranking's first load fails", async () => {
    project();
    on("GET", USAGE, () => apiError(500, "api_error", "ClickHouse is down."));
    await renderApp(projectPath(`analytics/models?${PERIOD}`));
    const table = await screen.findByRole("grid", { name: "Models in the period" });
    expect(within(table).getByRole("button", { name: "Try again" })).toBeInTheDocument();
    for (const title of ["Share of requests", "Share of cost", "Highest error rate", "Changed the most"])
      expect(within(cell(title)).getByRole("button", { name: "Try again" }), title).toBeInTheDocument();
  });

  it("puts Reliability's third list under the other two once both are in", async () => {
    project();
    const come = held(USAGE, failures);
    await renderApp(projectPath(`analytics/reliability?${PERIOD}`));
    await screen.findByRole("list", { name: "Failures by kind" });
    expect(titles()).toEqual(["Failed requests", "Failures by kind", "Slowest hours, 95th percentile"]);
    expect(beside("Slowest hours, 95th percentile")).toBe(true);
    await come("error_kind", "day", "model");
    await waitFor(() => expect(beside("Slowest hours, 95th percentile")).toBe(false));
    expect(titles()).toHaveLength(3);
    await come("hour");
    await waitFor(() => expect(titles().at(-1)).toBe("Failed requests by model"));
    expect(cell("Failed requests by model")).toHaveClass("col-span-full");
  });

  it("draws Reliability's lists on a phone one after the other, each once the one above it is in", async () => {
    asPhone();
    project();
    const come = held(USAGE, failures);
    await renderApp(projectPath(`analytics/reliability?${PERIOD}`));
    await screen.findByRole("list", { name: "Failures by kind" });
    expect(titles()).toEqual(["Failed requests", "Failures by kind"]);
    await come("error_kind", "day", "model");
    await waitFor(() => expect(titles().at(-1)).toBe("Slowest hours, 95th percentile"));
    await come("hour");
    await waitFor(() => expect(titles().at(-1)).toBe("Failed requests by model"));
  });

  it.each([
    ["the hours", "error_kind", "Slowest hours, 95th percentile", "Failures by kind"],
    ["the kinds of failures", "hour", "Failures by kind", "Slowest hours, 95th percentile"],
  ])("puts the failures by model beside %s where only those could load", async (_what, fails, there, gone) => {
    project();
    usage(USAGE, THIS_PERIOD);
    on("GET", `${USAGE}/timeline`, ({ query }: { query: URLSearchParams }) =>
      (query.get("group_by") ?? "hour") === fails ? apiError(400, "invalid_request", "No.") : failures(query.get("group_by") ?? "hour", true, true),
    );
    await renderApp(projectPath(`analytics/reliability?${PERIOD}`));
    await waitFor(() => expect(titles()).toEqual(["Failed requests", there, "Failed requests by model"]));
    expect(screen.queryByRole("heading", { name: gone })).toBeNull();
    expect(cell("Failed requests by model")).toHaveClass("@dashboard-2:col-span-1");
    expect(beside(there)).toBe(false);
  });

  it.each([
    ["a computer", false, ["Cost by model", "Cache hit"]],
    ["a phone", true, ["Tokens per request", "Cost by model"]],
  ])("ends Cost and efficiency on %s with what can't move until the cost by model is in", async (_where, phone, last) => {
    if (phone) asPhone();
    project();
    const come = held(USAGE, failures);
    await renderApp(projectPath(`analytics/efficiency?${PERIOD}`));
    await screen.findByRole("list", { name: "Cost by model" });
    expect(titles().slice(-2)).toEqual(last);
    if (!phone) expect(beside("Cache hit")).toBe(true);
    await come("day", "model");
    await waitFor(() => expect(titles().slice(-2)).toEqual(["Cost by model", "Cache hit"]));
    await waitFor(() => expect(beside("Cache hit")).toBe(false));
  });
});

describe("the analytics views", () => {
  it("says what a request came to only where a price covers one", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage(USAGE, { day: [usageRow({ key: "2026-10-13", requests: 5, unpriced: 5, cost: null, converted_cost: null })] });
    on("GET", `${USAGE}/timeline`, { data: [] });
    await renderApp(projectPath(`analytics/efficiency?${PERIOD}`));
    await waitFor(() => expect(cell("Cost by model")).toHaveTextContent("5 requests without a price aren't included."));
    expect(cell("Cost")).not.toHaveTextContent(/per request|No requests/);
  });

  it("doesn't call a project too new to compare where the period has nothing to compare", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    on("GET", `${USAGE}/span`, { first_day: "2026-09-20", last_day: "2026-09-30" });
    usage(USAGE, {}, { day: [usageRow({ key: "2026-09-20", requests: 200 })] });
    await renderApp(projectPath(`analytics?${PERIOD}`));
    await waitFor(() => expect(tab(/^Requests/)).toHaveTextContent(/^Requests0$/));
    expect(tab(/^Requests/)).not.toHaveAccessibleDescription();
  });

  it("breaks an organization down by project and keeps the period between views", async () => {
    signedIn();
    usage(
      ORG_USAGE,
      { project: [orgRow(PROJECT, { requests: 30, errors: 3, cost: "2" }), orgRow(OTHER_PROJECT, { requests: 10, cost: "1" })] },
      { project: [orgRow(PROJECT, { requests: 30 })] },
    );
    const { user, router } = await renderApp(`/orgs/${ORG}/analytics/projects?${PERIOD}`);

    const table = await screen.findByRole("grid", { name: "Projects in the period" });
    await waitFor(() => expect(within(table).getAllByRole("row")).toHaveLength(3));
    expect(screen.getByRole("link", { name: "Analytics", current: "page" })).toHaveAttribute("href", `/orgs/${ORG}/analytics`);
    expect(within(table).getAllByRole("row")[2]).toHaveTextContent(/Support triage.*10.*New/);
    expect(cell("Share of cost")).toHaveTextContent(/Checkout assistant.*67%.*\$2\.00/);
    expect(cell("Highest error rate")).toHaveTextContent(/Checkout assistant.*3 of 30.*10%/);
    expect(screen.getByRole("list", { name: /^Changed the most/ })).toHaveTextContent(/Support triage.*New.*\+10/);

    await user.click(screen.getByRole("tab", { name: "Members" }));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/analytics/members`));
    expect(router.state.location.search).toEqual({ from: "2026-10-01", to: "2026-10-14" });
    await user.click(screen.getByRole("tab", { name: "Overview" }));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/analytics`));

    await router.navigate({ href: `/orgs/${ORG}/analytics/projects?${PERIOD}` });
    await user.click((await screen.findAllByRole("row", { name: /Support triage/ }))[0] as HTMLElement);
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${OTHER_PROJECT}`));
  });

  it("names an organization's members, service accounts and former members", async () => {
    signedIn();
    on("GET", "orgs/:org/members", listed([member(), member({ user: { id: "usr_grace", name: "Grace Hopper" } })]));
    usage(ORG_USAGE, {
      member: [
        orgRow("user:usr_ada", { requests: 30 }),
        orgRow("user:usr_grace", { requests: 20 }),
        orgRow("service_account:sa_ci", { requests: 5 }),
        orgRow("user:usr_gone", { requests: 1 }),
      ],
    });
    await renderApp(`/orgs/${ORG}/analytics/members?${PERIOD}`);
    const table = await screen.findByRole("table", { name: "Members in the period" });
    await waitFor(() =>
      expect(
        within(table)
          .getAllByRole("row")
          .map((r) => r.textContent),
      ).toEqual([
        expect.any(String),
        expect.stringContaining("Ada Okafor (you)"),
        expect.stringContaining("Grace Hopper"),
        expect.stringContaining("Service account"),
        expect.stringContaining("Former member"),
      ]),
    );
  });

  it("names each of the organization's service accounts, so two don't read alike", async () => {
    signedIn();
    on("GET", "orgs/:org/members", listed([member()]));
    on("GET", "orgs/:org/service-accounts", page([serviceAccount(), serviceAccount({ id: "sa_ci", name: "ci-runner" })]));
    usage(ORG_USAGE, {
      member: [
        orgRow("service_account:sa_deploy", { requests: 9 }),
        orgRow("service_account:sa_ci", { requests: 5 }),
        orgRow("service_account:sa_gone", { requests: 1 }),
      ],
    });
    await renderApp(`/orgs/${ORG}/analytics/members?${PERIOD}`);
    const table = await screen.findByRole("table", { name: "Members in the period" });
    await waitFor(() =>
      expect(
        within(table)
          .getAllByRole("row")
          .map((r) => r.textContent),
      ).toEqual([
        expect.any(String),
        expect.stringContaining("ci-deploy (service account)"),
        expect.stringContaining("ci-runner (service account)"),
        expect.stringContaining("Service account"),
      ]),
    );
  });

  it("sorts members by name, also those no row has shown yet", async () => {
    signedIn();
    const people = { usr_c: "Anna", usr_a: "Mila", usr_b: "Zoe" };
    on("GET", "orgs/:org/members", page(Object.entries(people).map(([id, name]) => member({ user: { id, name } }))));
    usage(ORG_USAGE, { member: [orgRow("user:usr_b", { requests: 9 }), orgRow("user:usr_a", { requests: 5 }), orgRow("user:usr_c", { requests: 1 })] });
    await renderApp(`/orgs/${ORG}/analytics/members?${PERIOD}`);
    const table = await screen.findByRole("table", { name: "Members in the period" });
    const names = () =>
      within(table)
        .getAllByRole("row")
        .slice(1)
        .map((r) => /Anna|Mila|Zoe/.exec(r.textContent)?.[0]);
    await waitFor(() => expect(names()).toEqual(["Zoe", "Mila", "Anna"]));
    fireEvent.click(within(table).getByRole("button", { name: /^Members/ }));
    await waitFor(() => expect(names()).toEqual(["Anna", "Mila", "Zoe"]));
  });

  it("says who couldn't be looked up isn't known, not that they left", async () => {
    signedIn();
    on("GET", "orgs/:org/members", apiError(403, "permission_denied", "No."));
    usage(ORG_USAGE, { member: [orgRow("user:usr_grace", { requests: 9 })] });
    await renderApp(`/orgs/${ORG}/analytics/members?${PERIOD}`);
    const table = await screen.findByRole("table", { name: "Members in the period" });
    await waitFor(() => expect(within(table).getAllByRole("row")[1]).toHaveTextContent(/^Member/));
    expect(table).not.toHaveTextContent("Former member");
  });

  it("names no service account a previewed role can't see", async () => {
    signedIn();
    on("GET", "orgs/:org/service-accounts", page([serviceAccount({ id: "sa_ci", name: "ci-runner", project_id: PROJECT })]));
    usage(ORG_USAGE, { member: [orgRow("service_account:sa_ci", { requests: 9 })] });
    setViewAs({
      org: ORG,
      kind: "role",
      id: "role_usage",
      name: "Usage",
      role: { id: "role_usage", kind: "custom", name: "Usage" },
      rights: ["org.view", "usage.org.view"],
      everyProject: [],
      projects: new Map(),
    });
    onTestFinished(() => setViewAs(null));
    await renderApp(`/orgs/${ORG}/analytics/members?${PERIOD}`);
    const table = await screen.findByRole("table", { name: "Members in the period" });
    await waitFor(() => expect(within(table).getAllByRole("row")[1]).toHaveTextContent(/^Service account/));
    expect(table).not.toHaveTextContent("ci-runner");
  });

  it("names a service account that stopped among what changed the most", async () => {
    signedIn();
    on("GET", "orgs/:org/members", listed([member()]));
    on("GET", "orgs/:org/service-accounts", page([serviceAccount({ id: "sa_ci", name: "ci-runner" })]));
    usage(ORG_USAGE, { member: [orgRow("user:usr_ada", { requests: 9 })] }, { member: [orgRow("service_account:sa_ci", { requests: 400 })] });
    await renderApp(`/orgs/${ORG}/analytics/members?${PERIOD}`);
    await waitFor(() => expect(cell(/^Changed the most/)).toHaveTextContent(/ci-runner \(service account\).*↓100%.*−400/));
  });

  it("keeps a project's other cards while someone who stopped is looked up", async () => {
    signedIn();
    projectData();
    let answer = () => {};
    const answered = new Promise<void>((resolve) => (answer = resolve));
    const asked: string[][] = [];
    on("GET", "orgs/:org/members", async ({ query }: { query: URLSearchParams }) => {
      const ids = (query.get("ids") ?? "").split(",");
      asked.push(ids);
      await answered;
      return page(ids.map((id) => member({ user: { id, name: `Name of ${id}` } })));
    });
    const strangers = Array.from({ length: 9 }, (_, i) => usageRow({ key: `user:usr_away${i}`, requests: 100 - i }));
    usage(USAGE, { member: [usageRow({ key: "user:usr_ada", requests: 9 })] }, { member: strangers });
    await renderApp(projectPath(`analytics/members?${PERIOD}`));
    await waitFor(() => expect(asked).toEqual([["usr_away0", "usr_away1", "usr_away2", "usr_away3", "usr_away4"]]));
    expect(cell("Share of requests")).toHaveTextContent(/Ada Okafor \(you\)100%9/);
    expect(cell(/^Changed the most/)).not.toHaveTextContent("usr_away0");
    answer();
    await waitFor(() => expect(cell(/^Changed the most/)).toHaveTextContent(/Name of usr_away0.*−100/));
    expect(asked).toHaveLength(1);
  });

  it.each(["analytics", "analytics/projects", "analytics/efficiency"])(
    "asks once for a project list that fails, and names the rows by id on %s",
    async (view) => {
      signedIn();
      on("GET", "orgs/:org/projects", ({ query }: { query: URLSearchParams }) =>
        query.get("include_archived") === "true" ? apiError(429, "rate_limited", "Too many requests.") : listed([project()]),
      );
      usage(ORG_USAGE, { project: [orgRow(PROJECT, { requests: 30, cost: "3" }), orgRow(OTHER_PROJECT, { requests: 20, cost: "1" })] });
      on("GET", `${ORG_USAGE}/timeline`, { data: [] });
      await renderApp(`/orgs/${ORG}/${view}?${PERIOD}`);
      const lists = () => requests("GET", "orgs/:org/projects").filter((r) => r.query.get("include_archived") === "true").length;
      await waitFor(() => expect(screen.getAllByText(PROJECT).length).toBeGreaterThan(0));
      const asked = lists();
      await act(() => new Promise((resolve) => setTimeout(resolve, 300)));
      expect(screen.getAllByText(PROJECT).length).toBeGreaterThan(0);
      // The page, and once more the pictures of its rows.
      expect(lists()).toBe(asked);
      expect(asked).toBeLessThanOrEqual(3);
    },
  );

  it("says when an organization's view doesn't exist", async () => {
    signedIn();
    await renderApp(`/orgs/${ORG}/analytics/routes`);
    expect(await screen.findByRole("heading", { level: 1, name: "Not found" })).toBeInTheDocument();
    expect(screen.getByText("This page doesn't exist")).toBeInTheDocument();
  });

  it("tells people without the right that they can't see an organization's usage", async () => {
    withRights(["org.view"]);
    await renderApp(`/orgs/${ORG}/analytics/models`);
    expect(await screen.findByText("You can't see this organization's usage")).toBeInTheDocument();
    expect(screen.queryByRole("tablist", { name: "Analytics views" })).not.toBeInTheDocument();
  });

  it("shows models without a price as unknown, not $0, with what their media requests made", async () => {
    signedIn();
    projectData();
    const none = { images: 0, characters: 0, audio_ms: 0, videos: 0, video_ms: 0 };
    usage(
      USAGE,
      {
        model: [
          usageRow({ key: "openai/gpt-5.4-mini", requests: 20, cost: "3" }),
          usageRow({ key: "openai/sora-2", requests: 6, unpriced: 6, cost: "0", media: { ...none, videos: 6, video_ms: 48000 } }),
          usageRow({ key: "openai/gpt-image-2", requests: 4, unpriced: 1, cost: "1", media: { ...none, images: 5 } }),
        ],
      },
      {},
    );
    await renderApp(projectPath(`analytics/models?${PERIOD}`));
    const table = await screen.findByRole("grid", { name: "Models in the period" });
    await waitFor(() => expect(within(table).getAllByRole("row")).toHaveLength(4));
    const sora = within(table)
      .getAllByRole("row")
      .find((r) => r.textContent?.includes("sora-2")) as HTMLElement;
    expect(sora).toHaveTextContent(/6 videos, 48/);
    expect(within(sora).getAllByText("Unknown")).toHaveLength(2);
    expect(within(sora).queryByText("$0.00")).not.toBeInTheDocument();
    const image = within(table)
      .getAllByRole("row")
      .find((r) => r.textContent?.includes("gpt-image-2")) as HTMLElement;
    expect(image).toHaveTextContent(/5 images/);
    expect(within(image).getByText("+1 unknown")).toBeInTheDocument();
    expect(cell("Share of cost")).toHaveTextContent(/75%.*\$3\.00/);
    expect(cell("Share of cost")).toHaveTextContent("7 requests without a price aren't included.");
  });

  it("opens only the failures from the error ranking", async () => {
    signedIn();
    projectData();
    usage(USAGE, { model: [usageRow({ key: "openai/gpt-5.4-mini", requests: 20, errors: 2 })] }, {});
    const { user, router } = await renderApp(projectPath(`analytics/models?${PERIOD}`));
    await user.click(await within(await screen.findByRole("list", { name: "Highest error rate" })).findByRole("button"));
    await waitFor(() => expect(router.state.location.pathname).toMatch(/\/logs$/));
    expect(router.state.location.search).toMatchObject({ failed: true, model: "gpt-5.4-mini" });
  });

  it("puts the highest error rate first, not the most failures", async () => {
    signedIn();
    projectData();
    usage(
      USAGE,
      {
        model: [usageRow({ key: "openai/gpt-5.4-mini", requests: 100, errors: 5 }), usageRow({ key: "anthropic/claude-sonnet-4-5", requests: 20, errors: 4 })],
      },
      {},
    );
    await renderApp(projectPath(`analytics/models?${PERIOD}`));
    await waitFor(() => expect(cell("Highest error rate")).toHaveTextContent(/4 of 20.*20%.*5 of 100.*5%/));
  });

  it("doesn't say nothing failed when too little ran to rank the failures", async () => {
    signedIn();
    projectData();
    usage(USAGE, { model: [usageRow({ key: "openai/gpt-5.4-mini", requests: 3, errors: 2 })] }, {});
    await renderApp(projectPath(`analytics/models?${PERIOD}`));
    await waitFor(() => expect(cell("Highest error rate")).toHaveTextContent("Too few requests to compare"));
    expect(cell("Highest error rate")).not.toHaveTextContent("No failed requests");
  });

  it("calls the highest cost unknown when no model has a price", async () => {
    signedIn();
    projectData();
    usage(USAGE, { model: [usageRow({ key: "openai/sora-2", requests: 6, unpriced: 6, cost: "0" })] }, {});
    await renderApp(projectPath(`analytics/models?${PERIOD}`));

    await waitFor(() => expect(cell("Share of cost")).toHaveTextContent("Unknown"));
  });

  it("breaks a project down by member and key without cost or request logs", async () => {
    signedIn({ session: whoAmI({ request_logs: false }), projectRights: without("costs.view") });
    projectData({ keys: [apiKey()], accounts: [serviceAccount()] });
    usage(
      USAGE,
      {
        member: [
          usageRow({ key: "user:usr_ada", requests: 30, input_tokens: 50 }),
          usageRow({ key: "service_account:sa_deploy", requests: 10, input_tokens: 9000 }),
        ],
        key: [usageRow({ key: "key_web", requests: 30 })],
      },
      {},
    );
    const { user, router } = await renderApp(projectPath(`analytics/members?${PERIOD}`));
    const table = await screen.findByRole("table", { name: "Members in the period" });
    await waitFor(() => expect(within(table).getAllByRole("row")).toHaveLength(3));
    expect(within(table).getAllByRole("row")[2]).toHaveTextContent("ci-deploy");
    expect(cell("Share of tokens")).toHaveTextContent("ci-deploy");
    expect(within(table).queryByRole("columnheader", { name: "Cost" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("tab", { name: "Keys" }));
    await waitFor(() => expect(router.state.location.pathname).toBe(projectPath("analytics/keys")));
    expect(await screen.findByRole("table", { name: "Keys in the period" })).toHaveTextContent("checkout-web");
  });

  it("names unknown projects by id, ranks the five busiest and the five that changed the most, up or down", async () => {
    signedIn({ projects: [project({ avatar_url: "https://avatars.example/checkout.png" }), project({ id: OTHER_PROJECT, name: "Support triage" })] });
    const ids = ["proj_a", "proj_b", "proj_c", "proj_d", "proj_e"];
    usage(
      ORG_USAGE,
      {
        project: [
          orgRow(PROJECT, { requests: 30 }),
          ...ids.map((id, i) => orgRow(id, { requests: 10 - i })),
          orgRow("proj_quiet", { requests: 0, input_tokens: 0, output_tokens: 0 }),
        ],
      },
      { project: [orgRow(PROJECT, { requests: 40 }), orgRow("proj_a", { requests: 20 }), orgRow("proj_b", { requests: 30 })] },
    );
    await renderApp(`/orgs/${ORG}/analytics/projects?${PERIOD}`);
    const table = await screen.findByRole("grid", { name: "Projects in the period" });
    await waitFor(() => expect(within(table).getAllByRole("row")).toHaveLength(8));
    expect(within(table).getAllByRole("row")[7]).toHaveTextContent(/proj_quiet.*0.*—/);
    const names = (list: string | RegExp) =>
      within(screen.getByRole("list", { name: list }))
        .getAllByRole("listitem")
        .map((b) => /Checkout assistant|proj_[a-z]/.exec(b.textContent ?? "")?.[0]);
    expect(names("Share of requests")).toEqual(["Checkout assistant", "proj_a", "proj_b", "proj_c", "proj_d"]);
    expect(screen.getByRole("heading", { name: "Changed the most" })).toBeInTheDocument();
    expect(names(/^Changed the most/)).toEqual(["proj_b", "Checkout assistant", "proj_a", "proj_c", "proj_d"]);
  });

  it("names the change column in German with a word its column holds whole", async () => {
    // As wide as a desktop table, so every column shows.
    const width = 1200;
    const box = { width, height: 0, top: 0, left: 0, right: width, bottom: 0, x: 0, y: 0, toJSON: () => ({}) };
    const wide = vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockReturnValue(box);
    signedIn();
    usage(ORG_USAGE, { project: [orgRow(PROJECT, { requests: 30 })] }, { project: [orgRow(PROJECT, { requests: 20 })] });
    await renderApp(`/orgs/${ORG}/analytics/projects?${PERIOD}`, { locale: "de" });
    const table = await screen.findByRole("grid", { name: "Projekte im Zeitraum" });
    // „Änderung“ took 57px of the 54px its 96px column leaves a sortable header, so it showed as „Änderu…“.
    expect(await within(table).findByRole("columnheader", { name: /^Trend/ })).toBeInTheDocument();
    expect(within(table).queryByText("Änderung")).not.toBeInTheDocument();
    wide.mockRestore();
  });

  describe("the file with every row", () => {
    async function saved(address: string, wait: string) {
      const files: Blob[] = [];
      const made = vi.spyOn(URL, "createObjectURL").mockImplementation((b) => (files.push(b as Blob), "blob:csv"));
      const names: string[] = [];
      const click = vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(function (this: HTMLAnchorElement) {
        names.push(this.download);
      });
      onTestFinished(() => {
        made.mockRestore();
        click.mockRestore();
      });
      const { user } = await renderApp(address);
      await waitFor(() => expect(screen.getAllByText(wait).length).toBeGreaterThan(0));
      await user.click(screen.getByRole("button", { name: "Download CSV" }));
      await waitFor(() => expect(files).toHaveLength(1));
      const lines = (await (files[0] as Blob).text()).trimEnd().split("\r\n");
      return { file: names[0], header: lines[0], rows: lines.slice(1).map((l) => l.split(",").slice(0, 3).join(",")) };
    }

    it("names a project's keys, an identity provider's entry, the playground and a source as its table does", async () => {
      signedIn();
      projectData({ keys: [apiKey()] });
      on("GET", "orgs/:org/projects/:project/identity-provider-tokens", {
        issuer: "https://sso.example.com",
        items: [
          { id: "key_owui", name: "open-webui", issuer: "https://sso.example.com", audience: "kaeso", enabled: true, last_used_at: null, archived_at: null },
        ],
      });
      usage(USAGE, {
        key: [
          usageRow({ key: "key_web", requests: 9 }),
          usageRow({ key: "key_owui", requests: 8 }),
          usageRow({ key: "playground", requests: 7 }),
          usageRow({ key: "key_gone", requests: 5 }),
        ],
      });
      const { file, header, rows } = await saved(projectPath(`analytics/keys?${PERIOD}`), "open-webui");
      expect(file).toBe("usage-key-2026-10-01-2026-10-14.csv");
      expect(header).toMatch(/^Keys,Id,Requests,Failed,Tokens,Cache hit,Cost \(USD\),Change,/);
      expect(rows).toEqual(["checkout-web,key_web,9", "open-webui,key_owui,8", "Playground,playground,7", "key_gone,key_gone,5"]);
    });

    it("names a project's members and service accounts", async () => {
      signedIn();
      projectData({ members: [projectMember()], accounts: [serviceAccount()] });
      usage(USAGE, { member: [usageRow({ key: "user:usr_grace", requests: 9 }), usageRow({ key: "service_account:sa_deploy", requests: 8 })] });
      const { rows } = await saved(projectPath(`analytics/members?${PERIOD}`), "Grace Hopper");
      expect(rows).toEqual(["Grace Hopper,user:usr_grace,9", "ci-deploy (service account),service_account:sa_deploy,8"]);
    });

    it("names an organization's members without calling its reader you, and has the cache hit after the cost", async () => {
      signedIn();
      on("GET", "orgs/:org/members", listed([member(), member({ user: { id: "usr_grace", name: "Grace Hopper" } })]));
      usage(ORG_USAGE, {
        member: [orgRow("user:usr_ada", { requests: 9 }), orgRow("user:usr_grace", { requests: 8 }), orgRow("service_account:sa_ci", { requests: 7 })],
      });
      const { header, rows } = await saved(`/orgs/${ORG}/analytics/members?${PERIOD}`, "Grace Hopper");
      expect(header).toMatch(/^Members,Id,Requests,Failed,Tokens,Cost \(USD\),Cache hit,/);
      expect(rows).toEqual(["Ada Okafor,user:usr_ada,9", "Grace Hopper,user:usr_grace,8", "Service account,service_account:sa_ci,7"]);
    });

    it("names an organization's projects, one that's gone by its id", async () => {
      signedIn();
      usage(ORG_USAGE, { project: [orgRow(PROJECT, { requests: 9 }), orgRow("proj_gone", { requests: 8 })] });
      const { file, rows } = await saved(`/orgs/${ORG}/analytics/projects?${PERIOD}`, "Checkout assistant");
      expect(file).toBe("usage-project-2026-10-01-2026-10-14.csv");
      expect(rows).toEqual([`Checkout assistant,${PROJECT},9`, "proj_gone,proj_gone,8"]);
    });
  });

  it("opens the request logs for a key from a card too, and gives a phone's table its name whole", async () => {
    asPhone();
    signedIn();
    projectData({ keys: [apiKey()] });
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage(USAGE, { key: [usageRow({ key: "key_web", requests: 30 })] });
    const { user, router } = await renderApp(projectPath(`analytics/keys?${PERIOD}`));
    const table = await screen.findByRole("grid", { name: "Keys in the period" });
    await waitFor(() => expect(within(table).getByText("checkout-web")).toHaveClass("line-clamp-2"));
    await user.click(within(screen.getByRole("list", { name: "Share of requests" })).getByRole("button", { name: /checkout-web/ }));
    await waitFor(() => expect(router.state.location.pathname).toBe(projectPath("logs")));
    expect(router.state.location.search).toMatchObject({ key: "key_web", from: "2026-10-01", to: "2026-10-14" });
  });

  it("gives a phone's projects their names whole", async () => {
    asPhone();
    signedIn();
    usage(ORG_USAGE, { project: [orgRow(PROJECT, { requests: 9 })] });
    await renderApp(`/orgs/${ORG}/analytics/projects?${PERIOD}`);
    const table = await screen.findByRole("grid", { name: "Projects in the period" });
    await waitFor(() => expect(within(table).getByText("Checkout assistant")).toHaveClass("line-clamp-2"));
  });

  it("opens the request logs for a key from a project's keys", async () => {
    signedIn();
    projectData({ keys: [apiKey()] });
    on("GET", USAGE, () => ({ data: [usageRow({ key: "key_web", requests: 30 })] }));
    const { user, router } = await renderApp(projectPath("analytics/keys?period=today"));
    const table = await screen.findByRole("grid", { name: "Keys in the period" });
    expect(within(table).queryByRole("columnheader", { name: "Change" })).not.toBeInTheDocument();
    await user.click(await within(table).findByRole("row", { name: /checkout-web/ }));
    await waitFor(() => expect(router.state.location.search).toMatchObject({ key: "key_web" }));
    const { from, to } = router.state.location.search as { from?: string; to?: string };
    expect(from).toMatch(/^\d{4}-\d{2}-\d{2}$/);
    expect(to).toBe(from);
  });

  it("opens what changed the most in this period while it still has requests", async () => {
    signedIn();
    projectData({ models: [catalogueModel()] });
    usage(USAGE, { model: [usageRow({ key: "openai/gpt-5.4-mini", requests: 90 })] }, { model: [usageRow({ key: "openai/gpt-5.4-mini", requests: 30 })] });
    const { user, router } = await renderApp(projectPath(`analytics/models?${PERIOD}`));
    const moved = await waitFor(() => cell(/^Changed the most/));
    await user.click(await within(moved).findByRole("button", { name: /gpt-5\.4-mini/ }));
    await waitFor(() => expect(router.state.location.searchStr).toBe("?model=gpt-5.4-mini&provider=openai&from=2026-10-01&to=2026-10-14&utc=true"));
  });

  it("puts the busier of two models first where they used as many tokens", async () => {
    signedIn();
    projectData();
    usage(USAGE, {
      model: [usageRow({ key: "openai/gpt-quiet", requests: 10, input_tokens: 700 }), usageRow({ key: "openai/gpt-busy", requests: 20, input_tokens: 700 })],
    });
    await renderApp(projectPath(`analytics/models?${PERIOD}&metric=tokens`));
    const table = await screen.findByRole("grid", { name: "Models in the period" });
    await waitFor(() => expect(within(table).getAllByRole("row")[1]).toHaveTextContent("gpt-busy"));
    expect(within(table).getAllByRole("row")[2]).toHaveTextContent("gpt-quiet");
  });

  it("still shows the slowest hours when the kinds of failures couldn't load", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage(USAGE, THIS_PERIOD);
    on("GET", `${USAGE}/timeline`, ({ query }: { query: URLSearchParams }) =>
      query.get("group_by") === "error_kind"
        ? apiError(400, "invalid_request", "No.")
        : { data: [bucket("2026-10-12T22:00:00Z", { requests: 12, duration_p95_ms: 8_100 })] },
    );
    await renderApp(projectPath(`analytics/reliability?${PERIOD}`));
    const slowest = await screen.findByRole("list", { name: "Slowest hours, 95th percentile" });
    expect(await within(slowest).findByRole("button", { name: /12 Oct/ })).toBeInTheDocument();
    await waitFor(() => expect(screen.queryByRole("heading", { name: "Failures by kind" })).not.toBeInTheDocument());
  });

  it("opens a service account's requests from a project's members, in the period", async () => {
    signedIn();
    projectData({ accounts: [serviceAccount()] });
    on("GET", USAGE, () => ({ data: [usageRow({ key: "service_account:sa_deploy", requests: 30 })] }));
    const { user, router } = await renderApp(projectPath("analytics/members?from=2026-10-01&to=2026-10-14"));
    const table = await screen.findByRole("grid", { name: "Members in the period" });
    await user.click(await within(table).findByRole("row", { name: /ci-deploy/ }));
    await waitFor(() => expect(router.state.location.search).toEqual({ member: "sa:sa_deploy", from: "2026-10-01", to: "2026-10-14", utc: true }));
  });

  it("labels usage that reached no model, and goes back to the overview with the period", async () => {
    signedIn();
    projectData();
    on("GET", USAGE, ({ query }: { query: URLSearchParams }) => ({
      data: query.get("group_by") === "model" ? [usageRow({ key: "anthropic/", requests: 3 })] : [],
    }));
    const { user, router } = await renderApp(projectPath(`analytics/models?${PERIOD}`));
    const table = await screen.findByRole("grid", { name: "Models in the period" });
    expect(await within(table).findByText("No model")).toBeInTheDocument();
    await user.click(screen.getByRole("tab", { name: "Overview" }));
    await waitFor(() => expect(router.state.location.pathname).toBe(projectPath("analytics")));
    expect(router.state.location.search).toEqual({ from: "2026-10-01", to: "2026-10-14" });
  });

  it.each([
    ["a ranking", () => cell("Share of requests")],
    ["what changed the most", () => cell(/^Changed the most/)],
    ["the table", () => screen.getByRole("grid", { name: "Models in the period" })],
  ])("loads a view again from %s after it failed", async (_, place) => {
    signedIn();
    projectData();
    let fail = true;
    on("GET", USAGE, () => (fail ? apiError(500, "api_error", "ClickHouse is down.") : { data: [usageRow({ key: "openai/gpt-5.4-mini", requests: 7 })] }));
    const { user } = await renderApp(projectPath(`analytics/models?${PERIOD}`));
    // The table and each ranking says so: "No failed requests" would be a claim nobody checked.
    await waitFor(() => expect(screen.getAllByRole("button", { name: "Try again" })).toHaveLength(5));
    for (const claim of ["Nothing in this period", "No failed requests", "Nothing changed"]) expect(screen.queryByText(claim)).not.toBeInTheDocument();
    fail = false;
    await user.click(within(place()).getByRole("button", { name: "Try again" }));
    expect(await screen.findByRole("row", { name: /gpt-5\.4-mini/ })).toBeInTheDocument();
  });

  it("doesn't call everything stopped when only this period couldn't load", async () => {
    signedIn();
    projectData();
    on("GET", USAGE, ({ query }: { query: URLSearchParams }) =>
      query.get("from") === "2026-10-01"
        ? apiError(500, "api_error", "ClickHouse is down.")
        : { data: [usageRow({ key: "openai/gpt-5.4-mini", requests: 7 })] },
    );
    await renderApp(projectPath(`analytics/models?${PERIOD}`));
    await waitFor(() => expect(within(cell(/^Changed the most/)).getByRole("button", { name: "Try again" })).toBeInTheDocument());
    expect(screen.queryByText(/100%/)).not.toBeInTheDocument();
  });

  it("doesn't say nothing changed when only the period before couldn't load", async () => {
    signedIn();
    projectData();
    let fail = true;
    on("GET", USAGE, ({ query }: { query: URLSearchParams }) =>
      query.get("from") === "2026-10-01"
        ? { data: [usageRow({ key: "openai/gpt-5.4-mini", requests: 7 })] }
        : fail
          ? apiError(500, "api_error", "ClickHouse is down.")
          : { data: [usageRow({ key: "openai/gpt-5.4-mini", requests: 2 })] },
    );
    const { user } = await renderApp(projectPath(`analytics/models?${PERIOD}`));
    const retry = await screen.findByRole("button", { name: "Try again" });
    fail = false;
    await user.click(retry);
    await waitFor(() => expect(cell(/^Changed the most/)).toHaveTextContent("+5"));
  });

  it("calls a share under half a percent less than one, not none", async () => {
    signedIn();
    projectData();
    usage(USAGE, { model: [usageRow({ key: "openai/gpt-5.4-mini", requests: 999 }), usageRow({ key: "openai/gpt-5", requests: 1 })] });
    await renderApp(projectPath(`analytics/models?${PERIOD}`));
    const shares = await screen.findByRole("list", { name: "Share of requests" });
    await waitFor(() => expect(within(shares).getAllByRole("listitem")[1]).toHaveTextContent(/gpt-5<1%1$/));
    expect(within(screen.getByRole("grid", { name: "Models in the period" })).getAllByRole("row")[2]).toHaveTextContent("<1%");
  });

  it.each(["reliability", "efficiency"])("puts the %s cards' titles right under the page's title, for who moves by heading", async (view) => {
    signedIn({ projects: [project()] });
    usage(ORG_USAGE, { project: [orgRow(PROJECT, { requests: 30, errors: 3 })] });
    await renderApp(`/orgs/${ORG}/analytics/${view}?${PERIOD}`);
    await waitFor(() => expect(screen.getAllByRole("heading", { level: 2 }).length).toBeGreaterThan(1));
    // One level further down is only what a chart under a card's figure shows.
    expect(new Set(screen.getAllByRole("heading", { level: 3 }).map((h) => h.textContent))).toEqual(new Set(["Per day, UTC"]));
  });

  it("splits an organization's cost by project on its own view, naming a project that's gone by its id", async () => {
    signedIn();
    usage(ORG_USAGE, {
      project: [orgRow(PROJECT, { requests: 30, cost: "3" }), orgRow("proj_gone", { requests: 1, cost: "1" })],
    });
    on("GET", `${ORG_USAGE}/timeline`, { data: [] });
    await renderApp(`/orgs/${ORG}/analytics/efficiency?${PERIOD}`);

    expect(await screen.findByRole("list", { name: "Cost by project" })).toHaveTextContent(/Checkout assistant.*proj_gone/);
    expect(screen.queryByRole("heading", { name: "Failed requests" })).not.toBeInTheDocument();
  });

  it("shows a dash for the cache of a period without requests", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage(USAGE, {});
    on("GET", `${USAGE}/timeline`, { data: [] });
    await renderApp(projectPath(`analytics/efficiency?${PERIOD}`));

    await waitFor(() => expect(cell("Cache hit")).toHaveTextContent("—"));
    expect(cell("Tokens per request")).toHaveTextContent("0");
  });

  it("loads the failed requests again after their chart failed", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    let fail = true;
    on("GET", USAGE, () => (fail ? apiError(500, "api_error", "ClickHouse is down.") : { data: [usageRow({ key: "2026-10-13", requests: 40, errors: 4 })] }));
    on("GET", `${USAGE}/timeline`, { data: [] });
    const { user } = await renderApp(projectPath(`analytics/reliability?${PERIOD}`));

    const failed = await waitFor(() => cell("Failed requests"));
    expect(await within(failed).findByText("Couldn't load this chart")).toBeInTheDocument();
    expect(failed).toHaveTextContent(/^Failed requests—/);
    fail = false;
    await user.click(within(failed).getByRole("button", { name: "Try again" }));
    await waitFor(() => expect(failed).toHaveTextContent("10% of requests"));
  });

  it("shows a dash, not zero, for figures that couldn't load", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    on("GET", USAGE, () => apiError(500, "api_error", "ClickHouse is down."));
    on("GET", `${USAGE}/timeline`, { data: [] });
    await renderApp(projectPath(`analytics/efficiency?${PERIOD}`));
    await waitFor(() => expect(cell("Cost")).toHaveTextContent(/^Cost—/));
    expect(cell("Tokens per request")).toHaveTextContent(/^Tokens per request—/);
    expect(cell("Cache hit")).not.toHaveTextContent("input tokens from cache");
  });

  it("says when a project's view doesn't exist", async () => {
    signedIn();
    projectData();
    await renderApp(projectPath("analytics/routes"));
    expect(await screen.findByRole("heading", { level: 1, name: "Not found" })).toBeInTheDocument();
    expect(screen.getByText("This page doesn't exist")).toBeInTheDocument();
  });
});
