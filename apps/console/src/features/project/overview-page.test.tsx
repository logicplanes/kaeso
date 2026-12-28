import { act, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { UsageRow } from "~/api/generated/types";
import { queryClient } from "~/query";
import { atFixtureTime } from "~/test/clock";
import { ORG, OTHER_PROJECT, project, signedIn, whoAmI, without } from "~/test/fixtures";
import {
  apiKey,
  catalogueModel,
  externalSource,
  limit,
  listed,
  me,
  projectData,
  projectMember,
  projectPath,
  serviceAccount,
  usageRow,
} from "~/test/fixtures/project";
import { logRow } from "~/test/fixtures/project-logs";
import { auditEvent } from "~/test/fixtures/shell";
import { apiError, on, requests } from "~/test/network";
import { asPhone } from "~/test/phone";
import { renderApp } from "~/test/render";

const USAGE = "orgs/:org/projects/:project/usage";

function usage(byFrom: Record<string, UsageRow[]>, byGroup: Partial<Record<string, UsageRow[]>> = {}): void {
  on("GET", USAGE, ({ query }: { query: URLSearchParams }) => {
    const group = query.get("group_by") ?? "day";
    if (group !== "day") return { data: byGroup[group] ?? [] };
    return { data: byFrom[query.get("from") ?? ""] ?? [] };
  });
  on("GET", `${USAGE}/timeline`, { data: [] });
}

const metric = (name: string) => screen.getByRole("tab", { name: new RegExp(`^${name}`) });
const section = (title: string) => screen.getByRole("heading", { name: title }).closest("section") as HTMLElement;
const cell = (title: string) => screen.getByRole("link", { name: title }).closest("section") as HTMLElement;

describe("the project overview", () => {
  afterEach(() => vi.unstubAllGlobals());

  atFixtureTime();

  it("counts only the month's own days in its spend early in a month, and paces it by the last seven days", async () => {
    vi.setSystemTime(new Date("2026-11-03T12:00:00Z"));
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage({
      "2026-10-27": [
        usageRow({ key: "2026-10-28", cost: "7" }),
        usageRow({ key: "2026-11-01", cost: "1" }),
        usageRow({ key: "2026-11-02", cost: "2" }),
        usageRow({ key: "2026-11-03", cost: "0.5" }),
      ],
    });
    await renderApp(projectPath());

    await waitFor(() => expect(cell("November spend")).toHaveTextContent("$3.50"));
    // The figure counts the month, so Analytics opens on the month, whatever period the page shows.
    expect(screen.getByRole("link", { name: "November spend" })).toHaveAttribute(
      "href",
      `${projectPath("analytics")}?from=2026-11-01&to=2026-11-03&metric=cost`,
    );
    expect(cell("November spend")).toHaveTextContent("On pace for $43.00");
  });

  it("shows the last 14 days against the 14 before, and the last 7 days when asked", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage({
      "2026-10-02": [
        usageRow({ key: "2026-10-14", requests: 400, errors: 20, cost: "1.5", cache_read_tokens: 1000 }),
        usageRow({ key: "2026-10-15", requests: 1, errors: 0, cost: "0.1", cache_read_tokens: 0 }),
      ],
      "2026-09-18": [
        usageRow({ key: "2026-09-20", requests: 200, errors: 20, cost: "1", cache_read_tokens: 500 }),
        usageRow({ key: "2026-10-01", requests: 5000, errors: 0, cost: "9" }),
      ],
    });
    const { user } = await renderApp(projectPath());

    // Today still runs, so neither it nor the day it would be held against counts as a change.
    await waitFor(() => expect(metric("Requests")).toHaveTextContent(/^Requests401↑100%$/));
    expect(metric("Requests")).toHaveAccessibleDescription("↑100%: 2 Oct to 14 Oct against 18 Sep to 30 Sep: whole days only, without today");
    expect(metric("Cost")).toHaveTextContent(/^Cost\$1\.60↑50%$/);
    // A rate changes by points, never by a percentage of a percentage.
    expect(metric("Error rate")).toHaveTextContent(/^Error rate20 failed5%↓5 pt better$/);
    expect(screen.getByText("Previous 14 days", { selector: "li > span" })).toBeInTheDocument();
    expect(cell("Cache hit")).toHaveTextContent("33%");
    const chart = () => screen.getByRole("link", { name: "Per day, UTC" });
    expect(chart()).toHaveAttribute("href", `${projectPath("analytics")}?from=2026-10-02&to=2026-10-15&metric=requests`);

    await user.click(metric("Tokens"));
    expect(chart()).toHaveAttribute("href", `${projectPath("analytics")}?from=2026-10-02&to=2026-10-15&metric=tokens`);
    await user.click(metric("Requests"));

    await user.click(screen.getByRole("radio", { name: "7d" }));
    await waitFor(() => expect(requests("GET", USAGE).map((r) => r.query.get("from"))).toContain("2026-10-09"));
    expect(chart()).toHaveAttribute("href", `${projectPath("analytics")}?period=7d&metric=requests`);
    expect(screen.queryByRole("heading", { name: "Activity" })).not.toBeInTheDocument();
    expect(screen.queryByRole("link", { name: "Open analytics" })).not.toBeInTheDocument();
  });

  it("says that a project is too new to compare, however steady it is", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    // Sixteen days old: two days of the fourteen before, all of the fourteen now.
    on("GET", `${USAGE}/span`, { first_day: "2026-09-30", last_day: "2026-10-15" });
    usage({
      "2026-10-02": [usageRow({ key: "2026-10-14", requests: 1300 })],
      "2026-09-18": [usageRow({ key: "2026-09-30", requests: 200 })],
    });
    await renderApp(projectPath());
    await waitFor(() => expect(metric("Requests")).toHaveAccessibleDescription("Too new to compare"));
    expect(metric("Requests")).toHaveTextContent(/^Requests1,300$/);
  });

  it("keeps the period and figure in the address, and remembers them for this person on both overviews", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage({});
    window.localStorage.setItem("kaeso:overview", JSON.stringify({ usr_someone: { period: "7d", metric: "tokens" } }));
    const { user, router, unmount } = await renderApp(projectPath());
    expect(await screen.findByRole("radio", { name: "14d" })).toBeChecked();
    await user.click(screen.getByRole("radio", { name: "30d" }));
    await waitFor(() => expect(router.state.location.search).toEqual({ period: "30d", metric: "requests" }));
    await user.click(metric("Cost"));
    await waitFor(() => expect(router.state.location.search).toEqual({ period: "30d", metric: "cost" }));
    unmount();

    const again = await renderApp(projectPath());
    expect(await screen.findByRole("radio", { name: "30d" })).toBeChecked();
    expect(metric("Cost")).toHaveAttribute("aria-selected", "true");
    await waitFor(() => expect(again.router.state.location.search).toEqual({ period: "30d", metric: "cost" }));
    again.unmount();

    // An address someone was sent says more than what they chose before.
    await renderApp(`${projectPath()}?period=7d&metric=errors`);
    expect(await screen.findByRole("radio", { name: "7d" })).toBeChecked();
    expect(metric("Error rate")).toHaveAttribute("aria-selected", "true");
  });

  /** The chart as people see it: a plain plate while days are missing, never a line for them. */
  const chart = () => {
    const figure = screen.queryByRole("figure", { name: "Requests" });
    if (figure && !figure.hasAttribute("aria-busy")) return "drawn";
    return !figure || figure.querySelector(".animate-skeleton") ? "plate" : "drawn faintly";
  };

  /** Days of the last 14 and their 14 before; everything of the last 30 waits for `answer`. */
  function longerPeriodWaits(): { answer: () => void } {
    const waiting: (() => void)[] = [];
    let open = false;
    on("GET", USAGE, ({ query }: { query: URLSearchParams }) => {
      const model = query.get("group_by") === "model";
      const row = (day: string, requests: number) => ({ data: [usageRow({ key: model ? "anthropic/claude-sonnet-4-5" : day, requests })] });
      const from = query.get("from");
      if (from === "2026-10-02") return row("2026-10-14", 300);
      if (from === "2026-09-18") return row("2026-09-20", 200);
      const late = from === "2026-09-16" ? row("2026-09-17", 900) : row("2026-08-20", 600);
      return open ? late : new Promise((resolve) => waiting.push(() => resolve(late)));
    });
    return {
      answer: () => {
        open = true;
        waiting.splice(0).forEach((go) => go());
      },
    };
  }

  it("changes to another period as a whole, and never shows a figure under another period's name", async () => {
    signedIn();
    projectData({ models: [catalogueModel()] });
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    const { answer } = longerPeriodWaits();
    const { user } = await renderApp(projectPath());
    const glance = screen.getByRole("group", { name: "This project at a glance" });
    expect(await screen.findByText("Previous 14 days", { selector: "li > span" })).toBeInTheDocument();
    expect(metric("Requests")).toHaveTextContent(/^Requests300↑50%$/);
    const seen = new Set<string>();
    const look = () => {
      const legend = screen.queryByText(/^Previous \d+ days$/, { selector: "li > span" })?.textContent ?? "none";
      seen.add(`${/\d+/.exec(metric("Requests").textContent ?? "")?.[0] ?? "nothing"} beside ${legend}`);
    };
    const watch = new MutationObserver(look);
    watch.observe(glance, { childList: true, subtree: true, characterData: true, attributes: true });
    await user.click(screen.getByRole("radio", { name: "30d" }));
    // At once the choice shows and the page steps back; it is still the page of the 14 days, with their name.
    expect(screen.getByRole("radio", { name: "30d" })).toBeChecked();
    expect(glance).toHaveAttribute("aria-busy", "true");
    expect(metric("Requests")).toHaveTextContent("300");
    // A slow answer isn't waited for with the old figures: placeholders take their place, and no line is drawn.
    await waitFor(() => expect(metric("Requests")).toHaveTextContent(/^Requests$/));
    expect(chart()).toBe("plate");
    expect(await screen.findByRole("list", { name: "Models" })).toHaveAttribute("aria-busy", "true");
    act(answer);
    await waitFor(() => expect(metric("Requests")).toHaveTextContent(/^Requests900↑50%$/));
    expect(await screen.findByText("Previous 30 days", { selector: "li > span" })).toBeInTheDocument();
    watch.disconnect();
    expect([...seen].sort()).toEqual(["300 beside Previous 14 days", "900 beside Previous 30 days", "nothing beside none"]);
  });

  it("goes straight from one period to the next when the answer is quick", async () => {
    signedIn();
    projectData({ models: [catalogueModel()] });
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    const { answer } = longerPeriodWaits();
    const { user } = await renderApp(projectPath());
    await waitFor(() => expect(metric("Requests")).toHaveTextContent(/^Requests300↑50%$/));
    act(answer);
    let bare = false;
    const watch = new MutationObserver(() => (bare ||= metric("Requests").textContent === "Requests"));
    watch.observe(metric("Requests"), { childList: true, subtree: true, characterData: true });
    await user.click(screen.getByRole("radio", { name: "30d" }));
    await waitFor(() => expect(metric("Requests")).toHaveTextContent(/^Requests900↑50%$/));
    watch.disconnect();
    expect(bare).toBe(false);
  });

  it("draws its curve once, with the days before that set its scale, unless they take too long", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    let answer: () => void = () => undefined;
    on("GET", USAGE, ({ query }: { query: URLSearchParams }) =>
      query.get("from") === "2026-09-18"
        ? new Promise((resolve) => (answer = () => resolve({ data: [usageRow({ key: "2026-09-20", requests: 6_000 })] })))
        : { data: [usageRow({ key: "2026-10-14", requests: 4_000 })] },
    );
    await renderApp(projectPath());
    await waitFor(() => expect(metric("Requests")).toHaveTextContent(/^Requests4,000$/));
    expect(chart()).toBe("plate");
    // Two seconds are the most it waits.
    await waitFor(() => expect(chart()).toBe("drawn"));
    expect(screen.queryByText("Previous 14 days", { selector: "li > span" })).not.toBeInTheDocument();
    act(() => answer());
    expect(await screen.findByText("Previous 14 days", { selector: "li > span" })).toBeInTheDocument();
  });

  it("counts and lists the keys the page behind opens on, not those switched off", async () => {
    signedIn();
    projectData({ keys: [apiKey(), apiKey({ id: "key_off", name: "old-batch", state: "disabled" })] });
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage({});
    const { unmount } = await renderApp(projectPath());
    // One key is not "All 1".
    await waitFor(() => expect(within(section("API keys")).getByRole("link", { name: "See all" })).toHaveTextContent("See all"));
    expect(screen.getByRole("list", { name: "API keys" })).not.toHaveTextContent("old-batch");
    unmount();

    queryClient.clear();
    projectData({ keys: [apiKey({ state: "disabled" })] });
    await renderApp(projectPath());
    expect(await screen.findByText("No active API key")).toBeInTheDocument();
    expect(screen.queryByText(/^No API key yet/)).not.toBeInTheDocument();
  });

  it("says that nothing was read, not that nothing was asked, where requests had no input tokens", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage({ "2026-10-02": [usageRow({ key: "2026-10-14", requests: 5, input_tokens: 0, cache_read_tokens: 0, cache_write_tokens: 0 })] });
    await renderApp(projectPath());
    await waitFor(() => expect(cell("Cache hit")).toHaveTextContent(/^Cache hit—No input tokens in this period$/));
  });

  it("asks for the newest requests of the last 30 days only", async () => {
    signedIn();
    projectData();
    usage({});
    on("GET", "orgs/:org/projects/:project/logs", listed([logRow()]));
    await renderApp(projectPath());
    await screen.findByRole("list", { name: "Latest requests" });
    const from = requests("GET", "orgs/:org/projects/:project/logs")[0]?.query.get("from") ?? "";
    expect(Math.round((Date.now() - Date.parse(from)) / 86_400_000)).toBe(30);
  });

  it("puts its cards' titles right under the page's own", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage({});
    await renderApp(projectPath());
    expect(await screen.findByRole("heading", { name: "Limits", level: 2 })).toBeInTheDocument();
    expect(screen.queryByRole("heading", { level: 3 })).not.toBeInTheDocument();
  });

  it("moves through the figures with the arrow keys, and shows the days as a table", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage({ "2026-10-02": [usageRow({ key: "2026-10-14", requests: 40, cost: "1.5" })] });
    const { user } = await renderApp(projectPath());
    await waitFor(() => expect(metric("Requests")).toHaveTextContent("40"));
    act(() => metric("Requests").focus());
    await user.keyboard("{ArrowRight}{ArrowRight}");
    expect(metric("Cost")).toHaveFocus();
    expect(metric("Cost")).toHaveAttribute("aria-selected", "true");
    await user.keyboard("{End}");
    expect(metric("Error rate")).toHaveFocus();
    await user.click(await screen.findByRole("button", { name: "View as table" }));
    expect(await screen.findByRole("region", { name: "Error rate, table" })).toHaveTextContent("14 Oct");
    await user.click(screen.getByRole("button", { name: "View as chart" }));
    expect(screen.queryByRole("region", { name: "Error rate, table" })).not.toBeInTheDocument();
  });

  it.each([
    ["models", { models: [], keys: [] }, "Add the first models", "Add models", `${projectPath("models")}?add=true`],
    ["a key", { models: [catalogueModel()], keys: [] }, "Create an API key", "Create key", `${projectPath("keys")}?create=true`],
    [
      "its first request",
      { models: [catalogueModel()], keys: [apiKey({ last_used_at: null })] },
      "Send the first request",
      "Open playground",
      projectPath("playground"),
    ],
  ])("leads a new project to %s, one step at a time", async (_, data, title, action, href) => {
    signedIn();
    projectData(data);
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    on("GET", `${USAGE}/span`, { first_day: null, last_day: null });
    usage({});
    await renderApp(projectPath());
    expect(await screen.findByRole("heading", { name: title })).toBeInTheDocument();
    expect(within(cell("Per day, UTC")).getAllByRole("heading")).toHaveLength(2);
    expect(within(cell("Per day, UTC")).getByRole("link", { name: action })).toHaveAttribute("href", href);
    expect(await screen.findByText("No requests yet; they show here as they arrive")).toBeInTheDocument();
  });

  it("shows the first request as a command with the project's address and its first text model", async () => {
    signedIn({ session: { ...whoAmI(), api_url: "https://api.example.com" } });
    const base = catalogueModel();
    const embeds = catalogueModel({ id: "cm_embed", model_id: "text-embedding-3-small", effective: { ...base.effective, output_modalities: ["embedding"] } });
    projectData({ models: [embeds, base], keys: [apiKey({ last_used_at: null })] });
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    on("GET", `${USAGE}/span`, { first_day: null, last_day: null });
    usage({});
    await renderApp(projectPath());
    expect(await screen.findByText("Run this with your key in KAESO_API_KEY, or try a model in the playground.")).toBeInTheDocument();
    const shown = cell("Per day, UTC");
    expect(shown).toHaveTextContent("curl https://api.example.com/v1/responses");
    expect(shown).toHaveTextContent('"model": "claude-sonnet-4-5"');
  });

  it("shows who may not use the playground only the command, with the model there is", async () => {
    signedIn({ projectRights: without("playground.use") });
    const base = catalogueModel();
    const embeds = catalogueModel({ id: "cm_embed", model_id: "text-embedding-3-small", effective: { ...base.effective, output_modalities: ["embedding"] } });
    projectData({ models: [embeds], keys: [apiKey({ last_used_at: null })] });
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    on("GET", `${USAGE}/span`, { first_day: null, last_day: null });
    usage({});
    await renderApp(projectPath());
    expect(await screen.findByText("Run this with your key in KAESO_API_KEY.")).toBeInTheDocument();
    expect(cell("Per day, UTC")).toHaveTextContent('"model": "text-embedding-3-small"');
    expect(screen.queryByRole("link", { name: "Open playground" })).not.toBeInTheDocument();
  });

  it("keeps asking for the first models after a request failed without any", async () => {
    signedIn();
    projectData({ models: [], keys: [apiKey()] });
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage({ "2026-10-02": [usageRow({ key: "2026-10-14", requests: 1, errors: 1 })] });
    await renderApp(projectPath());
    expect(await screen.findByRole("heading", { name: "Add the first models" })).toBeInTheDocument();
    expect(metric("Requests")).toHaveTextContent("1");
  });

  it("shows the days of a project without models whose requests a source counts", async () => {
    signedIn();
    projectData({ models: [], keys: [] });
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage({ "2026-10-02": [usageRow({ key: "2026-10-14", requests: 40, errors: 1 })] });
    await renderApp(projectPath());
    await waitFor(() => expect(metric("Requests")).toHaveTextContent("40"));
    expect(screen.queryByRole("heading", { name: "Add the first models" })).not.toBeInTheDocument();
  });

  it("never draws rows for models and keys a new project doesn't have", async () => {
    signedIn();
    projectData();
    usage({});
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    const late = () => new Promise((resolve) => setTimeout(() => resolve(listed([])), 1_000));
    on("GET", "orgs/:org/projects/:project/models", late);
    on("GET", "orgs/:org/projects/:project/keys", late);
    let rows = false;
    const watch = new MutationObserver(() => (rows ||= !!document.querySelector('ol[aria-label="Models"][aria-busy], ol[aria-label="API keys"][aria-busy]')));
    watch.observe(document.body, { childList: true, subtree: true });
    await renderApp(projectPath());
    expect(await screen.findByText("No models yet; apps may call only the ones listed here")).toBeInTheDocument();
    watch.disconnect();
    expect(rows).toBe(false);
  });

  it("asks nothing of a project that only rests", async () => {
    signedIn();
    projectData({ models: [catalogueModel()], keys: [apiKey({ last_used_at: null })] });
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage({});
    await renderApp(projectPath());
    const chart = await waitFor(() => cell("Per day, UTC"));
    expect(await within(chart).findByText("No requests in this period")).toBeInTheDocument();
    expect(within(chart).queryByRole("link", { name: "Open playground" })).not.toBeInTheDocument();
    // The list goes back 30 days, so what came before is no reason to say that nothing ever did.
    expect(await screen.findByText("No requests in the last 30 days")).toBeInTheDocument();
    expect(screen.queryByText(/^No requests yet/)).not.toBeInTheDocument();
  });

  it("keeps a period that couldn't load at a dash while it asks again, never with the rows of the one before", async () => {
    signedIn();
    projectData({ models: [catalogueModel()] });
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    const answers: (() => void)[] = [];
    let waits = false;
    on("GET", USAGE, ({ query }: { query: URLSearchParams }) => {
      const key = query.get("group_by") === "model" ? "anthropic/claude-sonnet-4-5" : "2026-10-14";
      if (query.get("from") !== "2026-10-09") return { data: [usageRow({ key, requests: 10 })] };
      if (!waits) return apiError(500, "api_error", "Down.");
      return new Promise((resolve) => answers.push(() => resolve({ data: [usageRow({ key, requests: 7 })] })));
    });
    const { user } = await renderApp(projectPath());
    const model = async () => within(await screen.findByRole("list", { name: "Models" })).findByRole("link");
    await waitFor(async () => expect(await model()).toHaveTextContent(/100%$/));
    await user.click(screen.getByRole("radio", { name: "7d" }));
    const dashes = async () => {
      expect(metric("Requests")).toHaveTextContent(/^Requests—$/);
      expect(await model()).toHaveTextContent(/—$/);
      expect(screen.getByRole("group", { name: "This project at a glance" })).not.toHaveAttribute("aria-busy");
    };
    await waitFor(dashes);

    waits = true;
    act(() => void queryClient.refetchQueries({ type: "active" }));
    await waitFor(() => expect(answers).toHaveLength(2));
    await dashes();
    act(() => answers.forEach((answer) => answer()));
    await waitFor(() => expect(metric("Requests")).toHaveTextContent(/^Requests7$/));
  });

  it("falls back to its own period and figure where the address names ones that don't exist", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage({});
    await renderApp(`${projectPath()}?period=90d&metric=tools`);
    expect(await screen.findByRole("radio", { name: "14d" })).toBeChecked();
    expect(metric("Requests")).toHaveAttribute("aria-selected", "true");
  });

  it("shows the requests where a link asks for a cost the person can't see", async () => {
    signedIn({ projectRights: without("costs.view") });
    projectData();
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage({});
    await renderApp(`${projectPath()}?metric=cost`);
    expect(await screen.findByRole("tab", { name: /^Requests/ })).toHaveAttribute("aria-selected", "true");
    expect(screen.queryByRole("tab", { name: /^Cost/ })).not.toBeInTheDocument();
  });

  it("never shows one project's figures under another's name while the other's load", async () => {
    signedIn({ projects: [project(), project({ id: OTHER_PROJECT, name: "Support triage" })] });
    projectData();
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    on("GET", USAGE, ({ params }: { params: Record<string, string> }) =>
      params.project === OTHER_PROJECT ? new Promise(() => {}) : { data: [usageRow({ key: "2026-10-14", requests: 4321 })] },
    );
    const { router } = await renderApp(projectPath());
    await waitFor(() => expect(metric("Requests")).toHaveTextContent("4,321"));
    await act(() => router.navigate({ href: `/orgs/${ORG}/projects/${OTHER_PROJECT}` }));
    await waitFor(() => expect(requests("GET", USAGE).some((r) => r.params.project === OTHER_PROJECT)).toBe(true));
    expect(metric("Requests")).toHaveTextContent(/^Requests$/);
  });

  it("offers a key to someone who may only create them for others", async () => {
    signedIn({ projectRights: without("keys.own.create") });
    projectData({ models: [catalogueModel()] });
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    on("GET", `${USAGE}/span`, { first_day: null, last_day: null });
    usage({});
    await renderApp(projectPath());
    expect(await screen.findByRole("heading", { name: "Create an API key" })).toBeInTheDocument();
    // The chart and the empty card of the keys lead to the same step.
    await waitFor(() => expect(screen.getAllByRole("link", { name: "Create key" })).toHaveLength(2));
    for (const link of screen.getAllByRole("link", { name: "Create key" })) expect(link).toHaveAttribute("href", `${projectPath("keys")}?create=true`);
  });

  it("ranks the models by how many of their requests failed, in numbers, beside the error rate", async () => {
    signedIn();
    projectData({ models: [catalogueModel(), catalogueModel({ id: "cm_mini", provider: "openai", model_id: "gpt-5.4-mini" })] });
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage(
      {},
      {
        model: [
          usageRow({ key: "anthropic/claude-sonnet-4-5", requests: 900, errors: 2 }),
          usageRow({ key: "openai/gpt-5.4-mini", requests: 100, errors: 40 }),
        ],
      },
    );
    await renderApp(`${projectPath()}?metric=errors`);
    const models = await screen.findByRole("list", { name: "Models" });
    await waitFor(() => expect(within(models).getAllByRole("link")[0]).toHaveTextContent(/gpt-5\.4-mini.*40$/));
    expect(within(models).getAllByRole("link")[1]).toHaveTextContent(/2$/);
  });

  it("still charts the days before when the period itself had no requests", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage({ "2026-09-18": [usageRow({ key: "2026-09-20", requests: 20 })] });
    await renderApp(projectPath());
    expect(await screen.findByText("Previous 14 days", { selector: "li > span" })).toBeInTheDocument();
    expect(within(cell("Per day, UTC")).queryByText("No requests in this period")).not.toBeInTheDocument();
  });

  it("counts the requests the cost leaves out because no price covers them", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage({ "2026-10-02": [usageRow({ key: "2026-10-14", requests: 40, cost: "1.5", unpriced: 2 })] });
    await renderApp(projectPath());

    await waitFor(() => expect(metric("Cost")).toHaveTextContent(/^Cost2 without a price\$1\.50$/));
  });

  it("loads the days again after their chart failed", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    let fail = true;
    on("GET", USAGE, () => (fail ? apiError(500, "api_error", "ClickHouse is down.") : { data: [usageRow({ key: "2026-10-14", requests: 40 })] }));
    on("GET", `${USAGE}/timeline`, { data: [] });
    const { user } = await renderApp(projectPath());

    const chart = await waitFor(() => cell("Per day, UTC"));
    expect(await within(chart).findByText("Couldn't load this chart")).toBeInTheDocument();
    fail = false;
    await user.click(within(chart).getByRole("button", { name: "Try again" }));
    await waitFor(() => expect(metric("Requests")).toHaveTextContent(/^Requests40$/));
  });

  it("lists the latest requests with their models and keys, and opens one in the request logs", async () => {
    signedIn();
    projectData({ keys: [apiKey()] });
    usage({});
    on("GET", "orgs/:org/projects/:project/logs", listed([logRow()]));
    const { user, router } = await renderApp(projectPath());

    const latest = await screen.findByRole("list", { name: "Latest requests" });
    const row = await within(latest).findByRole("link", { name: /checkout-web/ });
    expect(row).toHaveTextContent("200");
    expect(row).toHaveTextContent("gpt-5.4-mini");
    expect(row).toHaveTextContent("2 min ago");
    expect(row).toHaveTextContent("1.3 s");
    expect(requests("GET", "orgs/:org/projects/:project/sources")).toHaveLength(0);
    await user.click(row);
    await waitFor(() => expect(router.state.location.searchStr).toBe("?log=req_0001"));
    expect(router.state.location.pathname).toBe(projectPath("logs"));
    // It polls every few seconds, so it asks only for the rows it shows.
    const asked = requests("GET", "orgs/:org/projects/:project/logs").map((r) => r.query.get("limit"));
    expect(asked[0]).toBe("7");
  });

  it("on a phone, keeps the days shown behind one button in the bar, and leads from the budget to where it is raised", async () => {
    asPhone();
    signedIn();
    projectData({ limits: [limit({ id: "lim_spend", kind: "spend_budget", period: "month", amount: "110", used: "105" })] });
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage({});
    const { user, router } = await renderApp(projectPath());
    expect(await screen.findByRole("link", { name: "Spend budget" })).toHaveAttribute("href", projectPath("limits"));
    await user.click(screen.getByRole("button", { name: "14d, Days shown" }));
    await user.click(await screen.findByRole("menuitemradio", { name: "Last 30 days" }));
    expect(await screen.findByRole("button", { name: "30d, Days shown" })).toBeInTheDocument();
    expect(router.state.location.searchStr).toContain("30");
    await waitFor(() => expect(screen.queryByRole("menu")).not.toBeInTheDocument());
  });

  it("on a phone, writes figures in the millions short instead of cutting them", async () => {
    vi.stubGlobal("matchMedia", (query: string) => ({
      matches: query === "(max-width: 639px)",
      media: query,
      addEventListener() {},
      removeEventListener() {},
    }));
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage({ "2026-10-02": [usageRow({ key: "2026-10-14", requests: 2_309_711_508, cost: "4306324.81" })] });
    await renderApp(projectPath());
    await waitFor(() => expect(metric("Requests")).toHaveTextContent(/^Requests2\.31B$/));
    expect(metric("Cost")).toHaveTextContent(/^Cost\$4,306,325$/);
  });

  it("on a phone, gives the latest requests' models the room their keys and durations took", async () => {
    vi.stubGlobal("matchMedia", (query: string) => ({
      matches: query === "(max-width: 639px)",
      media: query,
      addEventListener() {},
      removeEventListener() {},
    }));
    signedIn();
    projectData({ keys: [apiKey()], sources: [externalSource()] });
    usage({});
    on(
      "GET",
      "orgs/:org/projects/:project/logs",
      listed([
        logRow(),
        logRow({ id: "req_seen", source: "observed", source_id: "src_claude", key_id: null, provider: "anthropic", model: "claude-opus-5-5" }),
      ]),
    );
    await renderApp(projectPath());

    const latest = await screen.findByRole("list", { name: "Latest requests" });
    const row = await within(latest).findByRole("link", { name: /gpt-5\.4-mini/ });
    expect(row).toHaveTextContent("2 min ago");
    expect(row).not.toHaveTextContent("1.3 s");
    expect(row).not.toHaveTextContent("checkout-web");
    expect(await within(latest).findByRole("link", { name: /claude-opus-5-5/ })).not.toHaveTextContent("Claude Code");
    expect(requests("GET", "orgs/:org/projects/:project/sources")).toHaveLength(0);
  });

  it("ranks the models only once the period's requests are in, so they don't reorder after they're drawn", async () => {
    signedIn();
    projectData({ models: [catalogueModel(), catalogueModel({ id: "cm_mini", provider: "openai", model_id: "gpt-5.4-mini" })] });
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    const held: ((rows: unknown) => void)[] = [];
    on("GET", USAGE, ({ query }: { query: URLSearchParams }) => (query.get("group_by") === "model" ? new Promise((r) => held.push(r)) : { data: [] }));
    on("GET", `${USAGE}/timeline`, { data: [] });
    await renderApp(projectPath());
    await waitFor(() => expect(held.length).toBeGreaterThan(0));
    expect(await screen.findByRole("list", { name: "Models" })).toHaveAttribute("aria-busy", "true");
    expect(within(screen.getByRole("list", { name: "Models" })).queryAllByRole("link")).toHaveLength(0);
    held.splice(0).forEach((r) => r({ data: [usageRow({ key: "openai/gpt-5.4-mini", requests: 30 })] }));
    await waitFor(() => expect(within(screen.getByRole("list", { name: "Models" })).getAllByRole("link")[0]).toHaveTextContent("gpt-5.4-mini"));
  });

  it("shows the project's limits, its models by use, its keys by last use and its members", async () => {
    signedIn();
    projectData({
      limits: [limit()],
      models: [
        catalogueModel(),
        catalogueModel({ id: "cm_mini", provider: "openai", model_id: "gpt-5.4-mini" }),
        catalogueModel({ id: "cm_b", provider: "openai", model_id: "b-model", effective: { ...catalogueModel().effective, display_name: "b-model" } }),
        catalogueModel({ id: "cm_a", provider: "openai", model_id: "a-model", effective: { ...catalogueModel().effective, display_name: "a-model" } }),
      ],
      keys: [
        apiKey({ id: "key_old", name: "old-batch", last_used_at: null }),
        apiKey({ last_used_at: "2026-10-15T11:00:00Z" }),
        apiKey({ id: "key_idle", name: "idle", last_used_at: null }),
      ],
      members: [projectMember()],
    });
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage({}, { model: [usageRow({ key: "openai/gpt-5.4-mini", requests: 30 }), usageRow({ key: "anthropic/claude-sonnet-4-5", requests: 10 })] });
    await renderApp(projectPath());

    const models = await screen.findByRole("list", { name: "Models" });
    await waitFor(() => expect(within(models).getAllByRole("link")[0]).toHaveTextContent("75%"));
    expect(within(models).getAllByRole("link")[0]).toHaveTextContent("gpt-5.4-mini");
    expect(
      within(models)
        .getAllByRole("link")
        .map((b) => b.textContent),
    ).toEqual([
      expect.stringContaining("gpt-5.4-mini"),
      expect.stringContaining("Claude Sonnet 4.5"),
      expect.stringContaining("a-model"),
      expect.stringContaining("b-model"),
    ]);
    const keys = screen.getByRole("list", { name: "API keys" });
    expect(within(keys).getAllByRole("link")[0]).toHaveTextContent("checkout-web");
    expect(await screen.findByRole("list", { name: "Members" })).toHaveTextContent("Developer");
    const limits = screen.getByRole("heading", { name: "Limits" }).closest("section") as HTMLElement;
    expect(screen.getAllByText("Hard")).toHaveLength(1);
    expect(limits).toHaveTextContent("No other project limits. Keys and members can still have their own.");
    expect(within(limits).getByRole("link", { name: "Add limit" })).toHaveAttribute("href", `${projectPath("limits")}?add=true`);
    for (const [title, words, page] of [
      ["Models by requests", "All 4", "models"],
      ["API keys", "All 3", "keys"],
      ["Members", "See all", "members"],
    ] as const) {
      const link = within(section(title)).getByRole("link", { name: words });
      expect(link).toHaveAttribute("href", projectPath(page));
      expect(link, "a cell's link reads quieter than the cell's title").toHaveClass("text-fg-secondary");
    }
  });

  it("draws the spend budget once, beside the month's spend, and leaves it out of the limits", async () => {
    signedIn();
    projectData({
      limits: [
        limit({ id: "lim_spend", kind: "spend_budget", period: "month", amount: "110", used: "71.45" }),
        limit({ id: "lim_rate", kind: "request_rate", period: "minute", amount: "600", used: "12" }),
      ],
    });
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage({});
    await renderApp(projectPath());
    const limits = (await screen.findByRole("heading", { name: "Limits" })).closest("section") as HTMLElement;
    await waitFor(() => expect(limits).toHaveTextContent("12 of 600"));
    expect(limits).not.toHaveTextContent("Spend budget");
    expect(screen.getAllByText("Spend budget")).toHaveLength(1);
  });

  it("keeps a daily spend budget under the limits, since the month's spend draws only the month's budget", async () => {
    signedIn();
    projectData({
      limits: [
        limit({ id: "lim_month", kind: "spend_budget", period: "month", amount: "110", used: "71.45" }),
        limit({ id: "lim_day", kind: "spend_budget", period: "day", amount: "9", used: "2" }),
      ],
    });
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage({});
    await renderApp(projectPath());
    const limits = (await screen.findByRole("heading", { name: "Limits" })).closest("section") as HTMLElement;
    await waitFor(() => expect(limits).toHaveTextContent("Spend budget"));
    expect(screen.getAllByText("Spend budget")).toHaveLength(2);
  });

  it("draws a budget beside the month's spend only when it counts the same money over the same month", async () => {
    signedIn();
    projectData({
      limits: [
        limit({ id: "lim_day", kind: "spend_budget", period: "day", amount: "9", used: "2" }),
        limit({ id: "lim_rolling", kind: "spend_budget", period: "day", rolling: 30, amount: "80", used: "20" }),
        limit({ id: "lim_mid", kind: "spend_budget", period: "month", reset_day: 15, window_start: "2026-10-15T00:00:00Z", amount: "100", used: "30" }),
        limit({ id: "lim_scoped", kind: "spend_budget", period: "month", models: ["openai/gpt-6-sol"], amount: "40", used: "10" }),
        limit({ id: "lim_nine", kind: "spend_budget", period: "month", reset_hour: 9, window_start: "2026-10-01T09:00:00Z", amount: "60", used: "15" }),
        limit({ id: "lim_berlin", kind: "spend_budget", period: "month", window_start: "2026-09-30T22:00:00Z", amount: "70", used: "16" }),
      ],
    });
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage({});
    await renderApp(projectPath());
    const limits = (await screen.findByRole("heading", { name: "Limits" })).closest("section") as HTMLElement;
    await waitFor(() => expect(within(limits).getAllByText("Spend budget")).toHaveLength(6));
    expect(screen.getAllByText("Spend budget")).toHaveLength(6);
  });

  it("keeps the month's budget under the limits for someone who can't see costs, since no month's spend is drawn", async () => {
    signedIn({ projectRights: without("costs.view") });
    projectData({ limits: [limit({ id: "lim_spend", kind: "spend_budget", period: "month", amount: "110", used: "71.45" })] });
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage({});
    await renderApp(projectPath());
    const limits = (await screen.findByRole("heading", { name: "Limits" })).closest("section") as HTMLElement;
    await waitFor(() => expect(within(limits).getByText("Spend budget")).toBeInTheDocument());
    expect(screen.getAllByText("Spend budget")).toHaveLength(1);
  });

  it("says there are no other project limits when the spend budget above is the only one, rather than none at all", async () => {
    signedIn();
    projectData({ limits: [limit({ id: "lim_spend", kind: "spend_budget", period: "month", amount: "110", used: "71.45" })] });
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage({});
    await renderApp(projectPath());
    const limits = (await screen.findByRole("heading", { name: "Limits" })).closest("section") as HTMLElement;
    await waitFor(() => expect(limits).toHaveTextContent("No other project limits. Keys and members can still have their own."));
  });

  it("words every kind of limit by its window", async () => {
    signedIn();
    projectData({
      limits: [
        limit({ id: "lim_rate", kind: "request_rate", period: "minute", amount: "600", used: "12", hard: false }),
        limit({ id: "lim_tokens", kind: "token_budget", period: "day", amount: "1000000", used: null, resets_at: null }),
      ],
    });
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage({});
    await renderApp(projectPath());
    const limits = (await screen.findByRole("heading", { name: "Limits" })).closest("section") as HTMLElement;
    await waitFor(() => expect(limits).toHaveTextContent("Over the last minute"));
    expect(limits).toHaveTextContent("12 of 600");
    expect(within(limits).getByText("0 of 1M")).toHaveAttribute("aria-hidden", "true");
    expect(within(limits).getByText("0 of 1,000,000")).toBeInTheDocument();
    expect(limits).toHaveTextContent("Never resets");
  });

  it("says when there are no limits, and when the latest requests couldn't load", async () => {
    signedIn();
    projectData();
    usage({});
    on("GET", "orgs/:org/projects/:project/logs", () => apiError(500, "api_error", "The log store is down."));
    await renderApp(projectPath());
    expect(await screen.findByText("No project limits. Keys and members can still have their own.")).toBeInTheDocument();
    const failed = await screen.findByText("The latest requests couldn't load");
    expect(within(failed.closest("[role=alert]") as HTMLElement).getByRole("button", { name: "Try again" })).toBeInTheDocument();
  });

  it("says why the limits couldn't load when no notification did", async () => {
    signedIn();
    projectData();
    usage({});
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    on("GET", "orgs/:org/projects/:project/limits", () => apiError(404, "not_found", "This project's limits are gone."));
    await renderApp(projectPath());
    expect(await screen.findByText("This project's limits are gone.")).toBeInTheDocument();
  });

  it("names requests from the playground, from keys it doesn't know and to models no provider answered", async () => {
    signedIn();
    projectData({
      keys: [apiKey()],
      models: [catalogueModel({ model_id: "gpt-5.4-mini", provider: "openai", effective: { ...catalogueModel().effective, display_name: "GPT mini" } })],
    });
    usage({});
    on(
      "GET",
      "orgs/:org/projects/:project/logs",
      listed([
        logRow({ id: "req_play", source: "playground", key_id: null }),
        logRow({ id: "req_gone", key_id: "key_deleted", provider: "", model: "", requested_model: "fast", duration_ms: null }),
      ]),
    );
    await renderApp(projectPath());
    const latest = await screen.findByRole("list", { name: "Latest requests" });
    await waitFor(() => expect(within(latest).getAllByRole("link")).toHaveLength(2));
    const [play, gone] = within(latest).getAllByRole("link");
    expect(play).toHaveTextContent(/GPT mini.*Playground.*1\.3 s/);
    expect(gone).toHaveTextContent("fast");
    expect(gone).toHaveTextContent("—");
    expect(gone).not.toHaveTextContent("key_deleted");
  });

  it("names the source that reported a request where its key would be, never the Playground", async () => {
    signedIn();
    projectData({ keys: [apiKey()], sources: [externalSource({ name: "Claude Code" })] });
    usage({});
    on(
      "GET",
      "orgs/:org/projects/:project/logs",
      listed([
        logRow({ id: "req_seen", source: "observed", source_id: "src_claude", key_id: null, provider: "anthropic", model: "claude-opus-5-5" }),
        logRow({ id: "req_hidden", source: "observed", source_id: "src_other", key_id: null }),
        logRow({ id: "req_keyless", key_id: null }),
        logRow({ id: "req_api" }),
      ]),
    );
    await renderApp(projectPath());
    const latest = await screen.findByRole("list", { name: "Latest requests" });
    await waitFor(() => expect(within(latest).getByRole("link", { name: /Claude Code \(source\)/ })).toBeInTheDocument());
    const [seen, hidden, keyless, api] = within(latest).getAllByRole("link");
    expect(seen).toHaveTextContent(/claude-opus-5-5.*Claude Code \(source\).*1\.3 s/);
    expect(hidden).toHaveTextContent("A source");
    expect(api).toHaveTextContent("checkout-web");
    for (const row of [seen, hidden, keyless, api]) expect(row).not.toHaveTextContent("Playground");
    expect(requests("GET", "orgs/:org/projects/:project/sources")).toHaveLength(1);
  });

  it("opens models, keys and members from their lists", async () => {
    signedIn();
    projectData({
      models: [catalogueModel()],
      keys: [apiKey()],
      members: [me({ user: { avatar_url: "https://avatars.example/ada.png" } }), projectMember()],
    });
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    usage({});
    const { user, router } = await renderApp(projectPath());

    await user.click(await within(await screen.findByRole("list", { name: "Models" })).findByRole("link", { name: /Claude Sonnet 4\.5/ }));
    await waitFor(() => expect(router.state.location.pathname).toBe(projectPath("models")));
    expect(router.state.location.searchStr).toBe("?provider=anthropic");

    await router.navigate({ to: projectPath() });
    await user.click(await within(await screen.findByRole("list", { name: "API keys" })).findByRole("link", { name: /checkout-web/ }));
    await waitFor(() => expect(router.state.location.pathname).toBe(projectPath("keys")));
    expect(router.state.location.searchStr).toBe("?key=key_web");

    await router.navigate({ to: projectPath() });
    const members = await screen.findByRole("list", { name: "Members" });
    expect(await within(members).findByRole("link", { name: /Ada Okafor \(you\)/ })).toBeInTheDocument();
    await user.click(within(members).getByRole("link", { name: /Grace Hopper/ }));
    await waitFor(() => expect(router.state.location.pathname).toBe(projectPath("members")));
  });

  it("lists the project's recent changes by who made them", async () => {
    signedIn();
    projectData({ accounts: [serviceAccount()] });
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    on(
      "GET",
      "orgs/:org/projects/:project/audit-log",
      listed([
        auditEvent({ action: "key.create", actor: { kind: "service_account", id: serviceAccount().id } }),
        auditEvent({ id: "evt_2", action: "key.create" }),
      ]),
    );
    usage({});
    const { user, router } = await renderApp(projectPath());
    const changes = await screen.findByRole("list", { name: "Recent changes" });
    const rows = await within(changes).findAllByRole("link", { name: /Key created/ });
    expect(rows).toHaveLength(2);
    expect(requests("GET", "orgs/:org/projects/:project/audit-log").map((r) => r.query.get("limit"))).toEqual(["5"]);
    await user.click(rows[0] as HTMLElement);
    await waitFor(() => expect(router.state.location.pathname).toBe(projectPath("audit-log")));
    expect(router.state.location.searchStr).toBe("?event=evt_1");
  });

  it("says that a project had no changes yet", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    on("GET", "orgs/:org/projects/:project/audit-log", listed([]));
    usage({});
    await renderApp(projectPath());
    expect(await screen.findByText("No changes yet")).toBeInTheDocument();
    expect(screen.queryByRole("list", { name: "Recent changes" })).not.toBeInTheDocument();
  });

  it("leaves the limits and the changes out without the right to see them", async () => {
    signedIn({ projectRights: without("limits.view", "project.audit_log.view") });
    projectData();
    usage({});
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    await renderApp(projectPath());
    expect(await screen.findByRole("heading", { name: "Latest requests" })).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "Limits" })).not.toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "Recent changes" })).not.toBeInTheDocument();
  });

  it("leaves out the latest requests when request logs are off", async () => {
    signedIn({ session: whoAmI({ request_logs: false }) });
    projectData();
    usage({});
    await renderApp(projectPath());
    expect(await screen.findByRole("heading", { name: "Limits" })).toBeInTheDocument();
    expect(screen.queryByRole("list", { name: "Latest requests" })).not.toBeInTheDocument();
    expect(requests("GET", "orgs/:org/projects/:project/logs")).toHaveLength(0);
  });
});
