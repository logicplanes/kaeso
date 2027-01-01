import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";
import { queryClient } from "~/query";
import { atFixtureTime } from "~/test/clock";
import { ALL_ORG_RIGHTS, ORG, PROJECT, project, signedIn, without, withRights } from "~/test/fixtures";
import { credential } from "~/test/fixtures/org";
import { need, overview, usedIn } from "~/test/fixtures/overview";
import { apiKey, catalogueModel, projectData, projectPath } from "~/test/fixtures/project";
import { apiError, on, page, requests } from "~/test/network";
import { renderApp } from "~/test/render";

const OF_ORG = "orgs/:org/overview";
const OF_PROJECT = "orgs/:org/projects/:project/overview";
const dial = () => screen.findByRole("slider", { name: /today$/ });
const nothing = { so_far: usedIn(0), quarters: [], usual: null, projects: [], projects_total: 0 };

describe("the organization's overview", () => {
  atFixtureTime();
  afterEach(() => vi.restoreAllMocks());
  beforeEach(() => {
    vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(900);
    vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(480);
    signedIn();
    on("GET", OF_ORG, overview());
  });

  it("says today against a usual day, the month and where it leads", async () => {
    await renderApp(`/orgs/${ORG}`);
    expect(await dial()).toHaveAttribute("aria-valuetext", "400, 11% more than usual");
    expect(screen.getByText("A usual Thursday")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "$60.00 in October, $124.00 expected" })).toBeInTheDocument();
    expect(within(screen.getByRole("table")).getAllByRole("row")).toHaveLength(25);
  });

  it("is there in a browser that doesn't know the install's time zone yet", async () => {
    on("GET", OF_ORG, overview({ time_zone: "America/Not_Yet" }));
    await renderApp(`/orgs/${ORG}`);
    expect(await dial()).toHaveAttribute("aria-valuetext", "400, 11% more than usual");
  });

  it("swaps a small dial with the large one, and tells a quarter hour by the arrow keys", async () => {
    const { user } = await renderApp(`/orgs/${ORG}`);
    await dial();
    await user.click(screen.getByRole("button", { name: /cost today/ }));
    expect(await screen.findByRole("slider", { name: "cost today" })).toHaveAttribute("aria-valuetext", "$4.00, 11% more than usual");
    await user.click(screen.getByRole("button", { name: /requests today/ }));
    const large = await screen.findByRole("slider", { name: "requests today" });
    fireEvent.keyDown(large, { key: "ArrowLeft" });
    expect(large).toHaveAttribute("aria-valuetext", "11:45–12:00: 8");
    fireEvent.keyDown(large, { key: "Escape" });
    expect(large).toHaveAttribute("aria-valuetext", "400, 11% more than usual");
  });

  it("names the three most urgent things, each a press from where it is seen to", async () => {
    const key = (n: number) => need({ kind: "key_expiring", api_key_id: `key_${n}`, name: `key ${n}`, due: "2026-10-18T00:00:00Z" });
    on("GET", OF_ORG, overview({ needs: { data: [1, 2, 3, 4].map(key), total: 4 } }));
    const { user, router } = await renderApp(`/orgs/${ORG}`);
    expect(await screen.findByRole("heading", { name: "4 things need you" })).toBeInTheDocument();
    expect(screen.getAllByText(/^The API key/)).toHaveLength(3);
    await user.click(screen.getByText("The API key key 2 expires"));
    await waitFor(() => expect(router.state.location.pathname).toBe(projectPath("keys")));
    expect(router.state.location.search).toMatchObject({ key: "key_2" });
  });

  it("says what is in order where nothing waits, and never where something couldn't be checked", async () => {
    await renderApp(`/orgs/${ORG}`);
    expect(await screen.findByRole("heading", { name: "Nothing needs you" })).toBeInTheDocument();
    expect(screen.getByText("4 of 400 requests failed")).toBeInTheDocument();
  });

  it("names a project the reader may not see by the end of its id, and only one that is gone deleted", async () => {
    withRights(ALL_ORG_RIGHTS.filter((r) => r !== "projects.view.all"));
    const day = overview().today;
    on("GET", OF_ORG, overview({ today: { projects: day?.projects.map((p, n) => (n ? { ...p, project_id: "proj_elsewhere" } : p)) ?? [] } }));
    await renderApp(`/orgs/${ORG}`);
    expect(await screen.findByRole("link", { name: /^Project …ewhere/ })).toHaveAttribute("href", `/orgs/${ORG}/analytics?period=today&metric=requests`);
    expect(screen.queryByText("Deleted project")).not.toBeInTheDocument();
  });

  it("shows what is urgent before a first step, on a day without a request", async () => {
    on(
      "GET",
      OF_ORG,
      overview({
        today: nothing,
        needs: { data: [need({ kind: "budget", level: "org", percent: 100, amount: "40", used: "60", currency: "USD", measures: "spend_budget", due: null })] },
      }),
    );
    await renderApp(`/orgs/${ORG}`);
    expect(await screen.findByRole("heading", { name: "One thing needs you" })).toBeInTheDocument();
  });

  it("calls failures no good news before a usual day is known, unless they are few", async () => {
    on("GET", OF_ORG, overview({ today: { usual: null, so_far: usedIn(100, 20) } }));
    const { unmount } = await renderApp(`/orgs/${ORG}`);
    expect(await screen.findByRole("heading", { name: "Nothing needs you" })).toBeInTheDocument();
    expect(screen.queryByText(/requests failed$/)).not.toBeInTheDocument();
    unmount();
  });

  it("doesn't call it nothing while a kind couldn't be read", async () => {
    on("GET", OF_ORG, overview({ needs: { missing: ["provider_key"] } }));
    await renderApp(`/orgs/${ORG}`);
    expect(await screen.findByRole("heading", { name: "Not everything could be checked" })).toBeInTheDocument();
    expect(screen.queryByText("Every provider key works")).not.toBeInTheDocument();
  });

  it("shows until when a budget lasts, and offers to set one where there is none", async () => {
    await renderApp(`/orgs/${ORG}`);
    expect(await screen.findByRole("link", { name: "Set a budget" })).toHaveAttribute("href", `/settings/orgs/${ORG}/limits`);
  });

  it("warns of a budget that won't last the month", async () => {
    on("GET", OF_ORG, overview({ month: { budget: { limit_id: "lim_1", currency: "USD", amount: "80", used: "60", hard: true, resets_at: null } } }));
    await renderApp(`/orgs/${ORG}`);
    expect(await screen.findByText("Budget $80")).toBeInTheDocument();
    expect(screen.getByText(/^Lasts until \d+ October$/)).toBeInTheDocument();
    expect(screen.queryByRole("link", { name: "Set a budget" })).not.toBeInTheDocument();
  });

  it("opens a project from its row", async () => {
    projectData();
    on("GET", OF_PROJECT, overview());
    const { user, router } = await renderApp(`/orgs/${ORG}`);
    await dial();
    await user.click(await screen.findByRole("link", { name: /^Checkout assistant.*300$/ }));
    await waitFor(() => expect(router.state.location.pathname).toBe(projectPath()));
  });

  it("shows tokens and requests in place of money to who may not see costs", async () => {
    withRights(ALL_ORG_RIGHTS.filter((r) => r !== "costs.org.view"));
    on("GET", OF_ORG, overview({ month: { cost: null, projected_cost: null } }));
    await renderApp(`/orgs/${ORG}`);
    expect(await screen.findByRole("button", { name: /tokens today/ })).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "6,000 requests in October, 12,400 expected" })).toBeInTheDocument();
    expect(document.querySelector("main")).not.toHaveTextContent("$");
  });

  it("keeps what waits for somebody for who may not see usage", async () => {
    withRights(ALL_ORG_RIGHTS.filter((r) => r !== "usage.org.view"));
    on("GET", OF_ORG, overview({ today: null, month: null, needs: { data: [need({ kind: "mcp_sign_in", server_id: "mcp_1", name: "GitHub" })] } }));
    await renderApp(`/orgs/${ORG}`);
    expect(await screen.findByText("GitHub is signed out")).toBeInTheDocument();
    expect(screen.queryByRole("slider")).not.toBeInTheDocument();
  });

  it("says before the first request what comes next", async () => {
    on(
      "GET",
      OF_ORG,
      overview({
        today: nothing,
        month: { requests: 0, cost: "0", projected_cost: null, projected_requests: null, days: [{ day: "2026-10-15", requests: 0, cost: "0" }] },
      }),
    );
    on("GET", "orgs/:org/usage/span", { first_day: null, last_day: null });
    on("GET", "orgs/:org/credentials", page([]));
    await renderApp(`/orgs/${ORG}`);
    expect(await screen.findByRole("heading", { name: "Add a provider key" })).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Add provider key" })).toHaveAttribute("href", `/orgs/${ORG}/providers?add=true`);
  });

  it("says that nothing came in yet where there is no project to show, and only once that is known", async () => {
    on("GET", OF_ORG, overview({ today: nothing }));
    on("GET", "orgs/:org/usage/span", { first_day: null });
    let go = () => {};
    const held = new Promise<void>((resolve) => (go = resolve));
    on("GET", "orgs/:org/projects", async () => (await held, page([])));
    await renderApp(`/orgs/${ORG}`);
    await dial();
    expect(screen.queryByText("Nothing has come in yet today")).not.toBeInTheDocument();
    go();
    expect(await screen.findByText("Nothing has come in yet today")).toBeInTheDocument();
    expect(screen.queryByText("today")).not.toBeInTheDocument();
  });

  it("offers another try where it couldn't load", async () => {
    on("GET", OF_ORG, apiError(500, "internal", "The database is away."));
    const { user } = await renderApp(`/orgs/${ORG}`);
    expect(await screen.findByText("These figures didn't load")).toBeInTheDocument();
    on("GET", OF_ORG, overview());
    await user.click(screen.getAllByRole("button", { name: "Try again" })[0] as HTMLElement);
    expect(await dial()).toBeInTheDocument();
  });

  const quiet = { requests: 0, cost: "0", projected_cost: null, projected_requests: null, days: [{ day: "2026-10-15", requests: 0, cost: "0" }] };
  const unused = () => {
    on("GET", OF_ORG, overview({ today: nothing, month: quiet }));
    on("GET", "orgs/:org/usage/span", { first_day: null, last_day: null });
  };

  it("goes on with the first project once there is a provider key, and then into it", async () => {
    signedIn({ projects: [] });
    unused();
    on("GET", "orgs/:org/credentials", page([credential()]));
    const { unmount } = await renderApp(`/orgs/${ORG}`);
    expect(await screen.findByRole("link", { name: "Create project" })).toHaveAttribute("href", `/orgs/${ORG}/projects?create=true`);
    unmount();
    queryClient.clear();
    signedIn();
    unused();
    on("GET", "orgs/:org/credentials", page([credential()]));
    await renderApp(`/orgs/${ORG}`);
    expect(await screen.findByRole("heading", { name: "Ready for the first request" })).toBeInTheDocument();
  });

  it("stands only once its first step is known, and stays when a new day begins", async () => {
    let answer: (keys: unknown) => void = () => {};
    on("GET", "orgs/:org/credentials", () => new Promise((resolve) => (answer = resolve)));
    unused();
    const { unmount } = await renderApp(`/orgs/${ORG}`);
    await waitFor(() => expect(requests("GET", "orgs/:org/credentials")).not.toHaveLength(0));
    expect(screen.queryByRole("slider")).not.toBeInTheDocument();
    answer(page([]));
    expect(await screen.findByRole("link", { name: "Add provider key" })).toBeInTheDocument();
    expect(screen.getByRole("slider", { name: "requests today" })).toBeInTheDocument();
    unmount();
    queryClient.clear();
    on("GET", OF_ORG, overview());
    await renderApp(`/orgs/${ORG}`);
    await dial();
    queryClient.removeQueries({ queryKey: ["orgs", ORG, "credentials"] });
    on("GET", "orgs/:org/credentials", () => new Promise(() => {}));
    act(() => void queryClient.setQueryData(["orgs", ORG, "overview"], overview({ today: nothing, month: quiet })));
    expect(await screen.findByRole("heading", { name: "Nothing needs you" })).toBeInTheDocument();
    expect(screen.getByRole("slider", { name: "requests today" })).toBeInTheDocument();
  });

  it("offers no first project to who may not create one", async () => {
    signedIn({ projects: [] });
    withRights(ALL_ORG_RIGHTS.filter((r) => r !== "projects.create"));
    on("GET", "orgs/:org/projects", page([]));
    unused();
    on("GET", "orgs/:org/credentials", page([credential()]));
    await renderApp(`/orgs/${ORG}`);
    expect(await screen.findByRole("heading", { name: "Nothing needs you" })).toBeInTheDocument();
  });

  it("says that keys work, that few failed and that the budget lasts where that is so", async () => {
    on("GET", "orgs/:org/credentials", page([credential()]));
    const budget = { limit_id: "lim_1", currency: "USD", amount: "400", used: "60", hard: true, resets_at: null };
    on("GET", OF_ORG, overview({ today: { usual: null }, month: { budget } }));
    await renderApp(`/orgs/${ORG}`);
    for (const words of ["Every provider key works", "4 of 400 requests failed", "The budget lasts the month"])
      expect(await screen.findByText(words)).toBeInTheDocument();
  });

  it("tells two failures of one hour in two projects apart", async () => {
    const failing = (id: string) =>
      need({ kind: "failures", projects: [id], since: "2026-10-15T09:00:00Z", until: null, requests: 90, errors: 40, reason: null });
    const errors = vi.spyOn(console, "error").mockImplementation(() => {});
    on("GET", OF_ORG, overview({ needs: { data: [failing(PROJECT), failing("proj_support")], total: 2 } }));
    await renderApp(`/orgs/${ORG}`);
    expect(await screen.findByRole("heading", { name: "Two things need you" })).toBeInTheDocument();
    expect(errors.mock.calls.flat().join()).not.toContain("same key");
  });

  it("shows the models where there is one project, and that project where its own usage is not to be seen", async () => {
    const one = overview().today!.projects.slice(0, 1);
    const used = [
      { key: "openai/gpt-6.2-sol", name: null, so_far: usedIn(300), hours: { requests: [300], errors: [0], tokens: [1], cost: ["3"] } },
      { key: "openai", name: null, so_far: usedIn(2), hours: { requests: [2], errors: [2], tokens: [0], cost: ["0"] } },
    ];
    signedIn({ projects: [project()] });
    on("GET", OF_ORG, overview({ today: { projects: one, projects_total: 1 } }));
    on("GET", OF_PROJECT, overview({ today: { projects: [], projects_total: 0, models: used, models_total: 2 } }));
    const { user, unmount } = await renderApp(`/orgs/${ORG}`);
    expect(await screen.findByRole("link", { name: /^gpt-6\.2-sol/ })).toHaveAttribute("href", expect.stringContaining("/logs?"));
    expect(screen.getByRole("link", { name: /^No model/ })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: /failed today/ }));
    expect(await screen.findByRole("slider", { name: "failed today" })).toBeInTheDocument();
    unmount();
    queryClient.clear();
    signedIn({ projects: [project()] });
    on("GET", OF_ORG, overview({ today: { projects: one, projects_total: 1 } }));
    on("GET", OF_PROJECT, overview({ today: null, month: null }));
    await renderApp(`/orgs/${ORG}`);
    expect(await screen.findByRole("link", { name: /^Checkout assistant.*300$/ })).toBeInTheDocument();
  });

  it("keeps a project's place while its name is on its way, and none before anything was used", async () => {
    on("GET", "orgs/:org/projects", () => new Promise(() => {}));
    const { unmount } = await renderApp(`/orgs/${ORG}`);
    expect(await screen.findByRole("link", { name: /^….*300$/ })).toBeInTheDocument();
    unmount();
    queryClient.clear();
    on("GET", OF_ORG, overview({ today: nothing }));
    await renderApp(`/orgs/${ORG}`);
    // What is to do first never comes, and the day doesn't wait for it for good.
    expect(await screen.findByRole("slider", { name: /today$/ }, { timeout: 5000 })).toBeInTheDocument();
    expect(screen.queryByRole("link", { name: /^…/ })).not.toBeInTheDocument();
  });

  it("says only what needs somebody to who may see no usage, also with a single project", async () => {
    signedIn({ projects: [project()] });
    on("GET", OF_ORG, overview({ today: null, month: null }));
    on("GET", OF_PROJECT, overview({ today: null, month: null }));
    await renderApp(`/orgs/${ORG}`);
    expect(await screen.findByRole("heading", { name: "Nothing needs you" })).toBeInTheDocument();
    expect(screen.queryByRole("slider")).not.toBeInTheDocument();
  });

  it("names a project that is gone as deleted for who sees them all", async () => {
    const [first] = overview().today!.projects;
    on("GET", OF_ORG, overview({ today: { projects: [{ ...first!, project_id: "proj_gone" }] } }));
    await renderApp(`/orgs/${ORG}`);
    expect(await screen.findByRole("link", { name: /^Deleted project/ })).toBeInTheDocument();
  });
});

