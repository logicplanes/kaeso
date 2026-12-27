import { cleanup, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { queryClient } from "~/query";
import { atFixtureTime } from "~/test/clock";
import { ORG, OTHER_PROJECT, PROJECT, project, signedIn, whoAmI, withRights } from "~/test/fixtures";
import { credential, invite, member, OTHER_USER, usageRow } from "~/test/fixtures/org";
import { mcpServer, obj } from "~/test/fixtures/mcp";
import { auditEvent } from "~/test/fixtures/shell";
import { searchHit } from "~/test/fixtures/project";
import { apiError, on, page, requests } from "~/test/network";
import { renderApp } from "~/test/render";

function usage() {
  on("GET", "orgs/:org/usage", ({ query }: { query: URLSearchParams }) => ({
    data: query.get("group_by") === "project" ? [usageRow(PROJECT, { requests: 30 }), usageRow(OTHER_PROJECT, { requests: 10 })] : [],
  }));
  on("GET", "orgs/:org/usage/timeline", { data: [] });
  on("GET", "orgs/:org/projects/:project/usage", ({ params }: { params: Record<string, string> }) => ({
    data: params.project === PROJECT ? [usageRow("2026-10-15", { requests: 12 })] : [usageRow("2026-10-15", { requests: 3 })],
  }));
}

function around() {
  on(
    "GET",
    "orgs/:org/credentials",
    page([
      credential({ last_used_at: "2026-10-15T11:00:00Z" }),
      credential({ id: "cred_chatgpt", name: "", provider: "anthropic", auth_error: "signed_out" }),
      credential({ id: "cred_plan", name: "Team plan", auth_error: "no_api_access" }),
      credential({ id: "cred_idle", name: "Idle" }),
    ]),
  );
  on("GET", "orgs/:org/mcp-servers", page([mcpServer(), mcpServer({ id: "mcp_docs", name: "Docs", status: "unreachable" })]));
  on("GET", "orgs/:org/members", page([member(), member({ user: { id: OTHER_USER, name: "Grace Hopper", avatar_url: "https://avatars.example/grace.png" } })]));
  on("GET", "orgs/:org/invites", page([invite()]));
  on(
    "GET",
    "orgs/:org/audit-log",
    page([
      auditEvent({ action: "key.create", after: obj({ name: "checkout-web" }) }),
      auditEvent({ id: "evt_2", action: "key.create", actor: { kind: "service_account", id: "sa_ci" }, target_kind: null, target_id: null }),
    ]),
  );
}

function models(n: number) {
  on("GET", "orgs/:org/projects/:project/models/search", {
    data: Array.from({ length: n }, (_, i) =>
      searchHit({ model_id: `model-${i}`, name: `Model ${i}`, release_date: `2026-10-${String(14 - i).padStart(2, "0")}` }),
    ),
    has_more: false,
    not_in_catalogue: 0,
    total: n,
  });
}

const fourProjects = [
  project(),
  project({ id: OTHER_PROJECT, name: "Support triage" }),
  project({ id: "proj_search", name: "Search ranking" }),
  project({ id: "proj_tools", name: "Internal tools" }),
];
const glance = () => screen.getByRole("group", { name: "This organization at a glance" });

describe("the organization overview", () => {
  it("shows a model's release day as the catalogue has it, west of UTC too", async () => {
    signedIn({ session: whoAmI({ timezone: "America/Los_Angeles" }) });
    usage();
    on("GET", "orgs/:org/projects/:project/models/search", {
      data: [
        searchHit({ provider: "anthropic", model_id: "claude-old", name: "claude-old", release_date: "2026-01-02" }),
        searchHit({ provider: "anthropic", model_id: "claude-older", name: "claude-older", release_date: "2026-01" }),
      ],
      has_more: false,
      not_in_catalogue: 0,
      total: 2,
    });
    await renderApp(`/orgs/${ORG}`);
    const list = await screen.findByRole("list", { name: "New models" });
    expect(await within(list).findByRole("link", { name: /claude-old\b/ })).toHaveTextContent("2 Jan 2026");
    const older = within(list).getByRole("link", { name: /claude-older/ });
    expect(older).toHaveTextContent("Jan 2026");
    expect(older).not.toHaveTextContent("Dec 2025");
  });

  afterEach(() => vi.unstubAllGlobals());
  atFixtureTime();

  it("leads with the release this install runs and opens what's new from it", async () => {
    signedIn();
    usage();
    models(0);
    const { user } = await renderApp(`/orgs/${ORG}`);
    const news = await screen.findByRole("group", { name: "News" });
    expect(news).toHaveTextContent("Running now");
    expect(news).toHaveTextContent("Kaeso 40.4.2");
    expect(news).not.toHaveTextContent("Search on every list.");
    await user.click(within(news).getByRole("button", { name: "What's new" }));
    expect(await screen.findByRole("dialog")).toHaveTextContent("40.4.2");
  });

  it.each([
    ["has no news on an install set up with the release it runs", false, [], null],
    ["has no news while the gateway doesn't know that release yet", null, [], null],
    ["has news on such an install once a newer release is out", false, ["40.5.0"], "Kaeso 40.5.0"],
  ])("%s", async (_, updated, newer, news) => {
    signedIn();
    usage();
    models(0);
    const release = (version: string, published_at: string) => ({
      version,
      published_at,
      prerelease: false,
      notes: `Notes of ${version}.`,
      url: "",
      art: null,
    });
    on("GET", "me/whats-new", {
      current: "40.4.2",
      seen: "40.4.2",
      releases: newer.map((v) => release(v, "2026-10-08T12:00:00Z")),
      running: release("40.4.2", "2026-10-01T12:00:00Z"),
      updated,
    });
    await renderApp(`/orgs/${ORG}`);
    expect(await screen.findByRole("group", { name: "This organization at a glance" })).toBeInTheDocument();
    // What's new opens by itself over a release nobody here saw, so the page behind it is hidden.
    if (news) expect(await screen.findByRole("group", { name: "News", hidden: true })).toHaveTextContent(news);
    else expect(screen.queryByRole("group", { name: "News" })).not.toBeInTheDocument();
  });

  it("closes the release banner for good, until a newer release brings it back", async () => {
    signedIn();
    usage();
    models(0);
    const { user } = await renderApp(`/orgs/${ORG}`);
    const news = await screen.findByRole("group", { name: "News" });
    await user.click(within(news).getByRole("button", { name: "Dismiss" }));
    expect(screen.queryByRole("group", { name: "News" })).not.toBeInTheDocument();
    // Nothing stays above the figures, so they move up into the banner's place.
    expect(glance().parentElement?.previousElementSibling).toBeNull();
    cleanup();

    await renderApp(`/orgs/${ORG}`);
    expect(await screen.findByRole("tab", { name: /^Requests/ })).toBeInTheDocument();
    expect(screen.queryByRole("group", { name: "News" })).not.toBeInTheDocument();
  });

  it("brings the banner back for a release newer than the one whose banner was closed", async () => {
    window.localStorage.setItem("kaeso:release-dismissed", "40.4.2");
    signedIn();
    usage();
    models(0);
    on("GET", "me/whats-new", {
      current: "40.4.2",
      seen: "40.4.2",
      releases: [
        {
          version: "40.5.0-rc.1",
          published_at: "2026-10-15T12:00:00Z",
          prerelease: true,
          notes: "Faster lists.",
          url: "https://github.com/logicplanes/kaeso/releases/tag/v40.5.0-rc.1",
          art: null,
        },
      ],
      running: {
        version: "40.4.2",
        published_at: "2026-10-14T12:00:00Z",
        prerelease: false,
        notes: "Search on every list.",
        url: "https://github.com/logicplanes/kaeso/releases/tag/v40.4.2",
        art: null,
      },
    });
    await renderApp(`/orgs/${ORG}`);
    const next = await screen.findByRole("group", { name: "News", hidden: true });
    await waitFor(() => expect(next).toHaveTextContent("Kaeso 40.5.0-rc.1"));
    expect(next).toHaveTextContent("New pre-release");
  });

  it("leaves the release banner out when what's new can't load, and shows the figures", async () => {
    signedIn();
    usage();
    models(0);
    on("GET", "me/whats-new", () => apiError(503, "unavailable", "Try again in a minute."));
    await renderApp(`/orgs/${ORG}`);
    expect(await screen.findByRole("tab", { name: /^Requests/ })).toBeInTheDocument();
    await waitFor(() => expect(screen.queryByRole("group", { name: "News" })).not.toBeInTheDocument());
  });

  it("tells loading, failed and empty cells apart", async () => {
    signedIn({ projects: fourProjects });
    on("GET", "orgs/:org/usage", () => new Promise(() => {}));
    on("GET", "orgs/:org/usage/timeline", () => new Promise(() => {}));
    on("GET", "orgs/:org/credentials", page([]));
    on("GET", "orgs/:org/mcp-servers", () => apiError(403, "permission_denied", "Not now."));
    models(0);
    await renderApp(`/orgs/${ORG}`);
    const cellOf = (name: string) => screen.getByRole("heading", { name }).closest("section") as HTMLElement;
    await waitFor(() => expect(cellOf("Provider keys")).toHaveTextContent("No provider key yet; Kaeso needs one to call models"));
    expect(cellOf("Provider keys").querySelector("[aria-hidden]:not(svg)")).toBeNull();
    expect(within(cellOf("Provider keys")).getByRole("link", { name: "Add provider key" })).toHaveAttribute("href", `/orgs/${ORG}/providers?add=true`);
    expect(within(cellOf("Provider keys")).queryByRole("link", { name: /^(All|See all)/ })).not.toBeInTheDocument();
    expect(await within(cellOf("MCP servers")).findByRole("button", { name: "Try again" })).toBeInTheDocument();
    // The line under a figure keeps its height while its numbers load, so its cell doesn't grow when they arrive.
    expect(cellOf("Cache hit").querySelector("svg[height='48'], .h-48")).not.toBeNull();
    expect(cellOf("Cache hit")).not.toHaveTextContent("—");
  });

  it("offers an empty cell's next step only to people who may take it", async () => {
    withRights(["org.view", "provider_credentials.view", "mcp_servers.view"]);
    on("GET", "orgs/:org/credentials", page([]));
    on("GET", "orgs/:org/mcp-servers", page([]));
    models(0);
    await renderApp(`/orgs/${ORG}`);
    expect(await screen.findByText("No MCP server yet; one gives your apps tools to call")).toBeInTheDocument();
    expect(screen.getByText("No provider key yet; Kaeso needs one to call models")).toBeInTheDocument();
    expect(screen.queryByRole("link", { name: "Add MCP server" })).not.toBeInTheDocument();
    expect(screen.queryByRole("link", { name: "Add provider key" })).not.toBeInTheDocument();
  });

  it("shows a dash, not zero, for figures that couldn't load", async () => {
    signedIn();
    on("GET", "orgs/:org/usage", () => apiError(500, "api_error", "ClickHouse is down."));
    on("GET", "orgs/:org/usage/timeline", { data: [] });
    models(0);
    await renderApp(`/orgs/${ORG}`);
    expect(await screen.findByText("Couldn't load this chart")).toBeInTheDocument();
    expect(screen.getByRole("tab", { name: /^Requests/ })).toHaveTextContent(/^Requests—$/);
    await waitFor(() => expect(screen.getByRole("heading", { name: /spend$/ }).closest("section")).toHaveTextContent(/spend—Couldn't load$/));
    expect(screen.getByRole("heading", { name: "Cache hit" }).closest("section")).toHaveTextContent(/^Cache hit—Couldn't load$/);
    expect(within(await screen.findByRole("list", { name: "Projects" })).getAllByRole("link")[0]).toHaveTextContent(/—$/);
  });

  it("keeps the projects cell, with a link to all of them, while the list loads", async () => {
    signedIn();
    usage();
    models(0);
    on("GET", "orgs/:org/projects", () => new Promise(() => {}));
    await renderApp(`/orgs/${ORG}`);
    const cell = (await screen.findByRole("link", { name: "Projects by requests" })).closest("section") as HTMLElement;
    expect(within(cell).getByRole("link", { name: "See all" })).toHaveAttribute("href", `/orgs/${ORG}/projects`);
  });

  it("lists the projects by their requests in the page's period, and opens one", async () => {
    signedIn();
    usage();
    models(0);
    const { user, router } = await renderApp(`/orgs/${ORG}`);
    const list = await screen.findByRole("list", { name: "Projects" });
    await waitFor(() => expect(within(list).getAllByRole("link")[0]).toHaveTextContent(/Checkout assistant.*30/));
    expect(within(list).getAllByRole("link")[1]).toHaveTextContent(/Support triage.*10/);
    await user.click(within(list).getByRole("link", { name: /Support triage/ }));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${OTHER_PROJECT}`));
    expect(router.state.location.searchStr).toBe("");
  });

  it.each([["?period=30d&metric=errors"], ["?metric=tokens"]])("takes %s of its own address along to a project", async (search) => {
    signedIn({ projects: fourProjects });
    usage();
    models(0);
    const { user, router } = await renderApp(`/orgs/${ORG}${search}&utm=mail`);
    const list = await screen.findByRole("list", { name: "Projects" });
    await user.click(await within(list).findByRole("link", { name: /Support triage/ }));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${OTHER_PROJECT}`));
    expect(router.state.location.searchStr).toBe(search);
  });

  it("draws each project's trend beside it, and on a phone gives that room to the project's name", async () => {
    signedIn({ projects: fourProjects });
    usage();
    models(0);
    const { unmount } = await renderApp(`/orgs/${ORG}`);
    const projects = await screen.findByRole("list", { name: "Projects" });
    expect(await within(projects).findByRole("img", { name: "Checkout assistant: Requests per day" })).toBeInTheDocument();
    unmount();

    const trends = () => requests("GET", "orgs/:org/projects/:project/usage").length;
    const drawn = trends();
    expect(drawn).toBeGreaterThan(0);
    queryClient.clear();
    vi.stubGlobal("matchMedia", (query: string) => ({
      matches: query === "(max-width: 639px)",
      media: query,
      addEventListener() {},
      removeEventListener() {},
      addListener() {},
      removeListener() {},
    }));
    await renderApp(`/orgs/${ORG}`);
    const onPhone = await screen.findByRole("list", { name: "Projects" });
    await waitFor(() => expect(within(onPhone).getAllByRole("link")[0]).toHaveTextContent(/Checkout assistant.*30/));
    expect(within(onPhone).queryByRole("img", { name: /per day$/ })).not.toBeInTheDocument();
    expect(trends()).toBe(drawn);
  });

  it("asks for the trends of the projects it shows, once their usage says which those are", async () => {
    const many = Array.from({ length: 12 }, (_, i) => project({ id: `proj_${i}`, name: `Project ${String(i).padStart(2, "0")}` }));
    signedIn({ projects: many });
    let answer: () => void = () => undefined;
    const known = new Promise<void>((resolve) => (answer = resolve));
    on("GET", "orgs/:org/usage", async ({ query }: { query: URLSearchParams }) => {
      if (query.get("group_by") !== "project") return { data: [] };
      await known;
      return { data: many.map((p, i) => usageRow(p.id, { requests: i + 1 })) };
    });
    on("GET", "orgs/:org/usage/timeline", { data: [] });
    on("GET", "orgs/:org/projects/:project/usage", { data: [usageRow("2026-10-15", { requests: 3 })] });
    models(0);
    await renderApp(`/orgs/${ORG}`);
    await screen.findByRole("list", { name: "Projects" });
    const asked = () => requests("GET", "orgs/:org/projects/:project/usage").map((r) => r.params.project);
    expect(asked()).toEqual([]);
    answer();
    expect(await screen.findByRole("img", { name: "Project 11: Requests per day" })).toBeInTheDocument();
    const shown = within(screen.getByRole("list", { name: "Projects" })).getAllByRole("link").length;
    expect(shown).toBeLessThan(many.length);
    expect(asked()).toEqual(
      many
        .map((p) => p.id)
        .reverse()
        .slice(0, shown),
    );
  });

  it("ranks the projects by the chosen metric over the chosen period, the one the figures count", async () => {
    signedIn({ projects: fourProjects });
    on("GET", "orgs/:org/usage", ({ query }: { query: URLSearchParams }) => ({
      data:
        query.get("group_by") === "project"
          ? [usageRow(PROJECT, { requests: 996, cost: "1", errors: 1 }), usageRow(OTHER_PROJECT, { requests: 4, cost: "3", errors: 2 })]
          : [usageRow("2026-10-14", { requests: 1000, cost: "4", errors: 3 })],
    }));
    on("GET", "orgs/:org/usage/timeline", { data: [] });
    on("GET", "orgs/:org/projects/:project/usage", { data: [] });
    models(0);
    const { user } = await renderApp(`/orgs/${ORG}`);
    const first = () => within(screen.getByRole("list", { name: "Projects" })).getAllByRole("link")[0];
    await waitFor(() => expect(first()).toHaveTextContent(/Checkout assistant.*>99%.*996/));
    expect(screen.getByRole("link", { name: "Projects by requests" })).toHaveAttribute(
      "href",
      `/orgs/${ORG}/analytics/projects?from=2026-10-02&to=2026-10-15&metric=requests`,
    );
    await user.click(screen.getByRole("tab", { name: /^Cost/ }));
    expect(screen.getByRole("link", { name: "Projects by cost" })).toBeInTheDocument();
    expect(first()).toHaveTextContent(/Support triage.*75%.*\$3\.00/);
    await user.click(screen.getByRole("tab", { name: /^Error rate/ }));
    expect(screen.getByRole("link", { name: "Projects by failed requests" })).toBeInTheDocument();
    expect(first()).toHaveTextContent(/Support triage.*50%.*2$/);

    await user.click(screen.getByRole("radio", { name: "30d" }));
    await waitFor(() =>
      expect(
        requests("GET", "orgs/:org/usage")
          .filter((r) => r.query.get("group_by") === "project")
          .map((r) => r.query.get("from")),
      ).toContain("2026-09-16"),
    );
    expect(requests("GET", "orgs/:org/projects/:project/usage").map((r) => r.query.get("from"))).toContain("2026-09-16");
    expect(screen.getByRole("link", { name: "Projects by failed requests" })).toHaveAttribute(
      "href",
      `/orgs/${ORG}/analytics/projects?period=30d&metric=errors`,
    );
  });

  it.each([
    [1, "@dashboard-3:col-span-1"],
    [3, "@dashboard-3:col-span-1"],
    [4, "@dashboard-3:col-span-2"],
  ])("gives %i projects a cell that ends with the figures beside it", async (count, span) => {
    signedIn({ projects: fourProjects.slice(0, count) });
    usage();
    models(0);
    await renderApp(`/orgs/${ORG}`);
    const cell = (await screen.findByRole("link", { name: "Projects by requests" })).closest("section") as HTMLElement;
    expect(cell).toHaveClass(span);
    const list = await within(cell).findByRole("list", { name: "Projects" });
    await waitFor(() => expect(within(list).getAllByRole("link")).toHaveLength(count));
    // Only a wide cell draws the trends, so only it asks for them.
    expect(requests("GET", "orgs/:org/projects/:project/usage")).toHaveLength(count > 3 ? count : 0);
    // The rows share the cell's height, and no empty ones are kept under them.
    expect(list).toHaveClass("flex-1");
    expect(list.nextElementSibling).toBeNull();
  });

  it("keeps as many rows for the projects' usage as there are projects, so nothing under them moves", async () => {
    signedIn({ projects: fourProjects.slice(0, 3) });
    on("GET", "orgs/:org/usage", ({ query }: { query: URLSearchParams }) =>
      query.get("group_by") === "project" && query.get("from") !== "2026-10-01" ? new Promise(() => {}) : { data: [] },
    );
    on("GET", "orgs/:org/usage/timeline", { data: [] });
    models(0);
    await renderApp(`/orgs/${ORG}`);
    const list = await screen.findByRole("list", { name: "Projects" });
    expect(list).toHaveAttribute("aria-busy", "true");
    expect(within(list).getAllByRole("listitem")).toHaveLength(3);
  });

  it.each([
    ["MCP servers", "orgs/:org/mcp-servers", "MCP servers", "No MCP server yet; one gives your apps tools to call"],
    ["provider keys", "orgs/:org/credentials", "Providers", "No provider key yet; Kaeso needs one to call models"],
  ])("never draws rows for %s an organization doesn't have", async (_, path, list, sentence) => {
    signedIn();
    usage();
    models(0);
    on("GET", "orgs/:org/mcp-servers", page([]));
    on("GET", "orgs/:org/credentials", page([]));
    on("GET", path, () => new Promise((resolve) => setTimeout(() => resolve(page([])), 1_000)));
    let rows = false;
    const watch = new MutationObserver(() => (rows ||= !!document.querySelector(`ol[aria-label="${list}"][aria-busy]`)));
    watch.observe(document.body, { childList: true, subtree: true });
    await renderApp(`/orgs/${ORG}`);
    expect(await screen.findByText(sentence)).toBeInTheDocument();
    watch.disconnect();
    expect(rows).toBe(false);
  });

  it("writes the projects' shares so that they add up", async () => {
    signedIn({ projects: fourProjects.slice(0, 3) });
    on("GET", "orgs/:org/usage", ({ query }: { query: URLSearchParams }) => ({
      data:
        query.get("group_by") === "project" ? fourProjects.slice(0, 3).map((p) => usageRow(p.id, { requests: 1 })) : [usageRow("2026-10-14", { requests: 3 })],
    }));
    on("GET", "orgs/:org/usage/timeline", { data: [] });
    models(0);
    await renderApp(`/orgs/${ORG}`);
    const list = await screen.findByRole("list", { name: "Projects" });
    await waitFor(() => expect(within(list).getAllByRole("link")).toHaveLength(3));
    expect(
      within(list)
        .getAllByText(/^3[34]%$/)
        .map((e) => e.textContent),
    ).toEqual(["34%", "33%", "33%"]);
  });

  it("says that the model catalogue is empty instead of drawing rows that never come", async () => {
    signedIn();
    usage();
    models(0);
    await renderApp(`/orgs/${ORG}`);
    expect(await screen.findByText("The model catalogue is empty")).toBeInTheDocument();
    expect(screen.queryByRole("list", { name: "New models" })).not.toBeInTheDocument();
  });

  it("leaves out everything about costs for people who can't see them", async () => {
    withRights(["org.view", "usage.org.view"]);
    usage();
    models(0);
    await renderApp(`/orgs/${ORG}`);
    await waitFor(() =>
      expect(screen.getAllByRole("tab").map((tab) => tab.textContent?.replace(/[^A-Za-z ].*$/, ""))).toEqual(["Requests", "Tokens", "Error rate"]),
    );
    expect(screen.getByRole("heading", { name: "Cache hit" })).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: /spend$/ })).not.toBeInTheDocument();
    expect(screen.queryByRole("img", { name: /^Cost by project/ })).not.toBeInTheDocument();
  });

  it.each([
    ["its first provider key", [], "Add a provider key", "Add provider key", `/orgs/${ORG}/providers?add=true`],
    ["its project once it has one", [credential()], "No requests yet", "Open Checkout assistant", `/orgs/${ORG}/projects/${PROJECT}`],
  ])("leads a new organization to %s", async (_, keys, title, action, href) => {
    signedIn();
    on("GET", "orgs/:org/usage", { data: [] });
    on("GET", "orgs/:org/usage/timeline", { data: [] });
    on("GET", "orgs/:org/projects/:project/usage", { data: [] });
    on("GET", "orgs/:org/usage/span", { first_day: null, last_day: null });
    on("GET", "orgs/:org/credentials", page(keys));
    models(0);
    await renderApp(`/orgs/${ORG}`);
    const step = (await screen.findByRole("heading", { name: title })).closest("section") as HTMLElement;
    expect(within(step).getByRole("link", { name: action })).toHaveAttribute("href", href);
  });

  it("leads a new organization with a provider key on to its first project", async () => {
    signedIn({ projects: [] });
    on("GET", "orgs/:org/usage", { data: [] });
    on("GET", "orgs/:org/usage/timeline", { data: [] });
    on("GET", "orgs/:org/usage/span", { first_day: null, last_day: null });
    on("GET", "orgs/:org/credentials", page([credential()]));
    await renderApp(`/orgs/${ORG}`);
    const step = (await screen.findByRole("heading", { name: "Create the first project" })).closest("section") as HTMLElement;
    expect(within(step).getByRole("link", { name: "Create project" })).toHaveAttribute("href", `/orgs/${ORG}/projects?create=true`);
    expect(within(step).queryByText("No requests in this period")).not.toBeInTheDocument();
  });

  it("only says there were no requests to someone who can't take the next step", async () => {
    withRights(["org.view", "usage.org.view"]);
    on("GET", "orgs/:org/usage", { data: [] });
    on("GET", "orgs/:org/usage/timeline", { data: [] });
    on("GET", "orgs/:org/projects/:project/usage", { data: [] });
    models(0);
    await renderApp(`/orgs/${ORG}`);
    const chart = (await screen.findByRole("link", { name: "Per day, UTC" })).closest("section") as HTMLElement;
    expect(await within(chart).findByText("No requests in this period")).toBeInTheDocument();
    expect(within(chart).queryByRole("heading", { name: "No requests yet" })).not.toBeInTheDocument();
  });

  it("asks nothing of an organization that only rests", async () => {
    signedIn();
    on("GET", "orgs/:org/usage", { data: [] });
    on("GET", "orgs/:org/usage/timeline", { data: [] });
    on("GET", "orgs/:org/projects/:project/usage", { data: [] });
    on("GET", "orgs/:org/credentials", page([credential({ last_used_at: null })]));
    models(0);
    await renderApp(`/orgs/${ORG}`);
    const chart = (await screen.findByRole("link", { name: "Per day, UTC" })).closest("section") as HTMLElement;
    expect(await within(chart).findByText("No requests in this period")).toBeInTheDocument();
    expect(within(chart).queryByRole("heading", { name: "No requests yet" })).not.toBeInTheDocument();
  });

  it("lists the newest models with their prices, and every new one in a dialog", async () => {
    signedIn();
    usage();
    models(8);
    const { user } = await renderApp(`/orgs/${ORG}`);
    const list = await screen.findByRole("list", { name: "New models" });
    await waitFor(() => expect(within(list).getAllByRole("link")).toHaveLength(4));
    expect(within(list).getAllByRole("link")[0]).toHaveTextContent(/Model 0.*in, .*out.*14 Oct 2026/);
    expect(requests("GET", "orgs/:org/projects/:project/models/search")[0]?.query.get("current")).toBe("true");
    await user.click(screen.getByRole("button", { name: "All 8" }));
    const dialog = await screen.findByRole("dialog", { name: "New models" });
    expect(within(dialog).getAllByRole("link", { name: /Model \d/ })).toHaveLength(8);
  });

  it("lists only the projects for people who can't see the organization's usage", async () => {
    withRights(["org.view"]);
    models(0);
    await renderApp(`/orgs/${ORG}`);
    const list = await screen.findByRole("list", { name: "Projects" });
    expect(await within(list).findByRole("link", { name: "Checkout assistant" })).toBeInTheDocument();
    expect(within(list).getByRole("link", { name: "Support triage" })).toBeInTheDocument();
    expect(within(list).getAllByRole("link")).toHaveLength(2);
    expect(screen.queryByRole("tab")).not.toBeInTheDocument();
    expect(screen.queryByRole("radio", { name: "14d" })).not.toBeInTheDocument();
    expect(requests("GET", "orgs/:org/usage")).toHaveLength(0);
  });

  it("says the projects couldn't load instead of claiming there are none", async () => {
    signedIn();
    usage();
    on("GET", "orgs/:org/projects", apiError(503, "unavailable", "Kaeso can't reach its database right now; try again shortly."));
    await renderApp(`/orgs/${ORG}`);
    expect((await screen.findAllByRole("heading", { name: "Couldn't load these rows" })).length).toBeGreaterThan(0);
    expect(screen.queryByText("No projects yet")).not.toBeInTheDocument();
    expect(screen.queryByText("No projects you can see")).not.toBeInTheDocument();
  });

  it("offers to create the first project in an organization without projects", async () => {
    signedIn({ projects: [] });
    usage();
    const { user, router } = await renderApp(`/orgs/${ORG}`);
    expect(await screen.findByText("No projects yet")).toBeInTheDocument();
    expect(screen.getByText("A project holds the keys, models and limits of one app or team.")).toBeInTheDocument();
    await user.click(screen.getByRole("link", { name: "Create project" }));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects`));
    expect(await screen.findByRole("dialog", { name: "Create project" })).toBeInTheDocument();
  });

  it("doesn't offer to create a project without the right", async () => {
    withRights(["org.view"]);
    on("GET", "orgs/:org/projects", page([]));
    await renderApp(`/orgs/${ORG}`);
    expect(await screen.findByText("No projects you can see")).toBeInTheDocument();
    expect(screen.queryByRole("link", { name: "Create project" })).not.toBeInTheDocument();
  });

  it("adds up this month's cost by project beside the month's spend", async () => {
    signedIn();
    on("GET", "orgs/:org/usage", ({ query }: { query: URLSearchParams }) => ({
      data:
        query.get("group_by") === "project"
          ? [
              usageRow(PROJECT, { cost: "4" }),
              usageRow(OTHER_PROJECT, { cost: "1" }),
              usageRow("proj_gone", { cost: "0.5" }),
              usageRow("proj_free", { cost: "0" }),
            ]
          : [],
    }));
    on("GET", "orgs/:org/usage/timeline", { data: [] });
    on("GET", "orgs/:org/projects/:project/usage", { data: [] });
    models(0);
    await renderApp(`/orgs/${ORG}`);
    const bar = await screen.findByRole("img", { name: /^Cost by project:/ });
    expect(bar).toHaveAccessibleName(/Checkout assistant \$4\.00.*Support triage \$1\.00.*proj_gone \$0\.50/);
    expect(bar).not.toHaveAccessibleName(/proj_free/);
  });

  it.each([
    ["an active project and an archived one", ["4", "2"], true],
    ["the active one alone", ["4", "0"], false],
    ["the archived one alone", ["0", "2"], false],
  ])("splits the month's spend by the projects that have some: %s", async (_, costs, split) => {
    signedIn({ projects: [project(), project({ id: "proj_old", name: "Old experiment", archived_at: "2026-10-05T00:00:00Z" })] });
    on("GET", "orgs/:org/usage", ({ query }: { query: URLSearchParams }) => ({
      data: query.get("group_by") === "project" ? [PROJECT, "proj_old"].map((id, i) => usageRow(id, { cost: costs[i] ?? "0" })) : [],
    }));
    on("GET", "orgs/:org/usage/timeline", { data: [] });
    on("GET", "orgs/:org/projects/:project/usage", { data: [] });
    models(0);
    await renderApp(`/orgs/${ORG}`);
    const month = (await screen.findByRole("heading", { name: "October spend" })).closest("section") as HTMLElement;
    const legend = within(month).queryByRole("list", { name: "Legend" });
    if (!split) return expect(legend).toBeNull();
    expect(legend?.style.gridTemplateRows).toMatch(/^repeat\([12], /);
    expect(within(month).getByRole("img", { name: /^Cost by project:/ })).toHaveAccessibleName(/Checkout assistant \$4\.00.*Old experiment \$2\.00/);
  });

  it("draws the month's spend at its final height, since the page waits for how many projects share it", async () => {
    signedIn({ projects: fourProjects });
    on("GET", "orgs/:org/usage", ({ query }: { query: URLSearchParams }) => {
      if (query.get("group_by") !== "project" || query.get("from") !== "2026-10-01") return { data: [] };
      return new Promise((resolve) => setTimeout(() => resolve({ data: [usageRow(PROJECT, { cost: "4" })] }), 1_500));
    });
    on("GET", "orgs/:org/usage/timeline", { data: [] });
    on("GET", "orgs/:org/projects/:project/usage", { data: [] });
    models(0);
    let reserved = false;
    const watch = new MutationObserver(() => (reserved ||= !!screen.queryByRole("list", { name: "Legend", hidden: true })));
    watch.observe(document.body, { childList: true, subtree: true });
    await renderApp(`/orgs/${ORG}`);
    expect(await screen.findByRole("heading", { name: "October spend" })).toBeInTheDocument();
    watch.disconnect();
    // Room for a legend that never comes would close again under the reader.
    expect(reserved).toBe(false);
    expect(screen.queryByRole("list", { name: "Legend" })).not.toBeInTheDocument();
  });

  it("names the two projects that cost most and adds up the rest", async () => {
    signedIn({ projects: fourProjects });
    on("GET", "orgs/:org/usage", ({ query }: { query: URLSearchParams }) => ({
      data: query.get("group_by") === "project" ? fourProjects.map((p, i) => usageRow(p.id, { cost: String([990, 5, 3, 2][i]) })) : [],
    }));
    on("GET", "orgs/:org/usage/timeline", { data: [] });
    on("GET", "orgs/:org/projects/:project/usage", { data: [] });
    models(0);
    await renderApp(`/orgs/${ORG}`);
    expect(await screen.findByRole("img", { name: /^Cost by project:/ })).toHaveAccessibleName(
      /Checkout assistant \$990\.00 \(99%\).*Support triage \$5\.00.*Others \$5\.00/,
    );
  });

  it("colours each project's share of the month's cost as its tile in the sidebar, an archived project's too", async () => {
    signedIn({
      projects: [
        project({ created_at: "2026-03-01T00:00:00Z" }),
        project({ id: OTHER_PROJECT, name: "Support triage", created_at: "2026-05-01T00:00:00Z" }),
        project({ id: "proj_old", name: "Old experiment", created_at: "2026-04-01T00:00:00Z", archived_at: "2026-09-01T00:00:00Z" }),
      ],
    });
    on("GET", "orgs/:org/usage", ({ query }: { query: URLSearchParams }) => ({
      data:
        query.get("group_by") === "project"
          ? [usageRow(OTHER_PROJECT, { cost: "4" }), usageRow("proj_old", { cost: "2" }), usageRow(PROJECT, { cost: "1" })]
          : [],
    }));
    on("GET", "orgs/:org/usage/timeline", { data: [] });
    on("GET", "orgs/:org/projects/:project/usage", { data: [] });
    models(0);
    await renderApp(`/orgs/${ORG}`);
    const bar = await screen.findByRole("img", { name: /^Cost by project:/ });
    const legend = within(bar.closest("section") as HTMLElement).getByRole("list", { name: "Legend" });
    const sliceColour = (name: string) => (within(legend).getByText(name).closest("li")?.querySelector("[aria-hidden]") as HTMLElement).style.background;
    const sidebar = screen.getByRole("navigation", { name: "Console" });
    const tileColour = async (name: string) =>
      ((await within(sidebar).findByRole("link", { name })).querySelector("[aria-hidden]") as HTMLElement).style.backgroundColor;
    await waitFor(() => expect(sliceColour("Checkout assistant")).toBe("var(--k-swatch-1)"));
    expect(await tileColour("Checkout assistant")).toBe(sliceColour("Checkout assistant"));
    expect(await tileColour("Support triage")).toBe(sliceColour("Support triage"));
    expect(sliceColour("Support triage")).toBe("var(--k-swatch-3)");
    expect(sliceColour("Old experiment")).toBe("var(--k-swatch-2)");
    expect(within(sidebar).queryByRole("link", { name: "Old experiment" })).not.toBeInTheDocument();
    const segments = [...bar.querySelectorAll<HTMLElement>("span")].map((s) => s.style.background);
    expect(segments).toEqual(["var(--k-swatch-3)", "var(--k-swatch-2)", "var(--k-swatch-1)"]);
  });

  it("lists the provider keys that need attention first, then by last use", async () => {
    signedIn();
    usage();
    models(0);
    around();
    const { user, router } = await renderApp(`/orgs/${ORG}`);
    const list = await screen.findByRole("list", { name: "Providers" });
    await waitFor(() => expect(within(list).getAllByRole("link")).toHaveLength(4));
    // Keys their providers turn away come first: they are what needs someone.
    const [signedOut, plan, used, idle] = within(list).getAllByRole("link");
    expect(used).toHaveTextContent(/OpenAI.*OpenAI production.*1 h ago/);
    // A long key name gives way first: it starts from no width, so the provider's name keeps its own.
    expect(within(used as HTMLElement).getByText("OpenAI production")).toHaveClass("flex-1");
    expect(signedOut).toHaveTextContent("Signed out");
    expect(plan).toHaveTextContent(/Team plan.*No API access/);
    expect(idle).toHaveTextContent("Never used");
    expect(
      within(screen.getByRole("heading", { name: "Provider keys" }).closest("section") as HTMLElement).getByRole("link", { name: "All 4" }),
    ).toHaveAttribute("href", `/orgs/${ORG}/providers`);
    await user.click(idle as HTMLElement);
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/providers`));
  });

  it("shows how each MCP server is doing and opens one", async () => {
    signedIn();
    usage();
    models(0);
    around();
    const { user, router } = await renderApp(`/orgs/${ORG}`);
    const list = await screen.findByRole("list", { name: "MCP servers" });
    await waitFor(() => expect(within(list).getAllByRole("link")).toHaveLength(2));
    expect(within(list).getAllByRole("link")[0]).toHaveTextContent(/X.*2 min ago/);
    expect(within(list).getAllByRole("link")[1]).toHaveTextContent(/Docs.*Unreachable/);
    await user.click(within(list).getByRole("link", { name: /Docs/ }));
    await waitFor(() => expect(router.state.location.searchStr).toBe("?server=mcp_docs"));
    expect(router.state.location.pathname).toBe(`/orgs/${ORG}/mcp-servers`);
  });

  it("counts the members and the people invited, and opens the member settings", async () => {
    signedIn();
    usage();
    models(0);
    around();
    const { user, router } = await renderApp(`/orgs/${ORG}`);
    const list = await screen.findByRole("list", { name: "Members" });
    await waitFor(() => expect(within(list).getAllByRole("link")).toHaveLength(2));
    expect(within(list).getAllByRole("link")[0]).toHaveTextContent(/Ada Okafor \(you\).*Owner/);
    const title = screen.getByRole("link", { name: "Members, 1 invited" });
    expect(within(title.closest("section") as HTMLElement).getByRole("link", { name: "All 2" })).toHaveAttribute("href", `/settings/orgs/${ORG}/members`);
    expect(title).toHaveAttribute("href", `/orgs/${ORG}/analytics/members?from=2026-10-02&to=2026-10-15&metric=requests`);
    await user.click(within(list).getByRole("link", { name: /Grace Hopper/ }));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/settings/orgs/${ORG}/members`));
  });

  it("links the members to no analytics for someone who can't see usage", async () => {
    withRights(["org.view", "members.view"]);
    usage();
    models(0);
    around();
    await renderApp(`/orgs/${ORG}`);
    expect(await screen.findByRole("heading", { name: "Members, 1 invited" })).toBeInTheDocument();
    expect(screen.queryByRole("link", { name: "Members, 1 invited" })).not.toBeInTheDocument();
  });

  it("spreads the glance over three columns by its own width, not the window's, and keeps a German title whole", async () => {
    signedIn({ projects: fourProjects });
    usage();
    models(0);
    around();
    await renderApp(`/orgs/${ORG}`, { locale: "de" });
    const glance = await screen.findByRole("group", { name: "Diese Organisation auf einen Blick" });
    expect(glance.parentElement).toHaveClass("@container");
    expect(glance).toHaveClass("grid-cols-1", "@dashboard-3:grid-cols-3");
    expect((await screen.findByRole("heading", { name: /^Projekte/ })).closest("section")).toHaveClass("@dashboard-3:col-span-2");
    const members = await screen.findByText("Mitglieder, 1 eingeladen");
    expect(members).toHaveClass("wrap-break-word");
    expect(members.className).not.toMatch(/truncate/);
    for (const section of glance.querySelectorAll(":scope > section")) expect(section.className).not.toMatch(/(^|\s)(lg|xl):/);
  });

  it("lists recent changes by who made them and opens one in the audit log", async () => {
    signedIn();
    usage();
    models(0);
    around();
    const { user, router } = await renderApp(`/orgs/${ORG}`);
    const list = await screen.findByRole("list", { name: "Recent changes" });
    await waitFor(() => expect(within(list).getAllByRole("link")).toHaveLength(2));
    expect(within(list).getAllByRole("link")[0]).toHaveTextContent("Ada Okafor · Key created · checkout-web");
    expect(within(list).getAllByRole("link")[1]).toHaveTextContent("Service account · Key created");
    await user.click(within(list).getAllByRole("link")[0] as HTMLElement);
    await waitFor(() => expect(router.state.location.pathname).toBe(`/settings/orgs/${ORG}/audit-log`));
    // The overview shows four changes and asks for no more.
    expect(requests("GET", "orgs/:org/audit-log")[0]?.query.get("limit")).toBe("4");
    expect(router.state.location.searchStr).toBe("?event=evt_1");
  });

  it("leaves out the new models when they can't load", async () => {
    signedIn();
    usage();
    on("GET", "orgs/:org/projects/:project/models/search", apiError(500, "api_error", "The catalogue is down."));
    await renderApp(`/orgs/${ORG}`);
    await screen.findByRole("list", { name: "Projects" });
    await waitFor(() => expect(requests("GET", "orgs/:org/projects/:project/models/search")).toHaveLength(1));
    await waitFor(() => expect(screen.queryByRole("heading", { name: "New models" })).not.toBeInTheDocument());
  });

  it("announces a release newer than the one running", async () => {
    signedIn();
    usage();
    models(0);
    on("GET", "me/whats-new", {
      current: "40.4.2",
      seen: "40.4.2",
      releases: [
        {
          version: "40.5.0",
          published_at: "2026-10-14T12:00:00Z",
          prerelease: false,
          notes: "## Added",
          url: "https://github.com/logicplanes/kaeso/releases/tag/v40.5.0",
          art: { version: 1, seed: 42, style: "albers", palette: 3 },
        },
        { version: "40.4.1", published_at: null, prerelease: false, notes: "", url: "https://github.com/logicplanes/kaeso/releases/tag/v40.4.1", art: null },
      ],
      running: {
        version: "40.4.2",
        published_at: "2026-10-01T12:00:00Z",
        prerelease: false,
        notes: "Fixes.",
        url: "https://github.com/logicplanes/kaeso/releases/tag/v40.4.2",
        art: null,
      },
    });
    await renderApp(`/orgs/${ORG}`);
    const news = await screen.findByRole("group", { name: "News", hidden: true });
    expect(news).toHaveTextContent(/Kaeso 40\.5\.0.*New release/);
    expect(news).not.toHaveTextContent("Added");
  });

  it("calls a pre-release one under its name", async () => {
    signedIn();
    usage();
    models(0);
    on("GET", "me/whats-new", {
      current: "40.5.0-rc.1",
      seen: "40.5.0-rc.1",
      releases: [],
      running: {
        version: "40.5.0-rc.1",
        published_at: "2026-10-14T12:00:00Z",
        prerelease: true,
        notes: "Faster lists.",
        url: "https://github.com/logicplanes/kaeso/releases/tag/v40.5.0-rc.1",
        art: null,
      },
    });
    await renderApp(`/orgs/${ORG}`);
    const news = await screen.findByRole("group", { name: "News" });
    await waitFor(() => expect(news).toHaveTextContent("Kaeso 40.5.0-rc.1Pre-release, running nowWhat's new"));
    expect(news).not.toHaveTextContent("Faster lists.");
  });

  it("lists models without a name, a date or prices, and opens one in the catalogue from the list and the dialog", async () => {
    signedIn({ projects: [project({ avatar_url: "https://avatars.example/checkout.png" })] });
    usage();
    on("GET", "orgs/:org/projects/:project/models/search", {
      data: [
        searchHit({ model_id: "mystery", name: "", release_date: null, context_limit: null, input_price: null, catalogue_model_id: "cm_mystery" }),
        ...Array.from({ length: 4 }, (_, i) => searchHit({ provider: "anthropic", model_id: `claude-${i}`, name: `claude-${i}`, release_date: "2026-01-02" })),
      ],
      has_more: false,
      not_in_catalogue: 0,
      total: 5,
    });
    const { user, router } = await renderApp(`/orgs/${ORG}`);
    const list = await screen.findByRole("list", { name: "New models" });
    await user.click(await within(list).findByRole("link", { name: /claude-0/ }));
    await waitFor(() => expect(router.state.location.searchStr).toBe("?provider=anthropic"));
    expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${PROJECT}/models`);

    await router.navigate({ to: String(`/orgs/${ORG}`) });
    await user.click(await screen.findByRole("button", { name: "All 5" }));
    const dialog = await screen.findByRole("dialog", { name: "New models" });
    const mystery = within(dialog).getByRole("link", { name: /mystery/ });
    expect(mystery).not.toHaveTextContent(/ in, /);
    await user.click(mystery);
    await waitFor(() => expect(router.state.location.searchStr).toBe("?provider=openai"));
  });

  it("links to all the projects when there are more than it lists", async () => {
    signedIn({ projects: Array.from({ length: 7 }, (_, i) => project({ id: `proj_${i}`, name: `Project ${i}` })) });
    usage();
    models(0);
    await renderApp(`/orgs/${ORG}`);
    expect(await screen.findByRole("link", { name: "All 7" })).toHaveAttribute("href", `/orgs/${ORG}/projects`);
  });
});
