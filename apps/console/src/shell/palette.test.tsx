import { screen, waitFor, within } from "@testing-library/react";
import type { UserEvent } from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { ALL_PROJECT_RIGHTS, ORG, OTHER_PROJECT, PROJECT, membership, myMembership, project, signedIn, user as person, whoAmI } from "~/test/fixtures";
import { apiKey, catalogueModel, projectData, projectMember, serviceAccount } from "~/test/fixtures/project";
import { me } from "~/test/fixtures/instance-account";
import { apiError, on, page as paged, requests } from "~/test/network";
import { credential, member, platformKey } from "~/test/fixtures/org";
import { renderApp } from "~/test/render";

const LIMITS = `/orgs/${ORG}/projects/${PROJECT}/limits`;
const PLACEHOLDER = "Search pages, keys and models";

async function openPalette(user: UserEvent) {
  await screen.findByRole("navigation", { name: "Console" });
  await user.keyboard("{Meta>}k{/Meta}");
  await screen.findByPlaceholderText(/^Search pages, /);
  return screen.getByRole("listbox", { name: "Results" });
}

async function openPaletteIn(user: UserEvent, navigation: string) {
  await screen.findByRole("navigation", { name: navigation });
  await user.keyboard("{Meta>}k{/Meta}");
  await screen.findByPlaceholderText(/^Search pages, /);
  return screen.getByRole("listbox", { name: "Results" });
}

const idOf = (o: Element) => o.id.replace(/^.*?-(?=[a-z-]+:)/, "");

// The list draws only the rows in view, but the keyboard reaches every row and the active one is always drawn.
async function walk(user: UserEvent, until?: string) {
  const search = within(screen.getByRole("dialog", { name: "Command palette" })).getByRole("combobox");
  const active = () => document.getElementById(search.getAttribute("aria-activedescendant") ?? "");
  await user.keyboard("{Home}");
  const ids: string[] = [];
  for (let row = active(); row && !ids.includes(idOf(row)); row = active()) {
    ids.push(idOf(row));
    if (idOf(row) === until) return { ids, row };
    await user.keyboard("{ArrowDown}");
  }
  return { ids, row: null };
}

const option = (user: UserEvent, id: string) =>
  waitFor(async () => {
    const { row } = await walk(user, id);
    if (!row) throw new Error(`No option ${id}`);
    return row;
  });

const optionIds = async (user: UserEvent) => (await walk(user)).ids;

const onPage = async (user: UserEvent, id: string) => {
  await user.click(await option(user, id));
  return optionIds(user);
};

const group = (name: string | RegExp) => within(screen.getByRole("group", { name }));