describe("what is in order about failures", () => {
  atFixtureTime();
  afterEach(() => vi.restoreAllMocks());
  const CALM = "No more failures than usual";
  // Failed today, usually by now, and requests today: what the calm tile says beside the dial that shows the first two.
  it.each([
    [9, 5, 400, "9 of 400 requests failed"],
    [5, 5, 400, CALM],
    [0, 0, 400, CALM],
    [3, 1, 10, undefined],
    [3, 3, 10, CALM],
    [4, undefined, 400, "4 of 400 requests failed"],
    [3, undefined, 10, undefined],
  ])("%s failed today, usually %s, of %s requests: %s", async (failed, usually, count, says) => {
    const { usual } = overview().today!;
    const today = { so_far: usedIn(count, failed), usual: usually === undefined ? null : { ...usual!, by_now: usedIn(count, usually) } };
    signedIn();
    projectData();
    on("GET", OF_ORG, overview({ today }));
    on("GET", OF_PROJECT, overview({ today }));
    for (const path of [`/orgs/${ORG}`, projectPath()]) {
      const { unmount } = await renderApp(path);
      expect(await screen.findByRole("heading", { name: "Nothing needs you" })).toBeInTheDocument();
      const said = [CALM, `${failed} of ${count} requests failed`].filter((words) => screen.queryByText(words));
      expect(said, path).toEqual(says ? [says] : []);
      unmount();
      queryClient.clear();
    }
  });
});

