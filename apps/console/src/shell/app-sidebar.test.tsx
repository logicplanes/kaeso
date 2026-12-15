import { screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import {
  ALL_PROJECT_RIGHTS,
  ORG,
  OTHER_PROJECT,
  PROJECT,
  membership,
  myMembership,
  project,
  signedIn,
  signedOut,
  user as person,
  whoAmI,
} from "~/test/fixtures";
import { notifications } from "~/test/fixtures/org";
import { apiError, noContent, on, page, requests } from "~/test/network";
import { renderApp } from "~/test/render";
import { setViewAs } from "~/auth/view-as";
import { atFixtureTime } from "~/test/clock";
import { expectDisabledBecause } from "~/test/disabled";

atFixtureTime();

const sidebar = () => screen.getByRole("navigation", { name: "Console" });
// A project's row and the pages it holds.
const branchOf = (row: HTMLElement) => within(row.closest("li") ?? row);

describe("the tree in a project", () => {
  it("opens the current project with its first pages, the rest under More, only those the person may open", async () => {
    signedIn({ projectRights: ALL_PROJECT_RIGHTS.filter((r) => r !== "keys.all.view" && r !== "project.audit_log.view") });
    on("GET", "orgs/:org/projects/:project/limits", page([]));
    await renderApp(`/orgs/${ORG}/projects/${PROJECT}/limits`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    const branch = await within(nav).findByRole("button", { name: "Checkout assistant" });
    expect(branch).toHaveAttribute("aria-expanded", "true");
    const tree = branchOf(branch);
    await tree.findByRole("link", { name: "Limits" });
    const base = `/orgs/${ORG}/projects/${PROJECT}`;
    const pages = branchOf(branch)
      .getAllByRole("link")
      .map((link) => link.textContent);
    expect(pages.slice(0, 4)).toEqual(["Overview", "Request logs", "Playground", "Models"]);
    expect(within(nav).getAllByRole("button", { name: "More" }).at(-1)).toHaveAttribute("aria-expanded", "true");
    expect(pages.slice(4)).toEqual(["Analytics", "Evals", "Prompts", "Tools", "Sources", "Limits", "Members", "Service accounts", "Settings"]);
    expect(within(nav).getByRole("link", { name: "Request logs" })).toHaveAttribute("href", `${base}/logs`);
    expect(tree.getByRole("link", { name: "Limits" })).toHaveAttribute("aria-current", "page");
    expect(
      within(nav)
        .getAllByRole("link", { name: "Overview" })
        .map((l) => l.getAttribute("href")),
    ).toEqual([`/orgs/${ORG}`, base]);
    expect(within(nav).queryByRole("link", { name: "API keys" })).not.toBeInTheDocument();
  });

  it("keeps More folded on a first page, folds the other projects, and remembers what the person opens", async () => {
    signedIn({ projects: [project(), project({ id: OTHER_PROJECT, name: "Support triage" })] });
    const { user } = await renderApp(`/orgs/${ORG}/projects/${PROJECT}`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    const own = await within(nav).findByRole("button", { name: "Checkout assistant" });
    expect(own).toHaveAttribute("aria-expanded", "true");
    expect(await branchOf(own).findByRole("button", { name: "More" })).toHaveAttribute("aria-expanded", "false");
    const other = within(nav).getByRole("button", { name: "Support triage" });
    expect(other).toHaveAttribute("aria-expanded", "false");
    await user.click(other);
    expect(other).toHaveAttribute("aria-expanded", "true");
    expect(localStorage.getItem(`kaeso:kaeso:sidebar:group:project:${OTHER_PROJECT}`)).toBe("true");
    await waitFor(() => expect(branchOf(other).getByRole("link", { name: "Overview" })).toHaveAttribute("href", `/orgs/${ORG}/projects/${OTHER_PROJECT}`));
  });

  it("folds a section from its name and remembers it", async () => {
    signedIn();
    const { user } = await renderApp(`/orgs/${ORG}`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    const fold = await within(nav).findByRole("button", { name: "Organization" });
    expect(fold).toHaveAttribute("aria-expanded", "true");
    await user.click(fold);
    expect(fold).toHaveAttribute("aria-expanded", "false");
    expect(localStorage.getItem("kaeso:kaeso:sidebar:group:organization")).toBe("false");
    expect(within(nav).queryByRole("link", { name: "Providers" })).not.toBeInTheDocument();
  });

  it("names an organization the person isn't in plainly, then leaves it", async () => {
    signedIn();
    let release = () => {};
    const held = new Promise<void>((resolve) => (release = resolve));
    let calls = 0;
    on("GET", "auth/session", async () => {
      calls += 1;
      if (calls > 1) await held;
      return whoAmI();
    });
    on("GET", "orgs/:org/projects/:project/limits", page([]));
    const { router } = await renderApp(`/orgs/org_other/projects/${PROJECT}/limits`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    expect(await within(nav).findByRole("link", { name: "All projects" })).toHaveAttribute("href", "/orgs/org_other/projects");
    release();
    expect(await notifications().findByText("That organization doesn't exist or you can't access it")).toBeInTheDocument();
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}`));
  });

  it("shows the organization's pages and no project's when the project doesn't exist", async () => {
    signedIn();
    on("GET", "orgs/:org/projects/:project", apiError(404, "not_found", "No project proj_gone in this organization."));
    await renderApp(`/orgs/${ORG}/projects/proj_gone`);
    expect(await screen.findByText("This doesn't exist or was removed")).toBeInTheDocument();
    expect(await within(sidebar()).findByRole("link", { name: "Overview" })).toHaveAttribute("href", `/orgs/${ORG}`);
    expect(within(sidebar()).queryByRole("link", { name: "Playground" })).not.toBeInTheDocument();
  });

  it("keeps the project's pages when the project fails to load for a passing reason", async () => {
    signedIn();
    on("GET", "orgs/:org/projects/:project", apiError(500, "internal", "The gateway hit an error."));
    await renderApp(`/orgs/${ORG}/projects/${PROJECT}`);
    expect(await screen.findByText("This page couldn't load")).toBeInTheDocument();
    expect(await within(sidebar()).findByRole("link", { name: "Playground" })).toBeInTheDocument();
  });

  it("names the project it is in even when the organization's list leaves it out", async () => {
    signedIn({ projects: [project({ id: OTHER_PROJECT, name: "Support triage" })] });
    on("GET", "orgs/:org/projects/:project", project());
    on("GET", "orgs/:org/projects/:project/limits", page([]));
    await renderApp(`/orgs/${ORG}/projects/${PROJECT}/limits`);
    expect(await within(sidebar()).findByRole("button", { name: "Checkout assistant" })).toHaveAttribute("aria-expanded", "true");
    expect((await within(sidebar()).findAllByRole("link", { name: "Limits" })).at(-1)).toHaveAttribute("aria-current", "page");
  });
});

describe("the tree in an organization", () => {
  it("shows the organization's pages the person may see and every project, folded", async () => {
    const rights = membership().rights.filter((r) => r !== "provider_credentials.view");
    signedIn({ session: whoAmI({ memberships: [membership({ rights })] }) });
    await renderApp(`/orgs/${ORG}/projects`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    expect(within(nav).getByText("Northwind Labs", { selector: ".sidebar-panel *" })).toBeInTheDocument();
    expect(within(nav).getByRole("link", { name: "Overview" })).toHaveAttribute("href", `/orgs/${ORG}`);
    expect(await within(nav).findByRole("link", { name: "All projects" })).toHaveAttribute("aria-current", "page");
    expect(within(nav).queryByRole("link", { name: "Providers" })).not.toBeInTheDocument();
    expect(await within(nav).findByRole("button", { name: "Support triage" })).toHaveAttribute("aria-expanded", "false");
    expect(within(nav).getByRole("button", { name: "Checkout assistant" })).toHaveAttribute("aria-expanded", "false");
  });

  it("lists the organization's providers and MCP servers, then its members, limits and other settings under More", async () => {
    const rights = membership().rights.filter((r) => r !== "audit_log.view");
    signedIn({ session: whoAmI({ memberships: [membership({ rights })] }) });
    const { user } = await renderApp(`/orgs/${ORG}`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    const section = await within(nav).findByRole("group", { name: "Organization" });
    expect(
      within(section)
        .getAllByRole("link")
        .map((l) => l.textContent),
    ).toEqual(["Providers", "MCP servers"]);
    const more = within(section).getByRole("button", { name: "More" });
    expect(more).toHaveAttribute("aria-expanded", "false");
    await user.click(more);
    expect(
      within(section)
        .getAllByRole("link")
        .map((l) => l.textContent)
        .slice(2, 6),
    ).toEqual(["Members", "Limits", "Settings", "Security"]);
    expect(within(section).getByRole("link", { name: "Members" })).toHaveAttribute("href", `/settings/orgs/${ORG}/members`);
    expect(within(section).getByRole("link", { name: "Settings" })).toHaveAttribute("href", `/settings/orgs/${ORG}/general`);
    expect(within(section).getByRole("link", { name: "Guardrails" })).toHaveAttribute("href", `/settings/orgs/${ORG}/guardrails`);
    expect(within(nav).queryByRole("link", { name: "Audit log" })).not.toBeInTheDocument();
  });

  it("leaves the organization's section out for a person who may open none of its pages", async () => {
    signedIn({ session: whoAmI({ memberships: [membership({ rights: [] })] }) });
    await renderApp(`/orgs/${ORG}`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    expect(within(nav).queryByRole("group", { name: "Organization" })).not.toBeInTheDocument();
  });

  it("lists projects past the first page", async () => {
    signedIn();
    on("GET", "orgs/:org/projects", ({ query }: { query: URLSearchParams }) =>
      query.get("after") === "cur_2" ? page([project({ id: "proj_late", name: "Late project" })]) : page([project()], "cur_2"),
    );
    await renderApp(`/orgs/${ORG}/projects`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    expect(await within(nav).findByRole("button", { name: "Late project" })).toBeInTheDocument();
    expect(within(nav).getByRole("button", { name: "Checkout assistant" })).toBeInTheDocument();
  });

  it("lists every project with its tile, however many, then All projects", async () => {
    signedIn();
    const many = Array.from({ length: 30 }, (_, i) => project({ id: `proj_${i}`, name: `Project ${i + 1}` }));
    on("GET", "orgs/:org/projects", page(many));
    await renderApp(`/orgs/${ORG}`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    const section = await within(nav).findByRole("group", { name: "Projects" });
    await within(section).findByRole("button", { name: "Project 30" });
    expect(within(section).getAllByRole("button", { expanded: false })).toHaveLength(30);
    expect(within(section).getAllByRole("link").at(-1)).toHaveTextContent("All projects");
  });

  it("opens the command palette from the rail's search", async () => {
    signedIn();
    const { user } = await renderApp(`/orgs/${ORG}/projects`);
    const search = await within(await screen.findByRole("navigation", { name: "Console" })).findByRole("button", { name: "Search" });
    await user.click(search);
    expect(await screen.findByPlaceholderText("Search pages, projects and members")).toBeInTheDocument();
  });

  it("opens the command palette from the rail's search on the welcome page, outside every organization", async () => {
    signedIn({ session: whoAmI({ memberships: [] }), memberships: [] });
    const { user } = await renderApp("/");
    await user.click(await within(await screen.findByRole("navigation", { name: "Console" })).findByRole("button", { name: "Search" }));
    expect(await screen.findByRole("dialog")).toBeInTheDocument();
  });
});

describe("the New button", () => {
  const creator = () => whoAmI({ memberships: [membership({ rights: [...membership().rights, "projects.create"] })] });

  it("offers the page's own action first, then what the person may create in the project and the organization", async () => {
    signedIn({ session: creator() });
    on("GET", "orgs/:org/projects/:project/limits", page([]));
    const { user } = await renderApp(`/orgs/${ORG}/projects/${PROJECT}/limits`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    await user.click(await within(nav).findByRole("button", { name: "New" }));
    const menu = await screen.findByRole("menu");
    const base = `/orgs/${ORG}/projects/${PROJECT}`;
    expect(
      within(menu)
        .getAllByRole("menuitem")
        .map((i) => i.textContent?.replace(/C$/, "")),
    ).toEqual(["Add limit", "Create key", "Create service account", "Create project", "Invite members", "Create organization"]);
    expect(within(menu).getByRole("group", { name: "Checkout assistant" })).toContainElement(within(menu).getByRole("menuitem", { name: "Create key" }));
    expect(within(menu).getByRole("menuitem", { name: "Create key" })).toHaveAttribute("href", `${base}/keys?create=true`);
    expect(within(menu).getByRole("menuitem", { name: "Create project" })).toHaveAttribute("href", `/orgs/${ORG}/projects?create=true`);
    expect(within(menu).getByRole("menuitem", { name: "Invite members" })).toHaveAttribute("href", `/settings/orgs/${ORG}/members?invite=true`);
    await user.click(within(menu).getByRole("menuitem", { name: /Add limit/ }));
    expect(await screen.findByRole("dialog")).toBeInTheDocument();
  });

  it("leaves out the flow the page already offers", async () => {
    signedIn({ session: creator() });
    const { user } = await renderApp(`/orgs/${ORG}/projects`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    await user.click(await within(nav).findByRole("button", { name: "New" }));
    const menu = await screen.findByRole("menu");
    expect(within(menu).getAllByRole("menuitem", { name: /Create project/ })).toHaveLength(1);
    expect(within(menu).getByRole("menuitem", { name: /Create project/ })).not.toHaveAttribute("href");
  });

  it("doesn't show when there is nothing the person may create", async () => {
    signedIn({ session: whoAmI({ memberships: [membership({ rights: ["org.view"] })], can_create_orgs: false }) });
    await renderApp(`/orgs/${ORG}`);
    await screen.findByText("Northwind Labs", { selector: ".sidebar-panel *" });
    expect(screen.queryByRole("button", { name: "New" })).not.toBeInTheDocument();
  });
});

describe("the organization's own menu", () => {
  it("opens the organization's settings and hides the sidebar, as the rail's Home does", async () => {
    signedIn();
    const { user } = await renderApp(`/orgs/${ORG}`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    await user.click(await within(nav).findByRole("button", { name: "Organization actions" }));
    const menu = await screen.findByRole("menu");
    expect(within(menu).getByRole("menuitem", { name: "Organization settings" })).toHaveAttribute("href", `/settings/orgs/${ORG}/general`);
    await user.click(within(menu).getByRole("menuitem", { name: /Hide sidebar/ }));
    expect(within(nav).getByRole("button", { name: "Home" })).toHaveAttribute("aria-expanded", "false");
  });
});
describe("the organization switcher", () => {
  it("switches organization by each one's picture and name, and links to its settings", async () => {
    const second = membership({ org_id: "org_globex", org_name: "Globex" });
    signedIn({
      session: whoAmI({ memberships: [membership(), second] }),
      memberships: [myMembership(), myMembership({ org_id: "org_globex", org_name: "Globex" })],
    });
    const { user, router } = await renderApp(`/orgs/${ORG}/projects`);
    await user.click(await screen.findByRole("button", { name: "Northwind Labs", description: "Switch or open settings" }));
    const menu = await screen.findByRole("menu");
    expect(within(menu).getByRole("menuitem", { name: "Organization settings" })).toHaveAttribute("href", `/settings/orgs/${ORG}/general`);
    expect(within(menu).queryByRole("menuitem", { name: "Sign out" })).not.toBeInTheDocument();
    expect(within(menu).getByRole("menuitemradio", { name: "Globex" })).toHaveTextContent(/^GGlobex$/);
    await user.click(within(menu).getByRole("menuitemradio", { name: "Globex" }));
    await waitFor(() => expect(router.state.location.pathname).toBe("/orgs/org_globex"));
  });

  it("shows when an organization is scheduled for deletion", async () => {
    const doomed = membership({ org_state: "scheduled_for_deletion", org_deletion_due_at: "2026-10-20T12:00:00Z" });
    signedIn({
      session: whoAmI({ memberships: [doomed, membership({ org_id: "org_globex", org_name: "Globex" })], can_create_orgs: false }),
      memberships: [
        myMembership({ org_state: "scheduled_for_deletion", org_deletion_due_at: "2026-10-20T12:00:00Z" }),
        myMembership({ org_id: "org_globex", org_name: "Globex" }),
      ],
    });
    const { user } = await renderApp(`/orgs/${ORG}/projects`);
    const switcher = await screen.findByRole("button", { name: "Northwind Labs Deletion on 20 Oct", description: "Switch or open settings" });
    expect(switcher).toHaveTextContent("Deletion on 20 Oct");
    await user.click(switcher);
    const menu = await screen.findByRole("menu");
    expect(within(menu).getByRole("menuitemradio", { name: /Northwind Labs/ })).toHaveTextContent("Deletion on 20 Oct");
    expect(within(menu).queryByRole("menuitem", { name: "Create organization" })).not.toBeInTheDocument();
  });

  it("leaves out the organization list for a person in one organization who can't create more", async () => {
    signedIn({ session: whoAmI({ can_create_orgs: false, user: { ...whoAmI().user, is_instance_admin: false } }) });
    const { user } = await renderApp(`/orgs/${ORG}/projects`);
    await user.click(await screen.findByRole("button", { name: "Northwind Labs", description: "Switch or open settings" }));
    const menu = await screen.findByRole("menu");
    expect(within(menu).queryByRole("menuitemradio")).not.toBeInTheDocument();
    expect(within(menu).queryByRole("menuitem", { name: "Create organization" })).not.toBeInTheDocument();
    expect(within(menu).getByRole("menuitem", { name: "Organization settings" })).toBeInTheDocument();
  });
});

describe("the rail", () => {
  it("holds the organization, Home, Search and Settings, then the documentation, the budget and the person, and Home hides the panel", async () => {
    signedIn();
    const { user } = await renderApp(`/orgs/${ORG}/projects`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    const areas = within(nav).getByRole("list", { name: "Areas" });
    const org = within(nav).getByRole("button", { name: "Northwind Labs", description: "Switch or open settings" });
    const home = within(areas).getByRole("button", { name: "Home" });
    const settings = within(areas).getByRole("link", { name: "Settings" });
    const docs = within(nav).getByRole("link", { name: "Documentation (opens in a new tab)" });
    const account = await within(nav).findByRole("button", { name: /^Ada Okafor/, description: "Account and sign out" });
    expect(within(areas).getByRole("button", { name: "Search" })).toBeInTheDocument();
    expect(settings).toHaveAttribute("href", `/settings/orgs/${ORG}/general`);
    expect(docs).toHaveAttribute("href", "https://docs.kaeso.app/");
    for (const [a, b] of [
      [org, home],
      [settings, docs],
      [docs, account],
    ] as const)
      expect(a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(home).toHaveAttribute("aria-current", "true");
    expect(home).toHaveAttribute("aria-expanded", "true");
    await user.click(home);
    expect(home).toHaveAttribute("aria-expanded", "false");
    expect(within(nav).queryByRole("link", { name: "All projects" })).not.toBeInTheDocument();
    await user.click(home);
    expect(within(nav).getByRole("link", { name: "All projects" })).toBeInTheDocument();
  });

  it("leads Home back to the last place from the settings, where Settings is the current area", async () => {
    signedIn();
    window.localStorage.setItem("kaeso:last", JSON.stringify({ org: ORG, project: PROJECT }));
    await renderApp(`/settings/account/profile`);
    const nav = await screen.findByRole("navigation", { name: "Settings" });
    expect(within(nav).getByText("Settings", { selector: ".sidebar-panel *" })).toBeInTheDocument();
    expect(within(nav).getByRole("button", { name: "Settings" })).toHaveAttribute("aria-current", "true");
    expect(within(nav).getByRole("link", { name: "Home" })).toHaveAttribute("href", `/orgs/${ORG}/projects/${PROJECT}`);
  });
});

describe("the account switcher", () => {
  it("names the person and links to the account and the instance", async () => {
    signedIn();
    const { user } = await renderApp(`/orgs/${ORG}/projects`);
    await user.click(await screen.findByRole("button", { name: /^Ada Okafor/, description: "Account and sign out" }));
    const menu = await screen.findByRole("menu");
    expect(screen.getByText("owner@example.com")).toBeInTheDocument();
    expect(within(menu).getByRole("menuitem", { name: "Account settings" })).toHaveAttribute("href", "/settings/account/profile");
    expect(within(menu).getByRole("menuitem", { name: "Instance" })).toHaveAttribute("href", "/settings/instance/general");
    expect(
      within(menu)
        .getAllByRole("menuitemradio")
        .map((i) => i.textContent),
    ).toEqual(["System", "Light", "Dark"]);
  });

  it("shows the person's role in the organization under their name, and their address outside one", async () => {
    signedIn();
    await renderApp(`/orgs/${ORG}/projects`);
    const card = await screen.findByRole("button", { name: "Ada Okafor Owner", description: "Account and sign out" });
    expect(within(card).getByText("Owner")).toHaveClass("sr-only");
  });

  it("chooses the theme from the account menu and keeps it", async () => {
    signedIn();
    const { user } = await renderApp(`/orgs/${ORG}/projects`);
    await user.click(await screen.findByRole("button", { name: /^Ada Okafor/, description: "Account and sign out" }));
    const menu = await screen.findByRole("menu");
    expect(within(menu).getByRole("group", { name: "Theme" })).toBeInTheDocument();
    await user.click(within(menu).getByRole("menuitemradio", { name: "Dark" }));
    await waitFor(() => expect(localStorage.getItem("kaeso:theme")).toBe("dark"));
    expect(document.documentElement).toHaveAttribute("data-theme", "dark");
  });

  it.each(["macos", "windows", "linux"] as const)("switches to another instance from the Kaeso app on %s, and only there", async (platform) => {
    const posted: Record<string, unknown>[] = [];
    Object.defineProperty(window, "kaesoShell", { configurable: true, value: { platform, post: (m: Record<string, unknown>) => posted.push(m) } });
    try {
      signedIn();
      const { user } = await renderApp(`/orgs/${ORG}/projects`);
      await user.click(await screen.findByRole("button", { name: /^Ada Okafor/, description: "Account and sign out" }));
      const menu = await screen.findByRole("menu");
      const items = within(menu)
        .getAllByRole("menuitem")
        .map((i) => i.textContent);
      expect(items.slice(-2)).toEqual(["Switch", "Sign out"]);
      await user.click(within(menu).getByRole("menuitem", { name: "Switch" }));
      expect(posted).toEqual([{ type: "switch-instance" }]);
    } finally {
      Reflect.deleteProperty(window, "kaesoShell");
    }
  });

  it("offers no instance switch in a browser", async () => {
    signedIn();
    const { user } = await renderApp(`/orgs/${ORG}/projects`);
    await user.click(await screen.findByRole("button", { name: /^Ada Okafor/, description: "Account and sign out" }));
    const menu = await screen.findByRole("menu");
    expect(within(menu).queryByRole("menuitem", { name: "Switch" })).not.toBeInTheDocument();
  });

  it("leaves out the instance for a person who doesn't run it", async () => {
    signedIn({ session: whoAmI({ user: { ...whoAmI().user, is_instance_admin: false } }) });
    const { user } = await renderApp(`/orgs/${ORG}/projects`);
    await user.click(await screen.findByRole("button", { name: /^Ada Okafor/, description: "Account and sign out" }));
    const menu = await screen.findByRole("menu");
    expect(within(menu).queryByRole("menuitem", { name: "Instance" })).not.toBeInTheDocument();
    expect(within(menu).getByRole("menuitem", { name: "Sign out" })).toBeInTheDocument();
  });

  it("creates an organization and opens it", async () => {
    let created = false;
    signedIn();
    const initech = membership({ org_id: "org_new", org_name: "Initech" });
    on("GET", "auth/session", () => whoAmI({ memberships: created ? [membership(), initech] : [membership()] }));
    on("GET", "me/memberships", () => ({ data: created ? [myMembership(), myMembership({ org_id: "org_new", org_name: "Initech" })] : [myMembership()] }));
    on("POST", "me/orgs", () => {
      created = true;
      return { id: "org_new", name: "Initech" };
    });
    const { user, router } = await renderApp(`/orgs/${ORG}/projects`);
    await user.click(await screen.findByRole("button", { name: "Northwind Labs", description: "Switch or open settings" }));
    await user.click(await screen.findByRole("menuitem", { name: "Create organization" }));
    const dialog = await screen.findByRole("dialog", { name: "Create organization" });
    const create = within(dialog).getByRole("button", { name: "Create organization" });
    expectDisabledBecause(create, "Give the organization a name");
    await user.type(within(dialog).getByRole("textbox", { name: "Name" }), "  Initech  ");
    await user.click(create);
    expect(await within(screen.getByRole("region", { name: "Notifications" })).findByText("Organization created")).toBeInTheDocument();
    expect(requests("POST", "me/orgs")[0]?.body).toEqual({ name: "Initech" });
    await waitFor(() => expect(router.state.location.pathname).toBe("/orgs/org_new"));
  });

  it("shows the gateway's word on the name under the field until the name changes", async () => {
    signedIn();
    on("POST", "me/orgs", apiError(400, "invalid_request", "A name has at most 100 characters.", { param: "name" }));
    const { user } = await renderApp(`/orgs/${ORG}/projects`);
    await user.click(await screen.findByRole("button", { name: "Northwind Labs", description: "Switch or open settings" }));
    await user.click(await screen.findByRole("menuitem", { name: "Create organization" }));
    const dialog = await screen.findByRole("dialog", { name: "Create organization" });
    const name = within(dialog).getByRole("textbox", { name: "Name" });
    await user.type(name, "Initech");
    await user.click(within(dialog).getByRole("button", { name: "Create organization" }));
    await waitFor(() => expect(name).toHaveAccessibleDescription("A name has at most 100 characters."));
    expect(name).toHaveAttribute("aria-invalid", "true");
    await user.type(name, "s");
    expect(name).not.toHaveAttribute("aria-invalid");
    expect(within(dialog).queryByText("A name has at most 100 characters.")).not.toBeInTheDocument();
  });

  it("closes the dialog when the gateway refuses to create an organization", async () => {
    signedIn();
    on("POST", "me/orgs", apiError(403, "permission_denied", "You can't create organizations on this instance."));
    const { user } = await renderApp(`/orgs/${ORG}/projects`);
    await user.click(await screen.findByRole("button", { name: "Northwind Labs", description: "Switch or open settings" }));
    await user.click(await screen.findByRole("menuitem", { name: "Create organization" }));
    const dialog = await screen.findByRole("dialog", { name: "Create organization" });
    await user.type(within(dialog).getByRole("textbox", { name: "Name" }), "Initech");
    await user.click(within(dialog).getByRole("button", { name: "Create organization" }));
    expect((await screen.findAllByText("You can't create organizations on this instance.")).length).toBeGreaterThan(0);
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Create organization" })).not.toBeInTheDocument());
  });

  it("links the operator's legal pages above Sign out when the install sets them", async () => {
    const legal = { imprint_url: "https://example.com/imprint", privacy_url: "https://example.com/privacy" };
    signedIn({ session: whoAmI({ demo: true, legal }) });
    const { user } = await renderApp(`/orgs/${ORG}/projects`);
    await user.click(await screen.findByRole("button", { name: /^Ada Okafor/, description: "Account and sign out" }));
    const menu = await screen.findByRole("menu");
    expect(within(menu).getByRole("menuitem", { name: "Legal notice" })).toHaveAttribute("href", legal.imprint_url);
    expect(within(menu).getByRole("menuitem", { name: "Privacy" })).toHaveAttribute("href", legal.privacy_url);
    const items = within(menu)
      .getAllByRole("menuitem")
      .map((i) => i.textContent);
    expect(items.slice(-3)).toEqual(["Legal notice", "Privacy", "Sign out"]);
  });

  it("links the installation guide from a demo's account menu, in the console's language", async () => {
    signedIn({ session: whoAmI({ demo: true }) });
    const { user } = await renderApp(`/orgs/${ORG}/projects`, { locale: "de" });
    await user.click(await screen.findByRole("button", { name: /^Ada Okafor/, description: "Konto und Abmelden" }));
    const menu = await screen.findByRole("menu");
    expect(within(menu).getByRole("menuitem", { name: "Kaeso installieren" })).toHaveAttribute("href", "https://docs.kaeso.app/de/self-hosting/installation");
  });

  it("shows no installation guide and no demo notice on an install that isn't a demo", async () => {
    signedIn();
    const { user } = await renderApp(`/orgs/${ORG}/projects`);
    await user.click(await screen.findByRole("button", { name: /^Ada Okafor/, description: "Account and sign out" }));
    const menu = await screen.findByRole("menu");
    expect(within(menu).queryByRole("menuitem", { name: "Install Kaeso" })).not.toBeInTheDocument();
    expect(screen.queryByText(/read-only demo/)).not.toBeInTheDocument();
  });

  it("links no legal pages on an install that sets none, even a demo", async () => {
    signedIn({ session: whoAmI({ demo: true }) });
    const { user } = await renderApp(`/orgs/${ORG}/projects`);
    await user.click(await screen.findByRole("button", { name: /^Ada Okafor/, description: "Account and sign out" }));
    const menu = await screen.findByRole("menu");
    expect(within(menu).getByRole("menuitem", { name: "Sign out" })).toBeInTheDocument();
    expect(within(menu).queryByRole("menuitem", { name: /Legal notice|Privacy/ })).not.toBeInTheDocument();
  });

  it("goes to the sign-in page when the session had already ended", async () => {
    signedIn();
    const { user, router } = await renderApp(`/orgs/${ORG}/projects`);
    signedOut();
    on("POST", "auth/logout", apiError(401, "authentication", "Sign in to continue."));
    await user.click(await screen.findByRole("button", { name: /^Ada Okafor/, description: "Account and sign out" }));
    await user.click(await screen.findByRole("menuitem", { name: "Sign out" }));
    await waitFor(() => expect(router.state.location.pathname).toBe("/sign-in"));
  });

  it("lists what the person opened last in this organization under Recent, and nothing from another", async () => {
    signedIn();
    window.localStorage.setItem(
      "kaeso:recent",
      JSON.stringify([
        { kind: "key", id: "key_web", label: "checkout-web", href: `/orgs/${ORG}/projects/${PROJECT}/keys?key=key_web` },
        { kind: "model", id: "gpt", label: "GPT-6 Sol", href: "/orgs/org_globex/projects/proj_x/models?model=gpt" },
      ]),
    );
    await renderApp(`/orgs/${ORG}/projects`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    expect(within(nav).getByRole("link", { name: "checkout-web" })).toHaveAttribute("href", `/orgs/${ORG}/projects/${PROJECT}/keys?key=key_web`);
    expect(within(nav).queryByRole("link", { name: "GPT-6 Sol" })).not.toBeInTheDocument();
  });

  it("leaves Recent out while viewing as someone else, whose rights its links may not pass", async () => {
    signedIn();
    window.localStorage.setItem(
      "kaeso:recent",
      JSON.stringify([{ kind: "key", id: "key_web", label: "checkout-web", href: `/orgs/${ORG}/projects/${PROJECT}/keys?key=key_web` }]),
    );
    setViewAs({
      org: ORG,
      kind: "role",
      id: "role_auditor",
      name: "Auditor",
      role: { id: "role_auditor", kind: "custom", name: "Auditor" },
      rights: ["org.view", "projects.view.all"],
      everyProject: ["project.view"],
      projects: new Map(),
    });
    await renderApp(`/orgs/${ORG}/projects`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    expect(within(nav).queryByRole("link", { name: "checkout-web" })).not.toBeInTheDocument();
    setViewAs(null);
  });

  it("forgets the person's recent items and drafts on sign-out and keeps the theme", async () => {
    signedIn();
    on("POST", "auth/logout", () => {
      signedOut();
      return noContent();
    });
    window.localStorage.setItem("kaeso:recent", JSON.stringify([{ kind: "key", id: "key_web", label: "checkout-web", href: "/" }]));
    window.localStorage.setItem("kaeso:playground-draft:proj_checkout", "Where is order 4471?");
    window.localStorage.setItem("kaeso:theme", "dark");
    const { user, router } = await renderApp(`/orgs/${ORG}/projects`);
    await user.click(await screen.findByRole("button", { name: /^Ada Okafor/, description: "Account and sign out" }));
    await user.click(await screen.findByRole("menuitem", { name: "Sign out" }));
    await waitFor(() => expect(router.state.location.pathname).toBe("/sign-in"));
    expect(window.localStorage.getItem("kaeso:recent")).toBeNull();
    expect(window.localStorage.getItem("kaeso:playground-draft:proj_checkout")).toBeNull();
    expect(window.localStorage.getItem("kaeso:theme")).toBe("dark");
  });

  it("stays signed in and says the gateway can't be reached when something else answers", async () => {
    signedIn();
    on("POST", "auth/logout", () => new Response("<!doctype html><title>Portal</title>", { status: 200, headers: { "content-type": "text/html" } }));
    const { user, router } = await renderApp(`/orgs/${ORG}/projects`);
    await user.click(await screen.findByRole("button", { name: /^Ada Okafor/, description: "Account and sign out" }));
    await user.click(await screen.findByRole("menuitem", { name: "Sign out" }));
    expect((await notifications().findAllByText("Can't reach the gateway; try again.")).length).toBeGreaterThan(0);
    expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects`);
  });

  it("signs out and goes to the sign-in page", async () => {
    signedIn();
    on("POST", "auth/logout", () => {
      signedOut();
      return noContent();
    });
    const { user, router } = await renderApp(`/orgs/${ORG}/projects`);
    await user.click(await screen.findByRole("button", { name: /^Ada Okafor/, description: "Account and sign out" }));
    await user.click(await screen.findByRole("menuitem", { name: "Sign out" }));
    await waitFor(() => expect(router.state.location.pathname).toBe("/sign-in"));
    expect(requests("POST", "auth/logout")).toHaveLength(1);
    expect(await notifications().findByText("You're signed out")).toBeInTheDocument();
  });

  it("stays signed in and says why when signing out fails", async () => {
    signedIn();
    on("POST", "auth/logout", apiError(500, "internal", "The gateway hit an error."));
    const { user, router } = await renderApp(`/orgs/${ORG}/projects`);
    await user.click(await screen.findByRole("button", { name: /^Ada Okafor/, description: "Account and sign out" }));
    await user.click(await screen.findByRole("menuitem", { name: "Sign out" }));
    expect((await screen.findAllByText("The gateway hit an error.")).length).toBeGreaterThan(0);
    expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects`);
  });
});

describe("pictures in the sidebar", () => {
  it("shows the project's and the person's pictures", async () => {
    signedIn({
      session: whoAmI({ memberships: [membership({ org_avatar_url: "/avatars/org.webp" })], user: { ...whoAmI().user, avatar_url: "/avatars/ada.webp" } }),
      projects: [project({ avatar_url: "/avatars/checkout.webp" }), project({ id: OTHER_PROJECT, name: "Support triage" })],
    });
    const { container } = await renderApp(`/orgs/${ORG}`);
    await within(sidebar()).findByRole("button", { name: "Checkout assistant" });
    await waitFor(() => expect(container.querySelector('img[src="/avatars/checkout.webp"]')).not.toBeNull());
    expect(container.querySelector('img[src="/avatars/ada.webp"]')).not.toBeNull();
  });
});

describe("organization pictures in the switcher's menu", () => {
  it("shows each organization's picture, or its initial without one", async () => {
    const second = { org_id: "org_globex", org_name: "Globex" };
    signedIn({
      session: whoAmI({ memberships: [membership({ org_avatar_url: "/avatars/org.webp" }), membership(second)] }),
      memberships: [myMembership({ org_avatar_url: "/avatars/org.webp" }), myMembership(second)],
    });
    const { user } = await renderApp(`/orgs/${ORG}/projects`);
    await user.click(await screen.findByRole("button", { name: "Northwind Labs", description: "Switch or open settings" }));
    const menu = await screen.findByRole("menu");
    await waitFor(() =>
      expect(within(menu).getByRole("menuitemradio", { name: "Northwind Labs" }).querySelector('img[src="/avatars/org.webp"]')).not.toBeNull(),
    );
    expect(within(menu).getByRole("menuitemradio", { name: "Globex" })).toHaveTextContent(/^GGlobex$/);
  });
});

describe("the switcher for a person outside every organization", () => {
  it("shows the person's picture and offers only to create an organization", async () => {
    signedIn({ session: whoAmI({ memberships: [], user: person({ avatar_url: "/avatars/ada.webp" }) }), memberships: [] });
    const { user } = await renderApp("/");
    const switcher = await screen.findByRole("button", { name: /^Ada Okafor/, description: "Account and sign out" });
    expect(switcher).toHaveAccessibleName(`Ada Okafor ${whoAmI().user.email}`);
    await waitFor(() => expect(switcher.querySelector('img[src="/avatars/ada.webp"]')).not.toBeNull());
    await user.click(switcher);
    const menu = await screen.findByRole("menu");
    expect(within(menu).getByRole("menuitem", { name: "Create organization" })).toBeInTheDocument();
    expect(
      within(menu)
        .getAllByRole("menuitemradio")
        .map((i) => i.textContent),
    ).toEqual(["System", "Light", "Dark"]);
    expect(within(menu).queryByRole("menuitem", { name: "Organization settings" })).not.toBeInTheDocument();
    expect(within(menu).getByRole("menuitem", { name: "Account settings" })).toHaveAttribute("href", "/settings/account/profile");
  });
});

describe("the sidebar on an install without request logs", () => {
  it("leaves request logs out", async () => {
    signedIn({ session: whoAmI({ request_logs: false }) });
    on("GET", "orgs/:org/projects/:project/limits", page([]));
    await renderApp(`/orgs/${ORG}/projects/${PROJECT}/limits`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    await within(nav).findByRole("link", { name: "Playground" });
    expect(within(nav).queryByRole("link", { name: "Request logs" })).not.toBeInTheDocument();
  });
});

describe("the month's budget in the sidebar", () => {
  const month = (extra: Record<string, unknown> = {}) => ({
    id: "lim_month",
    kind: "spend_budget",
    level: "project",
    period: "month",
    rolling: null,
    models: [],
    providers: [],
    amount: "90",
    used: "32.4",
    currency: "USD",
    window_start: "2026-10-01T00:00:00Z",
    ...extra,
  });

  it("shows a project's month spend against its monthly budget as a ring and a share, and links its limits", async () => {
    signedIn();
    on("GET", "orgs/:org/projects/:project/limits", page([month()]));
    await renderApp(`/orgs/${ORG}/projects/${PROJECT}/logs`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    const row = await within(nav).findByRole("link", { name: "October budget, 36%, $32.40 of $90.00" });
    expect(row).toHaveAttribute("href", `/orgs/${ORG}/projects/${PROJECT}/limits`);
    expect(row.closest("[data-sidebar-rail]")).not.toBeNull();
    expect(row.querySelectorAll("circle")).toHaveLength(2);
  });

  it("shows nothing for a budget of another window, of some models, or to a person who can't see costs", async () => {
    signedIn({ projectRights: ALL_PROJECT_RIGHTS.filter((r) => r !== "costs.view") });
    on("GET", "orgs/:org/projects/:project/limits", page([month()]));
    await renderApp(`/orgs/${ORG}/projects/${PROJECT}/logs`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    await within(nav).findByRole("link", { name: "Request logs" });
    expect(within(nav).queryByRole("link", { name: /budget/ })).not.toBeInTheDocument();
    expect(requests("GET", "orgs/:org/projects/:project/limits")).toHaveLength(0);
  });

  it("leaves out a budget that counts only some models or resets at another time", async () => {
    signedIn();
    on(
      "GET",
      "orgs/:org/projects/:project/limits",
      page([month({ models: ["openai/gpt-5.4-mini"] }), month({ id: "lim_day", window_start: "2026-10-01T09:00:00Z" })]),
    );
    await renderApp(`/orgs/${ORG}/projects/${PROJECT}/logs`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    await within(nav).findByRole("link", { name: "Request logs" });
    await waitFor(() => expect(requests("GET", "orgs/:org/projects/:project/limits").length).toBeGreaterThan(0));
    expect(within(nav).queryByRole("link", { name: /budget/ })).not.toBeInTheDocument();
  });

  it("shows the organization's month budget over every project, in German, and links the organization's limits", async () => {
    signedIn();
    on("GET", "orgs/:org/limits", page([month({ level: undefined, projects: [], amount: "250", used: "275" })]));
    await renderApp(`/orgs/${ORG}`, { locale: "de" });
    const nav = await screen.findByRole("navigation", { name: "Konsole" });
    const row = await within(nav).findByRole("link", { name: /^Oktober-Budget, 110\s%/ });
    expect(row).toHaveAttribute("href", `/settings/orgs/${ORG}/limits`);
    expect(row.querySelectorAll("circle")[1]).toHaveAttribute("stroke", "var(--k-danger)");
  });

  it("starts the ring empty while the gateway doesn't know the month's use yet", async () => {
    signedIn();
    on("GET", "orgs/:org/projects/:project/limits", page([month({ used: null })]));
    await renderApp(`/orgs/${ORG}/projects/${PROJECT}/logs`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    const row = await within(nav).findByRole("link", { name: "October budget, 0%, $0.00 of $90.00" });
    expect(row.querySelectorAll("circle")).toHaveLength(1);
  });

  it("asks nothing about the organization's limits of a person who can't see its costs", async () => {
    const rights = membership().rights.filter((r) => r !== "costs.org.view");
    signedIn({ session: whoAmI({ memberships: [membership({ rights })] }) });
    on("GET", "orgs/:org/limits", page([month({ level: undefined, projects: [] })]));
    await renderApp(`/orgs/${ORG}`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    await within(nav).findByRole("button", { name: /^Ada Okafor/, description: "Account and sign out" });
    expect(within(nav).queryByRole("link", { name: /budget/ })).not.toBeInTheDocument();
    expect(requests("GET", "orgs/:org/limits")).toHaveLength(0);
  });

  it("leaves out an organization budget that counts only some projects", async () => {
    signedIn();
    on("GET", "orgs/:org/limits", page([month({ level: undefined, projects: [PROJECT] })]));
    await renderApp(`/orgs/${ORG}`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    await waitFor(() => expect(requests("GET", "orgs/:org/limits").length).toBeGreaterThan(0));
    await within(nav).findByRole("button", { name: /^Ada Okafor/, description: "Account and sign out" });
    expect(within(nav).queryByRole("link", { name: /budget/ })).not.toBeInTheDocument();
  });
});