describe("the command palette", () => {
  it("offers the pages, actions and switches the person may use in a project", async () => {
    signedIn();
    projectData();
    const { user } = await renderApp(LIMITS);
    await openPalette(user);
    const ids = await optionIds(user);
    expect(ids).toEqual(expect.arrayContaining(["page:overview", "create:page", "create:key", "go:pages", "switch:project", "go:theme", "help:shortcuts"]));
    expect(ids.filter((id) => id.startsWith("create:"))).toHaveLength(3);
    expect(ids).not.toContain("switch:org");
    const create = await option(user, "create:page");
    expect(create).toHaveAccessibleName(/Add limit/);
    expect(create).toHaveTextContent("C");
    expect(await onPage(user, "go:pages")).toEqual(
      expect.arrayContaining(["page:keys", "org:providers", "org-settings:members", "account:profile", "instance:system"]),
    );
    await user.keyboard("{Escape}invite");
    expect(await optionIds(user)).toContain("create:invite");
    await user.clear(screen.getByPlaceholderText(PLACEHOLDER));
    await user.keyboard("limit");
    expect(await optionIds(user)).not.toContain("create:limit");
  });

  it("copies the project's portal address and adds an MCP server", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/mcp-servers", paged([]));
    const { user, router } = await renderApp(LIMITS);
    const writeText = vi.spyOn(navigator.clipboard, "writeText");
    await openPalette(user);
    await user.click(await option(user, "copy:portal"));
    await waitFor(() => expect(writeText).toHaveBeenCalledWith(`${window.location.origin}/mcp/${PROJECT}`));
    expect(await screen.findByText("Portal address copied")).toBeInTheDocument();
    await openPalette(user);
    await user.keyboard("add mcp");
    await user.click(await option(user, "create:mcp-server"));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/mcp-servers`));
    const dialog = await screen.findByRole("dialog", { name: "Add MCP server" });
    await user.click(within(dialog).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(router.state.location.search).toEqual({}));
  });

  it("goes to a page and closes", async () => {
    signedIn();
    projectData();
    const { user, router } = await renderApp(LIMITS);
    await openPalette(user);
    await user.keyboard("api keys");
    await user.click(await option(user, "page:keys"));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${PROJECT}/keys`));
    expect(screen.queryByPlaceholderText(PLACEHOLDER)).not.toBeInTheDocument();
  });

  it("finds the About page by the version or what's new, for everyone", async () => {
    signedIn({ session: whoAmI({ user: person({ is_instance_admin: false }) }) });
    projectData();
    const { user, router } = await renderApp(LIMITS);
    await screen.findByRole("navigation", { name: "Console" });
    await user.keyboard("{Meta>}k{/Meta}");
    await user.keyboard("version");
    await user.click(await option(user, "about:about"));
    await waitFor(() => expect(router.state.location.pathname).toBe("/settings/about"));
  });

  it("filters by what is typed and toggles with the shortcut", async () => {
    signedIn();
    projectData();
    const { user } = await renderApp(LIMITS);
    await screen.findByRole("navigation", { name: "Console" });
    await user.keyboard("{Meta>}k{/Meta}");
    await user.keyboard("api");
    const input = await screen.findByPlaceholderText(PLACEHOLDER);
    await waitFor(() => expect(input).toHaveValue("api"));
    expect(await option(user, "page:keys")).toBeInTheDocument();
    expect(await optionIds(user)).not.toContain("page:limits");
    await user.keyboard("{Meta>}k{/Meta}");
    await waitFor(() => expect(screen.queryByPlaceholderText(PLACEHOLDER)).not.toBeInTheDocument());
  });

  it("finds keys, models, members and service accounts in the project", async () => {
    signedIn();
    projectData({
      keys: [apiKey({ name: "north-web" }), apiKey({ id: "key_other", name: "billing" })],
      members: [projectMember({ user: { id: "usr_grace", name: "Grace Hopper", email: "grace@north.example" } })],
      accounts: [serviceAccount({ id: "sa_north", name: "north-batch" })],
      models: [catalogueModel({ id: "cm_north", provider: "openai", model_id: "north-chat", effective: { display_name: "North chat" } })],
    });
    const { user, router } = await renderApp(LIMITS);
    await openPalette(user);
    await user.type(screen.getByPlaceholderText(PLACEHOLDER), "north");
    const found = await screen.findByRole("option", { name: "north-batch" });
    expect(group("API keys").getByRole("option", { name: "north-web" })).toBeInTheDocument();
    expect(await screen.findByRole("option", { name: /^North chat\s*, OpenAI$/ })).toBeInTheDocument();
    expect(group("Models").getAllByRole("option")).toHaveLength(1);
    expect(group("Members").getByRole("option", { name: /^Grace Hopper\s*, grace@north\.example$/ })).toBeInTheDocument();
    expect(group("Service accounts").getByRole("option")).toBe(found);
    expect(screen.queryByRole("option", { name: /billing/ })).not.toBeInTheDocument();
    await user.click(found);
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${PROJECT}/service-accounts`));
    expect(router.state.location.search).toMatchObject({ account: "sa_north" });
  });

  describe("where a project has more keys than the first hundred", () => {
    const KEYS = "orgs/:org/projects/:project/keys";
    const searched = () => requests("GET", KEYS).flatMap((r) => r.query.get("search") ?? []);
    const withMoreKeys = (found: (search: string) => unknown) => {
      signedIn();
      projectData();
      on("GET", KEYS, ({ query }: { query: URLSearchParams }) =>
        query.has("search") ? found(query.get("search") ?? "") : query.has("after") ? paged([]) : paged([apiKey({ name: "north-web" })], "cur_2"),
      );
    };

    it("asks the server for a word once it is typed, and shows what it holds meanwhile", async () => {
      let answer = () => {};
      withMoreKeys(() => new Promise((resolve) => (answer = () => resolve(paged([apiKey({ id: "key_late", name: "north-late" })])))));
      const { user } = await renderApp(LIMITS);
      await openPalette(user);
      await user.click(screen.getByPlaceholderText(PLACEHOLDER));
      await user.paste("north");
      expect(await screen.findByRole("option", { name: /north-web/ })).toBeInTheDocument();
      await waitFor(() => expect(searched()).toEqual(["north"]));
      answer();
      expect(await screen.findByRole("option", { name: /north-late/ })).toBeInTheDocument();
      expect(group("API keys").getAllByRole("option")).toHaveLength(2);
    });

    it("says when there are more matches than it was given", async () => {
      withMoreKeys(() =>
        paged(
          Array.from({ length: 100 }, (_, i) => apiKey({ id: `key_n${i}`, name: `north-${i}` })),
          "cur_2",
        ),
      );
      const { user } = await renderApp(LIMITS);
      await openPalette(user);
      await user.type(screen.getByPlaceholderText(PLACEHOLDER), "north");
      expect(await screen.findByText("API keys; type more to see the rest")).toBeInTheDocument();
    });

    it.each([
      ["alone", (key: string) => key],
      ["after a space", (key: string) => ` ${key}`],
      ["in quotes", (key: string) => `"${key}"`],
      ["in a header", (key: string) => `Bearer ${key}`],
      ["as a variable", (key: string) => `KAESO_API_KEY=${key}`],
    ])("sends only the start a key shows when a whole one is pasted %s", async (_, pasted) => {
      withMoreKeys(() => paged([apiKey({ id: "key_pasted", name: "pasted-one" })]));
      const { user } = await renderApp(LIMITS);
      await openPalette(user);
      await user.click(screen.getByPlaceholderText(PLACEHOLDER));
      const secret = `sk-kso-AbC123${"x".repeat(42)}`;
      await user.paste(pasted(secret));
      expect(await screen.findByRole("option", { name: /pasted-one/ }, { timeout: 10_000 })).toBeInTheDocument();
      expect(searched()).toEqual(["sk-kso-AbC123"]);
      expect(requests().filter((r) => r.url.href.includes("xxxx"))).toEqual([]);
    });

    it("says when the other keys couldn't be searched, instead of that nothing matches", async () => {
      withMoreKeys(() => apiError(403, "permission_denied", "No."));
      const { user } = await renderApp(LIMITS);
      await openPalette(user);
      await user.click(screen.getByPlaceholderText(PLACEHOLDER));
      await user.paste("no-such-name");
      expect(await screen.findByText("Not every key could be searched. Try again in a moment.")).toBeInTheDocument();
    });

    it("keeps the highlight on a project while keys arrive", async () => {
      let answer = () => {};
      withMoreKeys(
        () =>
          new Promise((resolve) => (answer = () => resolve(paged(Array.from({ length: 30 }, (_, i) => apiKey({ id: `key_n${i}`, name: `north-key-${i}` })))))),
      );
      on("GET", "orgs/:org/projects", paged([project(), ...Array.from({ length: 30 }, (_, i) => project({ id: `proj_n${i}`, name: `north-${i}` }))]));
      const { user } = await renderApp(LIMITS);
      await openPalette(user);
      await user.click(screen.getByPlaceholderText(PLACEHOLDER));
      await user.paste("north");
      const input = screen.getByPlaceholderText(PLACEHOLDER);
      const highlighted = () => document.getElementById(input.getAttribute("aria-activedescendant") ?? "")?.textContent;
      await waitFor(() => expect(searched()).toEqual(["north"]));
      const projects = group("Projects").getAllByRole("option", { name: /^north-\d+$/ });
      for (let i = 1; i < projects.length; i++) await user.keyboard("{ArrowDown}");
      const last = projects.at(-1)?.textContent;
      expect(highlighted()).toBe(last);
      answer();
      expect((await screen.findAllByRole("option", { name: /north-key-/ })).length).toBeGreaterThan(3);
      expect(highlighted()).toBe(last);
    });
  });

  it("gives every kind a place among many matches, and says how many there are", async () => {
    signedIn({ projects: [project(), ...Array.from({ length: 30 }, (_, i) => project({ id: `proj_n${i}`, name: `north-${i}` }))] });
    projectData({
      keys: Array.from({ length: 30 }, (_, i) => apiKey({ id: `key_n${i}`, name: `north-key-${i}` })),
      accounts: [serviceAccount({ id: "sa_north", name: "north-batch" })],
    });
    const { user } = await renderApp(LIMITS);
    await openPalette(user);
    await user.type(screen.getByPlaceholderText(PLACEHOLDER), "north");
    await screen.findByRole("option", { name: "north-batch" });
    const of = (kind: string) => group(kind).getAllByRole("option").length;
    expect([of("Projects"), of("API keys"), of("Service accounts")]).toEqual([6, 6, 1]);
    await user.click(group("Projects").getByRole("option", { name: "25 more" }));
    expect(of("Projects")).toBeGreaterThan(6);
  });

  it("opens a pasted request id in the project's request log", async () => {
    signedIn();
    projectData();
    const id = "req_01m7g2tr3hegy8qg6fav4nea97";
    const { user, router } = await renderApp(LIMITS);
    await openPalette(user);
    await user.type(screen.getByPlaceholderText(PLACEHOLDER), "abc");
    expect(screen.queryByRole("option", { name: /Open request/ })).not.toBeInTheDocument();
    await user.clear(screen.getByPlaceholderText(PLACEHOLDER));
    await user.paste(`  ${id} `);
    const opened = await screen.findByRole("option", { name: new RegExp(`Open request ${id}`) });
    expect(opened).toHaveTextContent(/In /);
    await user.click(opened);
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${PROJECT}/logs`));
    expect(router.state.location.search).toMatchObject({ log: id });
  });

  it("names the project a pasted request id is looked up in by its id while the project's name is unknown", async () => {
    signedIn({ projects: [project({ id: OTHER_PROJECT, name: "Support triage" })] });
    on("GET", "orgs/:org/projects/:project", apiError(500, "internal", "The gateway hit an error."));
    const { user } = await renderApp(`/orgs/${ORG}/projects/${PROJECT}`);
    expect(await screen.findByText("This page couldn't load")).toBeInTheDocument();
    await openPalette(user);
    await user.paste("req_01m7g2tr3hegy8qg6fav4nea97");
    expect(await screen.findByRole("option", { name: /Open request req_01m7g2tr3hegy8qg6fav4nea97/ })).toHaveTextContent(`In ${PROJECT}`);
  });

  it("offers no request to open without the right to read the request log", async () => {
    signedIn({ projectRights: ALL_PROJECT_RIGHTS.filter((r) => r !== "logs.metadata.view") });
    projectData();
    const { user } = await renderApp(LIMITS);
    await openPalette(user);
    await user.click(screen.getByPlaceholderText(PLACEHOLDER));
    await user.paste("req_01m7g2tr3hegy8qg6fav4nea97");
    await screen.findByRole("listbox", { name: "Results" });
    expect(screen.queryByRole("option", { name: /Open request/ })).not.toBeInTheDocument();
  });

  it("finds the organization's projects, members and keys on its pages, and offers its pages, not a project's", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/members", paged([member(), member({ user: { id: "usr_lin", name: "Lin Park", email: "lin@example.com" } })]));
    on("GET", "orgs/:org/platform-keys", paged([platformKey({ id: "opk_lint", name: "linter-ci" })]));
    on("GET", "orgs/:org/credentials", { data: [credential({ id: "cred_lin", name: "Lindy OpenAI" })] });
    const { user, router } = await renderApp(`/orgs/${ORG}`);
    await openPalette(user);
    expect(screen.getByPlaceholderText("Search pages, projects and members")).toBeInTheDocument();
    const ids = await onPage(user, "go:pages");
    expect(ids).toEqual(expect.arrayContaining(["org:providers", "org-settings:members"]));
    expect(ids.filter((id) => id.startsWith("page:"))).toEqual([]);
    await user.keyboard("{Escape}");
    await user.type(screen.getByPlaceholderText("Search pages, projects and members"), "Lin");
    const lin = await screen.findByRole("option", { name: /Lin Park/ });
    expect(group("Members").getAllByRole("option")).toContain(lin);
    await screen.findByRole("option", { name: "linter-ci" });
    expect(group("Platform keys").getByRole("option")).toHaveTextContent("linter-ci");
    await screen.findByRole("option", { name: "Lindy OpenAI" });
    expect(group("Provider keys").getByRole("option")).toHaveTextContent("Lindy OpenAI");
    await user.click(lin);
    await waitFor(() => expect(router.state.location.pathname).toBe(`/settings/orgs/${ORG}/members`));
    expect(router.state.location.search).toMatchObject({ member: "usr_lin" });
  });

  it("finds a project by its name on the organization's pages, and no project's keys", async () => {
    signedIn();
    projectData({ keys: [apiKey({ name: "support-bot" })] });
    window.localStorage.setItem("kaeso:last", JSON.stringify({ org: ORG, project: PROJECT }));
    const { user, router } = await renderApp(`/orgs/${ORG}`);
    await openPalette(user);
    await user.type(screen.getByPlaceholderText("Search pages, projects and members"), "support");
    const triage = await screen.findByRole("option", { name: /Support triage/ });
    expect(screen.queryByRole("option", { name: /support-bot/ })).not.toBeInTheDocument();
    expect(requests("GET", "orgs/:org/projects/:project/keys")).toHaveLength(0);
    await user.click(triage);
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${OTHER_PROJECT}`));
  });

  it.each([
    ["a project's", LIMITS],
    ["the organization's", `/orgs/${ORG}`],
  ])("still finds members on %s pages while the list of projects can't be loaded", async (_, path) => {
    signedIn();
    projectData({ members: [projectMember({ user: { id: "usr_lin", name: "Lin Park", email: "lin@example.com" } })] });
    on("GET", "orgs/:org/members", paged([member({ user: { id: "usr_lin", name: "Lin Park", email: "lin@example.com" } })]));
    on("GET", "orgs/:org/projects", apiError(500, "internal", "The gateway hit an error."));
    const { user } = await renderApp(path);
    await openPalette(user);
    await user.type(screen.getByPlaceholderText(/^Search pages, /), "lin park");
    expect(await screen.findByRole("option", { name: /^Lin Park\s*, lin@example\.com$/ })).toBeInTheDocument();
  });

  it("finds another project by its name inside a project", async () => {
    signedIn();
    projectData();
    const { user, router } = await renderApp(LIMITS);
    await openPalette(user);
    await user.type(screen.getByPlaceholderText(PLACEHOLDER), "triage");
    const triage = await screen.findByRole("option", { name: /Support triage/ });
    expect(group("Projects").getByRole("option")).toBe(triage);
    await user.click(triage);
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${OTHER_PROJECT}/limits`));
  });

  it("tells recent requests apart by their project and time", async () => {
    signedIn();
    projectData();
    window.localStorage.setItem(
      "kaeso:recent",
      JSON.stringify([
        { kind: "request", id: "req_1", label: "200 responses · mistral-small-latest", href: "/a", detail: "Research agent, 20 Oct 2026, 05:23:01" },
        { kind: "request", id: "req_2", label: "200 responses · mistral-small-latest", href: "/b", detail: "Research agent, 20 Oct 2026, 05:24:12" },
      ]),
    );
    const { user } = await renderApp(LIMITS);
    const list = await openPalette(user);
    const recent = within(list).getAllByRole("option", { name: /mistral-small-latest/ });
    expect(recent.map((o) => o.textContent)).toEqual([
      expect.stringContaining("Request · Research agent, 20 Oct 2026, 05:23:01"),
      expect.stringContaining("Request · Research agent, 20 Oct 2026, 05:24:12"),
    ]);
  });

  it("forgets the search when the shortcut closes it", async () => {
    signedIn();
    projectData({ keys: [apiKey({ name: "north-web" })] });
    const { user } = await renderApp(LIMITS);
    await openPalette(user);
    await user.type(screen.getByPlaceholderText(PLACEHOLDER), "north");
    await screen.findByRole("option", { name: /north-web/ });
    await user.keyboard("{Meta>}k{/Meta}");
    await waitFor(() => expect(screen.queryByPlaceholderText(PLACEHOLDER)).not.toBeInTheDocument());
    const list = await openPalette(user);
    expect(screen.getByPlaceholderText(PLACEHOLDER)).toHaveValue("");
    expect(within(list).queryByRole("option", { name: /north-web/ })).not.toBeInTheDocument();
  });

  it("only looks in the lists the person may see", async () => {
    signedIn({ projectRights: ALL_PROJECT_RIGHTS.filter((r) => !["keys.all.view", "models.view", "project.members.view"].includes(r)) });
    projectData({ accounts: [serviceAccount({ name: "north-batch" })] });
    const { user } = await renderApp(LIMITS);
    await openPalette(user);
    await user.type(screen.getByPlaceholderText(PLACEHOLDER), "north");
    expect(await screen.findByRole("option", { name: /north-batch/ })).toBeInTheDocument();
    expect(requests("GET", "orgs/:org/projects/:project/keys")).toHaveLength(0);
    expect(requests("GET", "orgs/:org/projects/:project/members")).toHaveLength(0);
    expect(requests("GET", "orgs/:org/projects/:project/models")).toHaveLength(0);
  });

  it("lists what was opened recently", async () => {
    signedIn();
    projectData();
    window.localStorage.setItem(
      "kaeso:recent",
      JSON.stringify([
        { kind: "key", id: "key_web", label: "checkout-web", href: `/orgs/${ORG}/projects/${PROJECT}/keys?key=key_web` },
        { kind: "request", id: "req_1", label: "req_1" },
        null,
      ]),
    );
    const { user, router } = await renderApp(LIMITS);
    const list = await openPalette(user);
    expect(within(list).getByText("Recent")).toBeInTheDocument();
    expect(within(list).queryByRole("option", { name: /req_1/ })).not.toBeInTheDocument();
    await user.click(within(list).getByRole("option", { name: /checkout-web/ }));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${PROJECT}/keys`));
    expect(router.state.location.search).toMatchObject({ key: "key_web" });
  });

  it("switches to another organization", async () => {
    const globex = { org_id: "org_globex", org_name: "Globex" };
    signedIn({ session: whoAmI({ memberships: [membership(), membership(globex)] }), memberships: [myMembership(), myMembership(globex)] });
    const { user, router } = await renderApp(`/orgs/${ORG}/projects`);
    await openPalette(user);
    await user.click(await option(user, "switch:org"));
    await user.click(await screen.findByRole("option", { name: /Globex/ }));
    await waitFor(() => expect(router.state.location.pathname).toBe("/orgs/org_globex"));
  });

  it("switches to another project", async () => {
    signedIn();
    projectData();
    const { user, router } = await renderApp(LIMITS);
    await openPalette(user);
    await user.click(await option(user, "switch:project"));
    await user.click(await screen.findByRole("option", { name: /Support triage/ }));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${OTHER_PROJECT}/limits`));
  });

  it("keeps the analytics view and its period when switching projects", async () => {
    signedIn({ projectRights: ["usage.view", "project.view"] });
    on("GET", "orgs/:org/projects/:project/usage/span", { first: null, last: null });
    on("GET", "orgs/:org/projects/:project/usage", { data: [] });
    on("GET", "orgs/:org/projects/:project/models", { data: [] });
    on("GET", "orgs/:org/projects/:project/logs", paged([]));
    const { user, router } = await renderApp(`/orgs/${ORG}/projects/${PROJECT}/analytics/models?from=2026-10-01&to=2026-10-07&metric=cost&q=x`);
    await openPalette(user);
    await user.click(await option(user, "switch:project"));
    await user.click(await screen.findByRole("option", { name: /Support triage/ }));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${OTHER_PROJECT}/analytics/models`));
    expect(router.state.location.search).toEqual({ from: "2026-10-01", to: "2026-10-07", metric: "cost" });
  });

  it("switches from an overview to the other project's overview, with nothing in its address", async () => {
    signedIn({ projectRights: ["usage.view", "project.view"] });
    on("GET", "orgs/:org/projects/:project/usage/span", { first: null, last: null });
    on("GET", "orgs/:org/projects/:project/usage", { data: [] });
    on("GET", "orgs/:org/projects/:project/models", { data: [] });
    on("GET", "orgs/:org/projects/:project/logs", paged([]));
    const { user, router } = await renderApp(`/orgs/${ORG}/projects/${PROJECT}?from=2026-10-01`);
    await openPalette(user);
    await user.click(await option(user, "switch:project"));
    await user.click(await screen.findByRole("option", { name: /Support triage/ }));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${OTHER_PROJECT}`));
    expect(router.state.location.searchStr).toBe("");
  });

  it("keeps the analytics view when switching projects without a period in the address", async () => {
    signedIn({ projectRights: ["usage.view", "project.view"] });
    on("GET", "orgs/:org/projects/:project/usage/span", { first: null, last: null });
    on("GET", "orgs/:org/projects/:project/usage", { data: [] });
    on("GET", "orgs/:org/projects/:project/models", { data: [] });
    on("GET", "orgs/:org/projects/:project/logs", paged([]));
    const { user, router } = await renderApp(`/orgs/${ORG}/projects/${PROJECT}/analytics/models`);
    await openPalette(user);
    await user.click(await option(user, "switch:project"));
    await user.click(await screen.findByRole("option", { name: /Support triage/ }));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${OTHER_PROJECT}/analytics/models`));
    expect(router.state.location.searchStr).toBe("");
  });

  it("opens a project from the organization's pages", async () => {
    signedIn();
    projectData();
    const { user, router } = await renderApp(`/orgs/${ORG}/projects`);
    await openPalette(user);
    await user.click(await option(user, "switch:project"));
    await user.click(await screen.findByRole("option", { name: /Support triage/ }));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${OTHER_PROJECT}`));
  });

  it("switches from an archived project to the one listed project, on the same page", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects", paged([project({ id: OTHER_PROJECT, name: "Support triage" })]));
    const { user, router } = await renderApp(LIMITS);
    await openPalette(user);
    await user.click(await option(user, "switch:project"));
    await user.click(await screen.findByRole("option", { name: /Support triage/ }));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${OTHER_PROJECT}/limits`));
  });

  it("runs the page's own create action", async () => {
    signedIn();
    const { user } = await renderApp(`/orgs/${ORG}/projects`);
    await openPalette(user);
    expect(await optionIds(user)).not.toContain("create:project");
    await user.click(await option(user, "create:page"));
    expect(await screen.findByRole("dialog", { name: "Create project" })).toBeInTheDocument();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Create project" })).not.toBeInTheDocument());
  });

  it("invites a member from anywhere in the organization", async () => {
    signedIn();
    const { user, router } = await renderApp(`/orgs/${ORG}/projects`);
    await openPalette(user);
    await user.click(await option(user, "create:invite"));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/settings/orgs/${ORG}/members`));
    expect(router.state.location.search).toMatchObject({ tab: "invites", invite: true });
  });

  it("creates a key in the project the person is in", async () => {
    signedIn();
    projectData();
    const { user, router } = await renderApp(LIMITS);
    await openPalette(user);
    await user.click(await option(user, "create:key"));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${PROJECT}/keys`));
    expect(router.state.location.search).toMatchObject({ create: true });
  });

  it("offers no project's actions on an organization's pages before the person opened a project", async () => {
    signedIn();
    const { user } = await renderApp(`/orgs/${ORG}/projects`);
    await openPalette(user);
    expect(await optionIds(user)).not.toContain("create:key");
    expect((await onPage(user, "go:pages")).filter((id) => id.startsWith("page:"))).toEqual([]);
  });

  it("leaves out the instance for people who don't run it", async () => {
    signedIn({ session: whoAmI({ user: person({ is_instance_admin: false }) }) });
    const { user } = await renderApp(`/orgs/${ORG}/projects`);
    await openPalette(user);
    const ids = await onPage(user, "go:pages");
    expect(ids.some((id) => id.startsWith("instance:"))).toBe(false);
    expect(ids).toContain("account:profile");
  });

  it("changes the theme", async () => {
    signedIn();
    const { user } = await renderApp(`/orgs/${ORG}/projects`);
    await openPalette(user);
    await user.click(await option(user, "go:theme"));
    await user.click(await option(user, "theme:dark"));
    await waitFor(() => expect(document.documentElement).toHaveAttribute("data-theme", "dark"));
    await openPalette(user);
    await user.click(await option(user, "go:theme"));
    await user.click(await option(user, "theme:light"));
    await waitFor(() => expect(document.documentElement).toHaveAttribute("data-theme", "light"));
    await openPalette(user);
    await user.click(await option(user, "go:theme"));
    await user.click(await option(user, "theme:system"));
    await waitFor(() => expect(document.documentElement).not.toHaveAttribute("data-theme"));
  });

  it("opens the list of keyboard shortcuts", async () => {
    signedIn();
    const { user } = await renderApp(`/orgs/${ORG}/projects`);
    await openPalette(user);
    await user.click(await option(user, "help:shortcuts"));
    const sheet = await screen.findByRole("dialog", { name: "Keyboard shortcuts" });
    expect(within(sheet).getByText("Single keys work when no field has focus.")).toBeInTheDocument();
    expect(within(sheet).getByText("Organization audit log")).toBeInTheDocument();
  });

  it("opens the documentation in a new tab", async () => {
    signedIn();
    const followed: HTMLAnchorElement[] = [];
    const click = vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(function (this: HTMLAnchorElement) {
      followed.push(this);
    });
    const { user } = await renderApp(`/orgs/${ORG}/projects`);
    await openPalette(user);
    await user.click(await option(user, "help:docs"));
    expect(followed.map((a) => [a.href, a.target, a.rel])).toEqual([["https://docs.kaeso.app/", "_blank", "noopener noreferrer"]]);
    click.mockRestore();
  });

  it("opens the feedback dialog where the instance takes feedback", async () => {
    signedIn({ session: whoAmI({ feedback: true }) });
    const { user } = await renderApp(`/orgs/${ORG}/projects`);
    await openPalette(user);
    await user.click(await option(user, "help:feedback"));
    expect(await screen.findByRole("dialog", { name: "Send feedback" })).toBeInTheDocument();
  });

  it("offers no feedback where the instance takes none", async () => {
    signedIn();
    const { user } = await renderApp(`/orgs/${ORG}/projects`);
    await openPalette(user);
    expect(await optionIds(user)).not.toContain("help:feedback");
  });

  it("offers only the account and the theme to someone outside every organization", async () => {
    signedIn({ session: whoAmI({ memberships: [] }), memberships: [] });
    const { user } = await renderApp("/");
    await openPaletteIn(user, "Console");
    const ids = await optionIds(user);
    expect(ids).toEqual(expect.arrayContaining(["account:profile", "go:theme", "help:shortcuts"]));
    expect(ids.some((id) => /^(page|org|org-settings|create|switch):/.test(id))).toBe(false);
    expect(requests("GET", "orgs/:org/projects")).toHaveLength(0);
  });

  it("works in the last place from settings", async () => {
    signedIn();
    projectData();
    on("GET", "me", me());
    window.localStorage.setItem("kaeso:last", JSON.stringify({ org: ORG, project: OTHER_PROJECT }));
    const { user, router } = await renderApp("/settings/account/profile");
    await openPaletteIn(user, "Settings");
    await user.keyboard("api keys");
    await user.click(await option(user, "page:keys"));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${OTHER_PROJECT}/keys`));
  });

  it("picks no project for the person from settings when there is no last place", async () => {
    const globex = { org_id: "org_globex", org_name: "Globex" };
    signedIn({
      session: whoAmI({ memberships: [membership(), membership(globex)] }),
      memberships: [myMembership(), myMembership({ ...globex, projects: [] })],
    });
    projectData();
    on("GET", "me", me());
    const { user, router } = await renderApp("/settings/account/profile");
    await openPaletteIn(user, "Settings");
    expect((await onPage(user, "go:pages")).filter((id) => id.startsWith("page:"))).toEqual([]);
    await user.click(await option(user, "org:providers"));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/providers`));
  });

  it("offers the organization's pages, not another organization's project, on its settings pages", async () => {
    const globex = { org_id: "org_globex", org_name: "Globex" };
    signedIn({
      session: whoAmI({ memberships: [membership(globex), membership()] }),
      memberships: [myMembership({ ...globex, projects: [] }), myMembership()],
    });
    projectData();
    on("GET", "me", me());
    window.localStorage.setItem("kaeso:last", JSON.stringify({ org: "org_globex", project: "proj_globex" }));
    const { user, router } = await renderApp(`/settings/orgs/${ORG}/general`);
    await openPaletteIn(user, "Settings");
    expect((await onPage(user, "go:pages")).filter((id) => id.startsWith("page:"))).toEqual([]);
    await user.click(await option(user, "org:providers"));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/providers`));
  });

  it("finds a page by another word for it, by a mistyped one, and by the project or area it is in", async () => {
    signedIn();
    projectData();
    const { user } = await renderApp(LIMITS);
    await openPalette(user);
    const input = screen.getByPlaceholderText(PLACEHOLDER);
    for (const [typed, id] of [
      ["budget", "page:limits"],
      ["team", "page:members"],
      ["reqest logs", "page:logs"],
    ] as const) {
      await user.clear(input);
      await user.type(input, typed);
      const first = await option(user, id);
      expect(group("Pages").getAllByRole("option").map(idOf)[0]).toBe(id);
      expect(first).toHaveTextContent("Checkout");
    }
    await user.clear(input);
    await user.type(input, "budget");
    // Someone who looks for a thing goes to it first; what creates one stands below.
    expect((await optionIds(user)).filter((id) => /limits?$/.test(id))).toEqual(["page:limits", "org-settings:limits"]);
    await user.clear(input);
    await user.type(input, "team");
    const team = await optionIds(user);
    expect(team.indexOf("page:members")).toBeLessThan(team.indexOf("create:invite"));
    await user.clear(input);
    await user.type(input, "members organization settings");
    expect(await optionIds(user)).toContain("org-settings:members");
  });

  it("finds a settings page by whose it is, and Settings itself apart from the project's", async () => {
    signedIn();
    projectData();
    const { user, router } = await renderApp(LIMITS);
    await openPalette(user);
    const input = screen.getByPlaceholderText(PLACEHOLDER);
    await user.type(input, "northwind audit");
    expect((await optionIds(user))[0]).toBe("org-settings:audit-log");
    await user.clear(input);
    await user.type(input, "instance updates");
    expect((await optionIds(user))[0]).toBe("instance:updates");
    await user.clear(input);
    await user.type(input, "settings");
    expect((await optionIds(user)).slice(0, 2)).toEqual(["page:settings", "settings:all"]);
    expect(await option(user, "page:settings")).toHaveTextContent("Checkout assistant");
    const all = await option(user, "settings:all");
    expect(all).toHaveTextContent("All settings");
    await user.click(all);
    await waitFor(() => expect(router.state.location.pathname).toBe("/settings/account/profile"));
  });

  it("starts with what was opened last, and lists it once under a search, also what no list holds any more", async () => {
    signedIn();
    projectData({ keys: [apiKey({ name: "north-web" }), apiKey({ id: "key_1", name: "north-1" })] });
    const recent = (n: number, href: string) => ({ kind: "key", id: `key_${n}`, label: `north-${n}`, href });
    window.localStorage.setItem(
      "kaeso:recent",
      JSON.stringify([1, 2, 3, 4, 5].map((n) => recent(n, `/orgs/${ORG}/projects/${n === 5 ? OTHER_PROJECT : PROJECT}/keys?key=key_${n}`))),
    );
    const { user } = await renderApp(LIMITS);
    await openPalette(user);
    expect(group("Recent").getAllByRole("option")).toHaveLength(4);
    expect(await optionIds(user)).not.toContain("page:overview");
    await user.type(screen.getByPlaceholderText(PLACEHOLDER), "north");
    await screen.findByRole("option", { name: "north-web" });
    expect(group("Recent").getAllByRole("option")).toHaveLength(5);
    expect(group("Recent").getByRole("option", { name: /^north-5\s*, Key · Support triage$/ })).toBeInTheDocument();
    expect(group("API keys").getAllByRole("option")).toHaveLength(1);
  });

  it("goes on in the documentation with what was typed, but never with a secret or an id", async () => {
    signedIn();
    projectData();
    const followed: string[] = [];
    const click = vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(function (this: HTMLAnchorElement) {
      followed.push(this.href);
    });
    const { user } = await renderApp(LIMITS);
    await openPalette(user);
    const input = screen.getByPlaceholderText(PLACEHOLDER);
    for (const pasted of [`sk-kso-AbC123${"x".repeat(42)}`, "fw_3ZkQ9wXb7LmN2pRt5VyC8a", "req_01m7g2tr3hegy8qg6fav4nea97", "a long text ".repeat(9)]) {
      await user.clear(input);
      await user.paste(pasted);
      expect(screen.queryByRole("option", { name: /documentation/ })).not.toBeInTheDocument();
    }
    await user.clear(input);
    await user.type(input, "zz & co");
    expect(await screen.findByRole("group", { name: "No results for “zz & co”" })).toBeInTheDocument();
    await user.click(screen.getByRole("option", { name: "Search the documentation for “zz & co”" }));
    expect(followed).toEqual(["https://docs.kaeso.app/?search=zz%20%26%20co"]);
    click.mockRestore();
  });

  it("names a model once, with its provider, and its id only where that says something else", async () => {
    signedIn();
    projectData({
      models: [
        catalogueModel({ id: "cm_a", provider: "openai", model_id: "north-5", effective: { display_name: "North 5" } }),
        catalogueModel({ id: "cm_b", provider: "openai", model_id: "vendor/north-oss", effective: { display_name: "North OSS 120B" } }),
      ],
    });
    const { user } = await renderApp(LIMITS);
    await openPalette(user);
    await user.type(screen.getByPlaceholderText(PLACEHOLDER), "north");
    expect(await screen.findByRole("option", { name: /^North 5\s*, OpenAI$/ })).toBeInTheDocument();
    expect(screen.getByRole("option", { name: /^North OSS 120B\s*, OpenAI · vendor\/north-oss$/ })).toBeInTheDocument();
  });
});