describe("a project's overview", () => {
  atFixtureTime();
  afterEach(() => vi.restoreAllMocks());
  beforeEach(() => {
    vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(900);
    vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(480);
    signedIn();
    projectData();
  });
  const models = [
    { key: "openai/gpt-6.2-sol", name: "GPT-6.2 Sol", so_far: usedIn(400, 4), hours: { requests: [400], errors: [4], tokens: [1], cost: ["4"] } },
  ];

  it("shows its models hour by hour, each leading to its requests of today", async () => {
    on("GET", OF_PROJECT, overview({ today: { projects: [], projects_total: 0, models, models_total: 1 } }));
    const { user, router } = await renderApp(projectPath());
    await user.click(await screen.findByRole("link", { name: /^GPT-6\.2 Sol/ }));
    await waitFor(() => expect(router.state.location.pathname).toBe(projectPath("logs")));
    expect(router.state.location.search).toMatchObject({ model: "openai/gpt-6.2-sol", from: "2026-10-15", to: "2026-10-15" });
    expect(requests("GET", OF_ORG)).toHaveLength(0);
  });

  it("asks for the first models even after a request failed without any, but not where a source counts requests", async () => {
    on("GET", "orgs/:org/projects/:project/models", page([]));
    on("GET", OF_PROJECT, overview({ today: nothing }));
    const { unmount } = await renderApp(projectPath());
    expect(await screen.findByRole("link", { name: "Add models" })).toHaveAttribute("href", projectPath("models?add=true"));
    unmount();
  });

  it("shows how to send the first request, and offers the playground only to who may use it", async () => {
    withRights(ALL_ORG_RIGHTS, { projectRights: without("playground.use") });
    on("GET", OF_PROJECT, overview({ today: nothing, month: { requests: 0, cost: "0", projected_cost: null, projected_requests: null } }));
    on("GET", "orgs/:org/projects/:project/usage/span", { first_day: null, last_day: null });
    projectData({ models: [catalogueModel()], keys: [apiKey()] });
    await renderApp(projectPath());
    expect(await screen.findByRole("heading", { name: "Send the first request" })).toBeInTheDocument();
    expect(screen.getByText(/KAESO_API_KEY\./)).toBeInTheDocument();
    expect(screen.queryByRole("link", { name: "Open playground" })).not.toBeInTheDocument();
  });

  it("keeps Share in its bar", async () => {
    on("GET", OF_PROJECT, overview({ today: { projects: [], projects_total: 0, models, models_total: 1 } }));
    await renderApp(`/orgs/${ORG}/projects/${PROJECT}`);
    expect(await screen.findByRole("button", { name: /^Share/ })).toBeInTheDocument();
  });

  it("asks for a key once there are models, of who may create one", async () => {
    on("GET", OF_PROJECT, overview({ today: nothing }));
    projectData({ models: [catalogueModel()], keys: [] });
    const { unmount } = await renderApp(projectPath());
    expect(await screen.findByRole("link", { name: "Create key" })).toHaveAttribute("href", projectPath("keys?create=true"));
    unmount();
    queryClient.clear();
    withRights(ALL_ORG_RIGHTS, { projectRights: without("keys.own.create", "keys.all.create") });
    await renderApp(projectPath());
    expect(await screen.findByRole("heading", { name: "Nothing needs you" })).toBeInTheDocument();
  });

  it("asks for a key of their own of who sees only their own keys", async () => {
    on("GET", OF_PROJECT, overview({ today: nothing }));
    projectData({ models: [catalogueModel()] });
    on("GET", "me/keys", page([]));
    withRights(ALL_ORG_RIGHTS, { projectRights: without("keys.all.view", "keys.all.create") });
    await renderApp(projectPath());
    expect(await screen.findByRole("link", { name: "Create key" })).toHaveAttribute("href", projectPath("keys?create=true"));
  });

  it("sends the first request to any model where none answers in text, and leads to the playground", async () => {
    const drawn = catalogueModel({ model_id: "gpt-image-2.6-flare" });
    projectData({ models: [{ ...drawn, effective: { ...drawn.effective, output_modalities: ["image"] } }], keys: [apiKey()] });
    on("GET", OF_PROJECT, overview({ today: nothing, month: { requests: 0, cost: "0", projected_cost: null, projected_requests: null } }));
    on("GET", "orgs/:org/projects/:project/usage/span", { first_day: null, last_day: null });
    await renderApp(projectPath());
    expect(await screen.findByRole("link", { name: "Open playground" })).toHaveAttribute("href", projectPath("playground"));
    expect(document.body).toHaveTextContent("gpt-image-2.6-flare");
  });

  it("stands with its example once that has its typeface, which breaks the lines elsewhere", async () => {
    let arrive: () => void = () => {};
    const fonts = {
      status: "loaded",
      check: () => false,
      load: () => new Promise<void>((resolve) => (arrive = resolve)),
      addEventListener: () => {},
      removeEventListener: () => {},
    };
    Object.defineProperty(document, "fonts", { configurable: true, value: fonts });
    onTestFinished(() => void Reflect.deleteProperty(document, "fonts"));
    projectData({ models: [catalogueModel()], keys: [apiKey()] });
    on("GET", OF_PROJECT, overview({ today: nothing }));
    on("GET", "orgs/:org/projects/:project/usage/span", { first_day: null, last_day: null });
    await renderApp(projectPath());
    await waitFor(() => expect(queryClient.isFetching()).toBe(0));
    expect(screen.queryByRole("slider")).not.toBeInTheDocument();
    act(() => arrive());
    expect(await screen.findByRole("link", { name: "Open playground" })).toBeInTheDocument();
  });

  it("leads from a model to Analytics where the log is not to be seen, by what the dial shows", async () => {
    withRights(ALL_ORG_RIGHTS, { projectRights: without("logs.metadata.view", "costs.view") });
    on("GET", OF_PROJECT, overview({ today: { projects: [], projects_total: 0, models, models_total: 1 } }));
    const { user } = await renderApp(projectPath());
    await user.click(await screen.findByRole("button", { name: /tokens today/ }));
    await waitFor(() =>
      expect(screen.getByRole("link", { name: /^GPT-6\.2 Sol/ })).toHaveAttribute("href", projectPath("analytics?period=today&metric=tokens")),
    );
  });

  it("lists a model nobody named by its id before anything was used", async () => {
    const unnamed = catalogueModel({ model_id: "gpt-6.2-sol" });
    projectData({ models: [{ ...unnamed, effective: { ...unnamed.effective, display_name: null } }], keys: [apiKey()] });
    on("GET", OF_PROJECT, overview({ today: nothing }));
    await renderApp(projectPath());
    expect(await screen.findByRole("link", { name: /^gpt-6\.2-sol/ })).toBeInTheDocument();
  });
});
