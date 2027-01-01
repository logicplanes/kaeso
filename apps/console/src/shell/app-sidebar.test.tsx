import { act, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, onTestFinished, vi } from "vitest";
import {
  ALL_PROJECT_RIGHTS,
  ORG,
  OTHER_PROJECT,
  PROJECT,
  membership,
  myMembership,
  myRights,
  project,
  signedIn,
  signedOut,
  user as person,
  whoAmI,
  without,
} from "~/test/fixtures";
import { credential, notifications } from "~/test/fixtures/org";
import { available, key } from "~/test/fixtures/instance-account";
import { limit } from "~/test/fixtures/project";
import { apiError, noContent, on, page, requests } from "~/test/network";
import { defined } from "~/test/defined";
import { onScreen } from "~/test/phone";
import { renderApp } from "~/test/render";
import { writeLast } from "./last";
import { queryClient } from "~/query";
import { setViewAs } from "~/auth/view-as";
import { atFixtureTime } from "~/test/clock";
import { expectDisabledBecause } from "~/test/disabled";

atFixtureTime();

afterEach(() => vi.restoreAllMocks());

const projectsGroup = async () => within(await screen.findByRole("navigation", { name: "Console" })).findByRole("group", { name: "Projects" });

const sidebar = () => screen.getByRole("navigation", { name: "Console" });
const railOf = (nav: HTMLElement) => defined(nav.querySelector<HTMLElement>("[data-sidebar-rail]"));
const panelOf = (nav: HTMLElement) => defined(nav.querySelector<HTMLElement>("[data-sidebar-panel]"));
const names = (part: HTMLElement) =>
  within(part)
    .getAllByRole("link")
    .map((link) => link.textContent);

describe("the sidebar in a project", () => {
  it("lists the project's pages the person holds rights for under its name", async () => {
    signedIn({ projectRights: without("keys.all.view", "keys.own.create", "keys.own.manage", "project.audit_log.view") });
    on("GET", "orgs/:org/projects/:project/limits", page([]));
    await renderApp(`/orgs/${ORG}/projects/${PROJECT}/limits`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    await within(nav).findByRole("link", { name: "Limits" });
    expect(within(nav).getByRole("link", { name: "Request logs" })).toHaveAttribute("href", `/orgs/${ORG}/projects/${PROJECT}/logs`);
    expect(within(nav).getByRole("link", { name: "Overview" })).toHaveAttribute("href", `/orgs/${ORG}/projects/${PROJECT}`);
    expect(within(nav).getByRole("link", { name: "Limits" })).toHaveAttribute("aria-current", "page");
    expect(within(nav).getByRole("link", { name: "Overview" })).not.toHaveAttribute("aria-current");
    expect(within(nav).queryByRole("link", { name: "API keys" })).not.toBeInTheDocument();
    expect(within(nav).queryByRole("link", { name: "Audit log" })).not.toBeInTheDocument();
    expect(await within(nav).findByRole("button", { name: "Checkout assistant", description: "Switch project" })).toBeInTheDocument();
  });

  it("groups the project's pages: what it does first, then what the gateway serves, then its administration", async () => {
    signedIn({ projectRights: ALL_PROJECT_RIGHTS.filter((r) => r !== "project.members.view") });
    on("GET", "orgs/:org/projects/:project/limits", page([]));
    await renderApp(`/orgs/${ORG}/projects/${PROJECT}/limits`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    expect(names(await within(nav).findByRole("group", { name: "Gateway" }))).toEqual(["API keys", "Models", "Prompts", "Tools", "Sources", "Limits"]);
    expect(names(within(nav).getByRole("group", { name: "Administration" }))).toEqual(["Service accounts", "Audit log", "Settings"]);
    expect(names(panelOf(nav)).slice(0, 5)).toEqual(["Overview", "Analytics", "Request logs", "Playground", "Evals"]);
  });

  it("leaves out the heading of a group none of whose pages the person may see", async () => {
    signedIn({ projectRights: ["usage.view", "limits.view"] });
    on("GET", "orgs/:org/projects/:project/limits", page([]));
    await renderApp(`/orgs/${ORG}/projects/${PROJECT}/limits`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    expect(await within(nav).findByRole("group", { name: "Gateway" })).toBeInTheDocument();
    expect(within(nav).queryByRole("group", { name: "Administration" })).not.toBeInTheDocument();
  });

  it("keeps a named group's heading when the person can open none of the pages above it", async () => {
    signedIn({ projectRights: ["limits.view", "project.view"] });
    on("GET", "orgs/:org/projects/:project/limits", page([]));
    await renderApp(`/orgs/${ORG}/projects/${PROJECT}/limits`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    const gateway = await within(nav).findByRole("group", { name: "Gateway" });
    expect(names(gateway)).toEqual(["Limits"]);
    expect(within(nav).getByRole("group", { name: "Administration" })).toHaveTextContent("Settings");
    expect(names(panelOf(nav))).toEqual(["Limits", "Settings"]);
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
    expect(await within(nav).findByRole("link", { name: "Home" })).toHaveAttribute("href", "/orgs/org_other");
    release();
    expect(await notifications().findByText("That organization doesn't exist or you can't access it")).toBeInTheDocument();
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}`));
  });

  it("shows the organization's pages instead of a nameless project when the project doesn't exist", async () => {
    signedIn();
    on("GET", "orgs/:org/projects/:project", apiError(404, "not_found", "No project proj_gone in this organization."));
    window.localStorage.setItem("kaeso:areas", JSON.stringify({ settings: "org/webhooks" }));
    await renderApp(`/orgs/${ORG}/projects/proj_gone`);
    expect(await screen.findByText("This doesn't exist or was removed")).toBeInTheDocument();
    expect(await within(sidebar()).findByRole("link", { name: "Overview" })).toHaveAttribute("href", `/orgs/${ORG}`);
    expect(within(sidebar()).queryByRole("link", { name: "Playground" })).not.toBeInTheDocument();
    // The other areas still open where they were left.
    await waitFor(() => expect(within(sidebar()).getByRole("link", { name: "Settings" })).toHaveAttribute("href", `/settings/orgs/${ORG}/webhooks`));
  });

  it("shows the organization's pages on a project the person can't open", async () => {
    signedIn();
    on("GET", "orgs/:org/projects/:project", apiError(403, "permission_denied", "You are not a member of this project."));
    await renderApp(`/orgs/${ORG}/projects/${PROJECT}`);
    expect(await screen.findByText("You don't have access to this page")).toBeInTheDocument();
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

  it("keeps the project's pages when a project the list leaves out fails for a passing reason", async () => {
    signedIn({ projects: [project({ id: OTHER_PROJECT, name: "Support triage" })] });
    on("GET", "orgs/:org/projects/:project", apiError(500, "internal", "The gateway hit an error."));
    await renderApp(`/orgs/${ORG}/projects/${PROJECT}`);
    expect(await screen.findByText("This page couldn't load")).toBeInTheDocument();
    expect(within(sidebar()).getByRole("link", { name: "Playground" })).toBeInTheDocument();
  });

  it("names the project it is in even when the organization's list leaves it out", async () => {
    signedIn({ projects: [project({ id: OTHER_PROJECT, name: "Support triage" })] });
    on("GET", "orgs/:org/projects/:project", project());
    on("GET", "orgs/:org/projects/:project/limits", page([]));
    await renderApp(`/orgs/${ORG}/projects/${PROJECT}/limits`);
    expect(await within(sidebar()).findByRole("button", { name: "Checkout assistant" })).toBeInTheDocument();
  });
});

describe("the sidebar in an organization", () => {
  it("shows the organization's pages the person may see and its projects", async () => {
    const rights = membership().rights.filter((r) => r !== "provider_credentials.view");
    signedIn({ session: whoAmI({ memberships: [membership({ rights })] }) });
    await renderApp(`/orgs/${ORG}/projects`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    expect(within(nav).getByRole("link", { name: "Overview" })).toHaveAttribute("href", `/orgs/${ORG}`);
    expect(await within(nav).findByRole("link", { name: "All projects" })).toHaveAttribute("href", `/orgs/${ORG}/projects`);
    expect(within(nav).getByRole("link", { name: "All projects" })).toHaveAttribute("aria-current", "page");
    expect(within(nav).queryByRole("link", { name: "Providers" })).not.toBeInTheDocument();
    expect(await within(nav).findByRole("link", { name: "Support triage" })).toHaveAttribute("href", `/orgs/${ORG}/projects/${OTHER_PROJECT}`);
    expect(within(nav).getByRole("link", { name: "Checkout assistant" })).toHaveAttribute("href", `/orgs/${ORG}/projects/${PROJECT}`);
  });

  it("leads a person without a right in the organization to their own settings, and shows no projects", async () => {
    signedIn({ session: whoAmI({ memberships: [membership({ rights: [] })], user: { ...whoAmI().user, is_instance_admin: false } }), projects: [] });
    await renderApp(`/orgs/${ORG}`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    expect(names(railOf(nav))[0]).toBe("Home");
    await waitFor(() => expect(within(railOf(nav)).queryByRole("link", { name: "Project" })).not.toBeInTheDocument());
    expect(within(railOf(nav)).getByRole("link", { name: "Settings" })).toHaveAttribute("href", "/settings/account/profile");
    await waitFor(() => expect(within(nav).queryByRole("status")).not.toBeInTheDocument());
    expect(within(nav).queryByText("Projects")).not.toBeInTheDocument();
  });

  it("lists projects past the first page", async () => {
    signedIn();
    on("GET", "orgs/:org/projects", ({ query }: { query: URLSearchParams }) =>
      query.get("after") === "cur_2" ? page([project({ id: "proj_late", name: "Late project" })]) : page([project()], "cur_2"),
    );
    await renderApp(`/orgs/${ORG}/projects`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    expect(await within(nav).findByRole("link", { name: "Late project" })).toHaveAttribute("href", `/orgs/${ORG}/projects/proj_late`);
    expect(within(nav).getByRole("link", { name: "Checkout assistant" })).toBeInTheDocument();
  });

  it("lists the projects opened last of very many and a way to all of them", async () => {
    signedIn({ projects: Array.from({ length: 1200 }, (_, i) => project({ id: `proj_${i}`, name: `Team ${9999 - i}` })) });
    writeLast({ org: ORG, project: "proj_499" });
    writeLast({ org: "org_globex", project: "proj_elsewhere" });
    writeLast({ org: ORG, project: "proj_1099" });
    await renderApp(`/orgs/${ORG}`);
    const group = await projectsGroup();
    expect(await within(group).findByRole("link", { name: "All 1,200 projects" })).toHaveAttribute("href", `/orgs/${ORG}/projects`);
    const shown = within(group).getAllByRole("link", { name: /^Team/ });
    expect(shown.map((p) => p.textContent)).toEqual(["TTeam 8900", "TTeam 9500", "TTeam 8800", "TTeam 8801", "TTeam 8802"]);
    expect(window.localStorage.getItem("kaeso:sidebar-projects")).toBe("5");
  });

  it.each([
    [20, 20, false],
    [21, 5, true],
  ])("of %i projects lists %i", async (all, shown, link) => {
    signedIn({ projects: Array.from({ length: all }, (_, i) => project({ id: `proj_${i}`, name: `Team ${i}` })) });
    await renderApp(`/orgs/${ORG}`);
    const group = await projectsGroup();
    await within(group).findByRole("link", { name: "Team 0" });
    expect(within(group).getAllByRole("link", { name: /^Team/ })).toHaveLength(shown);
    expect(within(group).queryByRole("link", { name: /^All \d/ }) !== null).toBe(link);
  });

  it("lists projects by name in a preview, and remembers none it opens", async () => {
    signedIn({ projects: Array.from({ length: 30 }, (_, i) => project({ id: `proj_${i}`, name: `Team ${i}` })) });
    writeLast({ org: ORG, project: "proj_17" });
    setViewAs({
      org: ORG,
      kind: "role",
      id: "role_1",
      name: "Reader",
      role: { id: "role_1", kind: "custom", name: "Reader" },
      rights: ["org.view", "projects.view.all"],
      everyProject: ["project.view"],
      projects: new Map(),
    });
    onTestFinished(() => setViewAs(null));
    writeLast({ org: ORG, project: "proj_9" });
    await renderApp(`/orgs/${ORG}`);
    const group = await projectsGroup();
    await within(group).findByRole("link", { name: "Team 0" });
    expect(
      within(group)
        .getAllByRole("link", { name: /^Team/ })
        .map((a) => a.textContent),
    ).toEqual(["TTeam 0", "TTeam 1", "TTeam 2", "TTeam 3", "TTeam 4"]);
    expect(window.localStorage.getItem("kaeso:recent-projects")).toBe('["proj_17"]');
  });

  it("lists for a preview only what its role may open, and never opens where one was oneself", async () => {
    signedIn({ session: whoAmI({ memberships: [membership({ rights: ["org.view", "webhooks.view"] })] }) });
    window.localStorage.setItem("kaeso:areas", JSON.stringify({ settings: "instance/users" }));
    setViewAs({
      org: ORG,
      kind: "role",
      id: "role_1",
      name: "Hooks",
      role: { id: "role_1", kind: "custom", name: "Hooks" },
      rights: ["webhooks.view"],
      everyProject: ["project.view"],
      projects: new Map(),
    });
    onTestFinished(() => setViewAs(null));
    await renderApp("/settings/account/profile");
    const rail = within(defined(document.querySelector<HTMLElement>("[data-sidebar-rail]")));
    expect(await rail.findByRole("link", { name: "Settings" })).toHaveAttribute("href", "/settings/account/profile");
    const panel = within(defined(document.querySelector<HTMLElement>("[data-sidebar-panel]")));
    expect(
      within(await panel.findByRole("group", { name: "Northwind Labs" }))
        .getAllByRole("link")
        .map((l) => l.textContent),
    ).toEqual(["Webhooks"]);
    expect(panel.queryByRole("group", { name: "Instance" })).not.toBeInTheDocument();
  });

  it("holds the rows the projects took last time while they load, so nothing below them moves", async () => {
    signedIn({ projects: Array.from({ length: 6 }, (_, i) => project({ id: `proj_${i}`, name: `Team ${i}` })) });
    const first = await renderApp(`/settings/orgs/${ORG}/general`);
    await act(() => first.router.navigate({ to: "/orgs/$org", params: { org: ORG } }));
    await screen.findByRole("link", { name: "Team 5" });
    first.unmount();
    queryClient.clear();
    on("GET", "orgs/:org/projects", () => new Promise(() => {}));
    await renderApp(`/orgs/${ORG}`);
    const group = await projectsGroup();
    expect(within(group).getByRole("status").children).toHaveLength(6);
  });

  it("opens the command palette from the search button", async () => {
    signedIn();
    const { user } = await renderApp(`/orgs/${ORG}/projects`);
    const search = await within(await screen.findByRole("navigation", { name: "Console" })).findByRole("button", { name: "Search" });
    await user.click(search);
    expect(await screen.findByPlaceholderText("Search pages, projects and members")).toBeInTheDocument();
  });

  it("leaves its first row to the collapse button on the welcome page, without the wordmark", async () => {
    signedIn({ session: whoAmI({ memberships: [] }), memberships: [] });
    await renderApp("/");
    const nav = await screen.findByRole("navigation", { name: "Console" });
    expect(await within(nav).findByRole("button", { name: "Search" })).toBeInTheDocument();
    expect(within(nav).queryByRole("img", { name: "Kaeso" })).not.toBeInTheDocument();
    expect(within(nav).queryByRole("link", { name: /Kaeso/ })).not.toBeInTheDocument();
  });

  it("opens the command palette from the search row on the welcome page, outside every organization", async () => {
    signedIn({ session: whoAmI({ memberships: [] }), memberships: [] });
    const { user } = await renderApp("/");
    await user.click(await within(await screen.findByRole("navigation", { name: "Console" })).findByRole("button", { name: "Search" }));
    expect(await screen.findByRole("dialog")).toBeInTheDocument();
  });
});

describe("the organization switcher", () => {
  it("switches organization by each one's picture and name, and holds nothing else but making one", async () => {
    const second = membership({ org_id: "org_globex", org_name: "Globex" });
    signedIn({
      session: whoAmI({ memberships: [membership(), second] }),
      memberships: [myMembership(), myMembership({ org_id: "org_globex", org_name: "Globex" })],
    });
    const { user, router } = await renderApp(`/orgs/${ORG}/projects`);
    await user.click(
      await within(await screen.findByRole("navigation", { name: "Console" })).findByRole("button", {
        name: "Northwind Labs",
        description: "Switch or create an organization",
      }),
    );
    const menu = await screen.findByRole("menu");
    expect(
      within(menu)
        .getAllByRole("menuitem")
        .map((i) => i.textContent),
    ).toEqual(["Create organization"]);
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
    const switcher = await within(await screen.findByRole("navigation", { name: "Console" })).findByRole("button", {
      name: "Northwind Labs: Deletion on 20 Oct",
      description: "Switch organization",
    });
    await user.click(switcher);
    const menu = await screen.findByRole("menu");
    expect(within(menu).getByRole("menuitemradio", { name: /Northwind Labs/ })).toHaveTextContent("Deletion on 20 Oct");
    expect(within(menu).queryByRole("menuitem", { name: "Create organization" })).not.toBeInTheDocument();
  });

  it("is only the organization's picture for a person in one organization who can't create more", async () => {
    signedIn({ session: whoAmI({ can_create_orgs: false, user: { ...whoAmI().user, is_instance_admin: false } }) });
    await renderApp(`/orgs/${ORG}/projects`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    expect(within(railOf(nav)).queryByRole("button", { name: "Northwind Labs" })).not.toBeInTheDocument();
    expect(within(railOf(nav)).getByRole("img", { name: "Northwind Labs" })).toBeInTheDocument();
    expect(within(nav).getByRole("link", { name: "Settings" })).toHaveAttribute("href", "/settings/account/profile");
  });
});

describe("the rail", () => {
  it("leads to the organization, the project people were in last and the settings, and marks where they are", async () => {
    signedIn();
    on("GET", "orgs/:org/projects/:project/limits", page([]));
    const { router } = await renderApp(`/orgs/${ORG}/projects/${OTHER_PROJECT}/limits`);
    const rail = railOf(await screen.findByRole("navigation", { name: "Console" }));
    const area = (name: string) => within(rail).getByRole("link", { name });
    expect(area("Project")).toHaveAttribute("aria-current");
    await act(() => router.navigate({ to: "/orgs/$org", params: { org: ORG } }));
    await waitFor(() => expect(area("Home")).toHaveAttribute("aria-current"));
    expect(area("Project")).toHaveAttribute("href", `/orgs/${ORG}/projects/${OTHER_PROJECT}/limits`);
    expect(area("Project")).not.toHaveAttribute("aria-current");
    expect(area("Settings")).toHaveAttribute("href", "/settings/account/profile");
    expect(within(rail).getByRole("link", { name: /^Documentation/ })).toHaveAttribute("href", "https://docs.kaeso.app/");
  });

  it("leads to the first project's making while there is none, and to the first one while none was opened", async () => {
    signedIn({ projects: [] });
    await renderApp(`/orgs/${ORG}/projects`);
    const rail = railOf(await screen.findByRole("navigation", { name: "Console" }));
    await waitFor(() => expect(within(rail).getByRole("link", { name: "Project" })).toHaveAttribute("href", `/orgs/${ORG}/projects?create=true`));
    // Only one area is ever marked, on the projects' own page too.
    expect(rail.querySelectorAll("[aria-current]")).toHaveLength(1);
    on("GET", "orgs/:org/projects", page([project()]));
    await act(() => queryClient.invalidateQueries());
    await waitFor(() => expect(within(rail).getByRole("link", { name: "Project" })).toHaveAttribute("href", `/orgs/${ORG}/projects/${PROJECT}`));
  });

  it("leaves the project's area out while there is none and the person may not make one", async () => {
    signedIn({ projects: [], session: whoAmI({ memberships: [membership({ rights: ["org.view"] })] }) });
    await renderApp(`/orgs/${ORG}/projects`);
    const rail = railOf(await screen.findByRole("navigation", { name: "Console" }));
    await waitFor(() => expect(within(rail).queryByRole("link", { name: "Project" })).not.toBeInTheDocument());
    expect(within(rail).getByRole("link", { name: "Home" })).toHaveAttribute("aria-current");
  });

  it("says nothing when what the marks ask for can't be read", async () => {
    signedIn();
    on("GET", "me/keys", apiError(500, "server_error", "The store is away."));
    await renderApp(`/orgs/${ORG}/projects/${PROJECT}/prompts`);
    await waitFor(() => expect(requests("GET", "me/keys").length).toBeGreaterThan(0), { timeout: 4000 });
    await act(() => new Promise((resolve) => setTimeout(resolve, 100)));
    expect(notifications().queryByText(/The store is away/)).not.toBeInTheDocument();
  });

  it("opens each area where the person left it, and the project last used", async () => {
    signedIn();
    on("GET", "orgs/:org/projects/:project/limits", page([]));
    const { router } = await renderApp(`/orgs/${ORG}/projects/${OTHER_PROJECT}/limits`);
    const rail = railOf(await screen.findByRole("navigation", { name: "Console" }));
    const area = (name: string) => within(rail).getByRole("link", { name });
    await act(() => router.navigate({ to: "/settings/orgs/$org/members", params: { org: ORG } }));
    await act(() => router.navigate({ to: "/orgs/$org/projects", params: { org: ORG } }));
    await waitFor(() => expect(area("Home")).toHaveAttribute("aria-current"));
    expect(area("Project")).toHaveAttribute("href", `/orgs/${ORG}/projects/${OTHER_PROJECT}/limits`);
    expect(area("Settings")).toHaveAttribute("href", `/settings/orgs/${ORG}/members`);
    await act(() => router.history.back());
    await waitFor(() => expect(area("Settings")).toHaveAttribute("aria-current"));
    expect(area("Home")).toHaveAttribute("href", `/orgs/${ORG}/projects`);
  });

  it("keeps the project last used in the organization over its own pages, also after another organization and a reload", async () => {
    const globex = { org_id: "org_globex", org_name: "Globex" };
    signedIn({ session: whoAmI({ memberships: [membership(), membership(globex)] }), memberships: [myMembership(), myMembership(globex)] });
    on("GET", "orgs/:org/projects/:project/limits", page([]));
    const used = `/orgs/${ORG}/projects/${OTHER_PROJECT}`;
    const tile = async () => within(railOf(await screen.findByRole("navigation", { name: "Console" }))).getByRole("link", { name: "Project" });
    const { router, unmount } = await renderApp(`${used}/limits`);
    await waitFor(async () => expect(await tile()).toHaveAttribute("aria-current"));
    // Each page of the organization draws the sidebar anew.
    for (const to of [`/orgs/${ORG}/projects`, `/orgs/${ORG}`, `/orgs/${ORG}/projects`]) {
      await act(() => router.navigate({ to }));
      await waitFor(async () => expect((await tile()).getAttribute("href")).toMatch(new RegExp(`^${used}(/limits)?$`)));
      expect(within(railOf(screen.getByRole("navigation", { name: "Console" }))).getByRole("link", { name: "Home" })).toHaveAttribute("aria-current");
    }
    await act(() => router.navigate({ to: "/orgs/$org", params: { org: "org_globex" } }));
    await waitFor(async () => expect((await tile()).getAttribute("href")).not.toContain(OTHER_PROJECT));
    unmount();
    await renderApp(`/orgs/${ORG}`);
    await waitFor(async () => expect(await tile()).toHaveAttribute("href", `${used}/limits`));
  });

  it("opens the areas with Option and a number, and hides the panel of the one people are in", async () => {
    vi.spyOn(navigator, "platform", "get").mockReturnValue("MacIntel");
    signedIn();
    const { user, router } = await renderApp(`/orgs/${ORG}`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    await within(nav).findByRole("link", { name: "Checkout assistant" });
    const press = (n: number) => act(() => window.dispatchEvent(new KeyboardEvent("keydown", { altKey: true, code: `Digit${n}`, key: "¡", cancelable: true })));
    await user.keyboard("{Escape}");
    press(2);
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${PROJECT}`));
    press(1);
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}`));
    press(1);
    expect(panelOf(nav)).toHaveAttribute("data-panel-hidden");
    // Held down, or typed into a field, where Option and a number write a character.
    act(() => window.dispatchEvent(new KeyboardEvent("keydown", { altKey: true, code: "Digit1", key: "¡", repeat: true })));
    expect(panelOf(nav)).toHaveAttribute("data-panel-hidden");
    // From the rail itself the focus goes along to the area.
    const rail = within(defined(document.querySelector<HTMLElement>("[data-sidebar-rail]")));
    act(() => rail.getByRole("link", { name: "Home" }).focus());
    press(2);
    await waitFor(() => expect(rail.getByRole("link", { name: "Project" })).toHaveFocus());
    press(1);
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}`));
    const field = document.createElement("input");
    document.body.append(field);
    act(() => field.dispatchEvent(new KeyboardEvent("keydown", { altKey: true, code: "Digit1", key: "¡", bubbles: true })));
    expect(panelOf(nav)).toHaveAttribute("data-panel-hidden");
    field.remove();
    press(1);
    expect(panelOf(nav)).not.toHaveAttribute("data-panel-hidden");
  });

  it("shows and hides the panel over a small window's page with Option and the number of the current area", async () => {
    vi.spyOn(navigator, "platform", "get").mockReturnValue("MacIntel");
    onScreen({ width: 700 });
    signedIn();
    await renderApp(`/orgs/${ORG}`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    const press = (repeat = false) =>
      act(() => window.dispatchEvent(new KeyboardEvent("keydown", { altKey: true, code: "Digit1", key: "¡", cancelable: true, repeat })));
    expect(panelOf(nav)).toHaveAttribute("data-panel-hidden");
    press();
    expect(panelOf(nav)).toHaveAttribute("data-panel-over");
    press(true);
    expect(panelOf(nav)).toHaveAttribute("data-panel-over");
    press();
    expect(panelOf(nav)).not.toHaveAttribute("data-panel-over");
    // What was chosen for a wider window stays.
    expect(window.localStorage.getItem("kaeso:kaeso:sidebar:collapsed")).toBe("false");
  });
});

describe("what each area was left on", () => {
  const AREAS = "kaeso:areas";
  const kept = () => JSON.parse(window.localStorage.getItem(AREAS) ?? "{}") as Record<string, unknown>;
  const rail = async () => railOf(await screen.findByRole("navigation", { name: "Console" }));

  it("keeps the names of the console's own pages, never an address or something opened on a page", async () => {
    signedIn();
    const { router } = await renderApp(`/orgs/${ORG}/analytics`);
    await waitFor(() => expect(kept()[ORG]).toMatchObject({ home: "analytics" }));
    await act(() => router.navigate({ href: `/orgs/${ORG}/nonsense` }));
    await act(() => router.navigate({ href: "/settings/instance/orgs/org_acme" }));
    await waitFor(() => expect(kept()).toMatchObject({ [ORG]: { home: "analytics" }, settings: "instance/orgs" }));
    expect(window.localStorage.getItem(AREAS)).not.toContain("org_acme");
    await act(() => router.navigate({ href: `/settings/orgs/${ORG}/webhooks` }));
    await waitFor(() => expect(kept()).toMatchObject({ settings: "org/webhooks" }));
  });

  it("leads only to pages the person may open today", async () => {
    signedIn({
      session: whoAmI({ user: person({ is_instance_admin: false }), can_administer_instance: false, memberships: [membership({ rights: ["org.view"] })] }),
    });
    window.localStorage.setItem(AREAS, JSON.stringify({ [ORG]: { home: "providers" }, settings: "instance/users" }));
    await renderApp(`/orgs/${ORG}/projects`);
    const areas = await rail();
    await waitFor(() => expect(kept()[ORG]).toMatchObject({ home: "projects" }));
    expect(within(areas).getByRole("link", { name: "Home" })).toHaveAttribute("href", `/orgs/${ORG}/projects`);
    expect(within(areas).getByRole("link", { name: "Settings" })).toHaveAttribute("href", "/settings/account/profile");
  });

  it.each([
    ["account/agents", "/settings/account/agents"],
    ["org/logging", `/settings/orgs/${ORG}/logging`],
    ["instance/updates", "/settings/instance/updates"],
    ["about/about", "/settings/about"],
    ["org/nonsense", "/settings/account/profile"],
    ["https://example.com", "/settings/account/profile"],
  ])("opens Settings from the rail and by g s where it was left: %s", async (last, href) => {
    signedIn();
    window.localStorage.setItem(AREAS, JSON.stringify({ settings: last }));
    const { user, router } = await renderApp(`/orgs/${ORG}/projects`);
    const areas = await rail();
    await waitFor(() => expect(within(areas).getByRole("link", { name: "Settings" })).toHaveAttribute("href", href));
    await user.keyboard("gs");
    await waitFor(() => expect(router.state.location.pathname).toBe(href));
  });

  it("opens the same page of the organization people changed to", async () => {
    const globex = { org_id: "org_globex", org_name: "Globex" };
    signedIn({ session: whoAmI({ memberships: [membership(), membership(globex)] }), memberships: [myMembership(), myMembership(globex)] });
    window.localStorage.setItem(AREAS, JSON.stringify({ settings: "org/webhooks" }));
    const { router } = await renderApp(`/orgs/${ORG}`);
    const settings = async () => within(await rail()).getByRole("link", { name: "Settings" });
    await waitFor(async () => expect(await settings()).toHaveAttribute("href", `/settings/orgs/${ORG}/webhooks`));
    await act(() => router.navigate({ to: "/orgs/$org", params: { org: "org_globex" } }));
    await waitFor(async () => expect(await settings()).toHaveAttribute("href", "/settings/orgs/org_globex/webhooks"));
  });

  it.each(["5", '"x"', "[]", "null", `{"${ORG}":5}`, `{"${ORG}":{"home":5,"project":{},"projects":{"a":1}},"settings":["a"]}`])(
    "reads %s as nothing",
    async (value) => {
      signedIn();
      window.localStorage.setItem(AREAS, value);
      await renderApp(`/orgs/${ORG}`);
      const areas = await rail();
      await waitFor(() => expect(kept()[ORG]).toMatchObject({ home: "" }));
      expect(within(areas).getByRole("link", { name: "Settings" })).toHaveAttribute("href", "/settings/account/profile");
    },
  );

  it("keeps nothing once the session has ended by itself", async () => {
    signedIn();
    const { router } = await renderApp(`/orgs/${ORG}`);
    await waitFor(() => expect(kept()[ORG]).toBeDefined());
    on("GET", "orgs/:org/projects", apiError(401, "authentication", "Sign in to continue."));
    signedOut();
    await act(() => queryClient.invalidateQueries());
    await waitFor(() => expect(router.state.location.pathname).toBe("/sign-in"));
    expect(window.localStorage.getItem(AREAS)).toBeNull();
  });
});

describe("what the sidebar says needs the person", () => {
  const soon = () => new Date(Date.now() + 3 * 86_400_000).toISOString();

  it("marks a project's limits and keys with a reason, asked once after the page", async () => {
    signedIn();
    on(
      "GET",
      "orgs/:org/projects/:project/limits",
      page([limit({ amount: "100", used: "93" }), limit({ id: "lim_rate", kind: "request_rate", amount: "10", used: "10" })]),
    );
    on("GET", "me/keys", page([key({ project_id: PROJECT, state: "active", expires_at: soon() })]));
    await renderApp(`/orgs/${ORG}/projects/${PROJECT}/prompts`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    const limits = await within(nav).findByRole("link", { name: "Limits: a budget is over 90% used" }, { timeout: 4000 });
    expect(limits).toHaveAttribute("href", `/orgs/${ORG}/projects/${PROJECT}/limits?sort=used`);
    expect(await within(nav).findByRole("link", { name: "API keys: one of your keys expires within 7 days" })).toBeInTheDocument();
    expect(requests("GET", "orgs/:org/projects/:project/limits")).toHaveLength(1);
    expect(requests("GET", "me/keys")).toHaveLength(1);
  });

  it("marks nothing while nothing is wrong, and never asks for what the person may not open", async () => {
    signedIn({ projectRights: ["prompts.view", "limits.view"] });
    on("GET", "orgs/:org/projects/:project/limits", page([limit({ amount: "100", used: "50" })]));
    await renderApp(`/orgs/${ORG}/projects/${PROJECT}/prompts`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    await waitFor(() => expect(requests("GET", "orgs/:org/projects/:project/limits")).toHaveLength(1), { timeout: 4000 });
    expect(within(nav).getByRole("link", { name: "Limits" })).toBeInTheDocument();
    expect(requests("GET", "me/keys")).toHaveLength(0);
  });

  it("marks the settings when a new version waits for an instance admin, and the providers when a key needs a new sign-in", async () => {
    signedIn();
    on("GET", "instance/updates", available({ can_apply: false }));
    on("GET", "orgs/:org/credentials", page([credential({ auth_error: "signed_out" })]));
    await renderApp(`/orgs/${ORG}/projects`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    expect(await within(nav).findByRole("link", { name: "Settings: a new version is ready" }, { timeout: 4000 })).toBeInTheDocument();
    expect(await within(nav).findByRole("link", { name: "Providers: a provider account is signed out" })).toBeInTheDocument();
  });

  it("marks the providers when one refuses a key, from the same answer", async () => {
    signedIn();
    on("GET", "orgs/:org/credentials", page([credential(), credential({ id: "cred_refused", refused_at: "2026-10-15T11:00:00Z" })]));
    await renderApp(`/orgs/${ORG}/projects`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    expect(await within(nav).findByRole("link", { name: "Providers: a provider key is refused" }, { timeout: 4000 })).toBeInTheDocument();
    expect(requests("GET", "orgs/:org/credentials")).toHaveLength(1);
  });
});

describe("pinning in the sidebar", () => {
  it("keeps a pinned project first, for this person", async () => {
    signedIn();
    const { user } = await renderApp(`/orgs/${ORG}`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    const projects = () => [...within(nav).getByRole("group", { name: "Projects" }).querySelectorAll("a .truncate")].map((el) => el.textContent);
    await waitFor(() => expect(projects()).toEqual(["Checkout assistant", "Support triage", "All projects"]));
    await user.click(await within(nav).findByRole("button", { name: "More for Support triage" }));
    await user.click(await screen.findByRole("menuitem", { name: "Pin to the top" }));
    await waitFor(() => expect(projects()).toEqual(["Support triage", "Checkout assistant", "All projects"]));
    expect(window.localStorage.getItem("kaeso:pins")).not.toContain("Support triage");
    await user.click(within(nav).getByRole("button", { name: "More for Support triage" }));
    await user.click(await screen.findByRole("menuitem", { name: "Unpin" }));
    await waitFor(() => expect(projects()[0]).toBe("Checkout assistant"));
  });

  it("pins, copies and removes what was opened last", async () => {
    signedIn();
    const entry = (id: string) => ({ kind: "key", id, label: id, href: `/orgs/${ORG}/projects/${PROJECT}/keys?key=${id}` });
    window.localStorage.setItem("kaeso:recent", JSON.stringify(["one", "two", "three", "four", "five", "six"].map(entry)));
    const { user } = await renderApp(`/orgs/${ORG}`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    const recent = () => names(within(nav).getByRole("group", { name: "Recent" }));
    await waitFor(() => expect(recent()).toEqual(["one", "two", "three", "four", "five"]));
    await user.click(within(nav).getByRole("button", { name: "More for three" }));
    await user.click(await screen.findByRole("menuitem", { name: "Pin to the top" }));
    await waitFor(() => expect(recent()).toEqual(["three", "one", "two", "four", "five", "six"]));
    await user.click(within(nav).getByRole("button", { name: "More for one" }));
    await user.click(await screen.findByRole("menuitem", { name: "Remove from Recent" }));
    await waitFor(() => expect(recent()).toEqual(["three", "two", "four", "five", "six"]));
    await user.click(within(nav).getByRole("button", { name: "More for two" }));
    await user.click(await screen.findByRole("menuitem", { name: "Copy link" }));
    expect(await notifications().findByText("Link copied")).toBeInTheDocument();
    expect(await navigator.clipboard.readText()).toContain("/keys?key=two");
  });
});

describe("creating from the sidebar", () => {
  it("offers what the person may create in the project's gateway, each straight to its form", async () => {
    signedIn({ projectRights: ALL_PROJECT_RIGHTS.filter((r) => r !== "prompts.manage" && r !== "sources.manage") });
    on("GET", "orgs/:org/projects/:project/limits", page([]));
    const { user, router } = await renderApp(`/orgs/${ORG}/projects/${PROJECT}/limits`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    await user.click(await within(nav).findByRole("button", { name: "Create" }));
    const menu = await screen.findByRole("menu");
    expect(
      within(menu)
        .getAllByRole("menuitem")
        .map((i) => i.textContent),
    ).toEqual(["Create key", "Add models", "Create alias", "Add limit"]);
    await user.click(within(menu).getByRole("menuitem", { name: "Create alias" }));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${PROJECT}/models/aliases/new`));
  });

  it("opens the form of the page people are on instead of the page again", async () => {
    signedIn();
    on("GET", "orgs/:org/projects/:project/limits", page([]));
    const { user } = await renderApp(`/orgs/${ORG}/projects/${PROJECT}/limits`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    await user.click(await within(nav).findByRole("button", { name: "Create" }));
    await user.click(await screen.findByRole("menuitem", { name: "Add limit" }));
    expect(await screen.findByRole("dialog", { name: "Add limit" })).toBeInTheDocument();
  });

  it("adds a project's limit from the organization's limits, which are added under the same name", async () => {
    signedIn();
    window.localStorage.setItem("kaeso:last", JSON.stringify({ org: ORG, project: PROJECT }));
    on("GET", "orgs/:org/limits", page([]));
    on("GET", "orgs/:org/projects/:project/limits", page([]));
    const { user, router } = await renderApp(`/settings/orgs/${ORG}/limits`);
    const nav = await screen.findByRole("navigation", { name: "Settings" });
    await screen.findByRole("separator");
    await user.hover(within(nav).getByRole("link", { name: "Project" }));
    expect(await within(nav).findByRole("button", { name: "Checkout assistant", description: "Switch project" })).toBeInTheDocument();
    await user.click(await within(nav).findByRole("button", { name: "Create" }));
    await user.click(await screen.findByRole("menuitem", { name: "Add limit" }));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${PROJECT}/limits`));
  });

  it("goes straight there with its name when there is one thing to create, and shows nothing without any", async () => {
    signedIn({ projectRights: ["limits.view", "keys.all.view", "keys.own.create"] });
    on("GET", "orgs/:org/projects/:project/limits", page([]));
    const { user, router } = await renderApp(`/orgs/${ORG}/projects/${PROJECT}/limits`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    await user.click(await within(nav).findByRole("button", { name: "Create key" }));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${PROJECT}/keys`));
    signedIn({ projectRights: ["limits.view"] });
    await act(() => queryClient.invalidateQueries());
    await waitFor(() => expect(within(nav).queryByRole("button", { name: /^Create/ })).not.toBeInTheDocument());
  });

  it("leads to the keys page, creates a key and says when one expires for someone who sees only their own keys", async () => {
    signedIn({ projectRights: ["limits.view", "keys.own.create"] });
    on("GET", "orgs/:org/projects/:project/limits", page([]));
    on("GET", "me/keys", page([key({ project_id: PROJECT, state: "active", expires_at: new Date(Date.now() + 86_400_000).toISOString() })]));
    const { user, router } = await renderApp(`/orgs/${ORG}/projects/${PROJECT}/limits`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    const link = await within(nav).findByRole("link", { name: "API keys: one of your keys expires within 7 days" }, { timeout: 4000 });
    expect(link).toHaveAttribute("href", `/orgs/${ORG}/projects/${PROJECT}/keys`);
    await user.click(within(nav).getByRole("button", { name: "Create key" }));
    expect(await screen.findByRole("dialog", { name: "Create key" })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${PROJECT}/keys`);
  });

  it("keeps the keys page as the project's last one, and a key under Recent, for someone who sees only their own keys", async () => {
    signedIn({ projectRights: ["limits.view", "keys.own.create"] });
    on("GET", "orgs/:org/projects/:project/limits", page([]));
    const href = `/orgs/${ORG}/projects/${PROJECT}/keys`;
    window.localStorage.setItem("kaeso:areas", JSON.stringify({ [ORG]: { project: `${PROJECT}/keys` } }));
    window.localStorage.setItem("kaeso:recent", JSON.stringify([{ kind: "key", id: "key_web", label: "checkout-web", href: `${href}?key=key_web` }]));
    window.localStorage.setItem("kaeso:last", JSON.stringify({ org: ORG, project: PROJECT }));
    const { router } = await renderApp(`/orgs/${ORG}/projects/${PROJECT}/limits`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    expect(await within(nav).findByRole("link", { name: "checkout-web" })).toHaveAttribute("href", `${href}?key=key_web`);
    window.localStorage.setItem("kaeso:areas", JSON.stringify({ [ORG]: { project: `${PROJECT}/keys` } }));
    await act(() => router.navigate({ href: `/orgs/${ORG}/projects` }));
    await waitFor(() => expect(within(railOf(nav)).getByRole("link", { name: "Project" })).toHaveAttribute("href", href));
  });

  it("creates a project from the heading of the projects, only for people who may", async () => {
    signedIn();
    const { user, router } = await renderApp(`/orgs/${ORG}`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    await user.click(await within(nav).findByRole("button", { name: "Create project" }));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects`));
    expect(await screen.findByRole("dialog", { name: "Create project" })).toBeInTheDocument();
  });
});

describe("the project's name", () => {
  it("switches project on the same page from a list with a search, the last used first", async () => {
    signedIn();
    on("GET", "orgs/:org/projects/:project/limits", page([]));
    const { user, router } = await renderApp(`/orgs/${ORG}/projects/${PROJECT}/limits`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    const name = await within(nav).findByRole("button", { name: "Checkout assistant", description: "Switch project" });
    await user.click(name);
    await user.type(await screen.findByRole("combobox", { name: "Search projects" }), "supp{Enter}");
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${OTHER_PROJECT}/limits`));
    await user.click(await within(nav).findByRole("button", { name: "Support triage" }));
    await waitFor(() =>
      expect(screen.getAllByRole("option").map((o) => o.querySelector(".truncate")?.textContent)).toEqual([
        "Support triage",
        "Checkout assistant",
        "All projects",
      ]),
    );
    await user.click(screen.getByRole("option", { name: "All projects" }));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects`));
  });

  it("shows no page of another project before its rights are known", async () => {
    signedIn();
    on("GET", "orgs/:org/projects/:project/limits", page([]));
    const { router } = await renderApp(`/orgs/${ORG}/projects/${PROJECT}/limits`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    await within(nav).findByRole("link", { name: "Playground" });
    let answer = () => {};
    const held = new Promise<void>((resolve) => (answer = resolve));
    on("GET", "orgs/:org/projects/:project/my-rights", async () => {
      await held;
      return myRights(["limits.view"], OTHER_PROJECT);
    });
    void router.navigate({ to: "/orgs/$org/projects/$project/limits", params: { org: ORG, project: OTHER_PROJECT } });
    await waitFor(() => expect(within(nav).queryByRole("link", { name: "Playground" })).not.toBeInTheDocument());
    answer();
    expect(await within(nav).findByRole("link", { name: "Limits" })).toBeInTheDocument();
    expect(within(nav).queryByRole("link", { name: "Playground" })).not.toBeInTheDocument();
  });

  it("keeps the order of the list while it closes after a choice, and has the new one the next time", async () => {
    signedIn();
    const { user, router } = await renderApp(`/orgs/${ORG}/projects/${PROJECT}`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    const open = async (name: string) => user.click(await within(nav).findByRole("button", { name, description: "Switch project" }));
    await open("Checkout assistant");
    await screen.findByRole("option", { name: "Support triage" });
    const order = () =>
      [...document.querySelectorAll("[role=option]")]
        .map((o) => o.textContent)
        .filter((name) => /Checkout assistant|Support triage/.test(name ?? ""))
        .join();
    const orders = new Set([order()]);
    const watch = new MutationObserver(() => order().includes(",") && orders.add(order()));
    watch.observe(document.body, { childList: true, subtree: true, characterData: true });
    onTestFinished(() => watch.disconnect());
    await user.click(screen.getByRole("option", { name: "Support triage" }));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${OTHER_PROJECT}`));
    await waitFor(() => expect(screen.queryByRole("option")).not.toBeInTheDocument());
    expect([...orders]).toHaveLength(1);
    await open("Support triage");
    await screen.findByRole("option", { name: "Checkout assistant" });
    expect(order()).not.toBe([...orders][0]);
  });

  it("switches project all the same when its rights can't be asked for, and leaves saying so to the page", async () => {
    signedIn();
    on("GET", "orgs/:org/projects/:project/limits", page([]));
    const { user, router } = await renderApp(`/orgs/${ORG}/projects/${PROJECT}/limits`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    await user.click(await within(nav).findByRole("button", { name: "Checkout assistant", description: "Switch project" }));
    let asked = 0;
    on("GET", "orgs/:org/projects/:project/my-rights", () => (asked++ ? myRights(ALL_PROJECT_RIGHTS, OTHER_PROJECT) : apiError(409, "conflict", "Not now")));
    await user.type(await screen.findByRole("combobox", { name: "Search projects" }), "supp{Enter}");
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${OTHER_PROJECT}/limits`));
    expect(asked).toBeGreaterThan(0);
  });

  /** Opens a project's limits and holds back the rights in the other project; `answer` brings them. */
  async function heldRights(rights: readonly string[], path = "limits") {
    signedIn();
    on("GET", "orgs/:org/projects/:project/limits", page([]));
    let answer = () => {};
    const held = new Promise<void>((resolve) => (answer = resolve));
    on("GET", `orgs/${ORG}/projects/${OTHER_PROJECT}/my-rights`, async () => {
      await held;
      return myRights([...rights], OTHER_PROJECT);
    });
    const app = await renderApp(`/orgs/${ORG}/projects/${PROJECT}/${path}`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    const choose = async () => {
      await app.user.click(await within(nav).findByRole("button", { name: "Checkout assistant", description: "Switch project" }));
      await app.user.click(await screen.findByRole("option", { name: "Support triage" }));
    };
    return { ...app, nav, choose, answer: () => answer() };
  }
  const placeName = () => document.querySelector("[data-sidebar-head] .truncate")?.textContent ?? "";

  it("moves as soon as a project is chosen, before anything of it is known", async () => {
    const { router, choose, answer } = await heldRights(ALL_PROJECT_RIGHTS);
    const old = await screen.findByRole("button", { name: "Add limit" });
    await choose();
    expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${OTHER_PROJECT}/limits`);
    await waitFor(() => expect(placeName()).toBe("Support triage"));
    expect(old).not.toBeInTheDocument();
    answer();
    expect(await screen.findByRole("button", { name: "Add limit" })).toBeInTheDocument();
  });

  it("loads a project's page ahead while the pointer rests on its row, as every link does, and leaves its address alone", async () => {
    const { user, router, nav, answer } = await heldRights(ALL_PROJECT_RIGHTS);
    await user.click(await within(nav).findByRole("button", { name: "Checkout assistant", description: "Switch project" }));
    const row = await screen.findByRole("option", { name: "Support triage" });
    const asked = () => requests("GET", `orgs/${ORG}/projects/${OTHER_PROJECT}/my-rights`).length;
    expect(asked()).toBe(0);
    await user.hover(within(row).getByText("Support triage"));
    await waitFor(() => expect(asked()).toBe(1));
    answer();
    await waitFor(() => expect(requests("GET", `orgs/${ORG}/projects/${OTHER_PROJECT}/limits`).length).toBeGreaterThan(0));
    expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${PROJECT}/limits`);
    expect(placeName()).toBe("Checkout assistant");
  });

  it("goes on to the overview where the person may not open the same page, never back to the last project's name, and Back leads to its page", async () => {
    const { router, choose, answer } = await heldRights(["usage.view"]);
    await screen.findByRole("button", { name: "Add limit" });
    await waitFor(() => expect(placeName()).toBe("Checkout assistant"));
    const names = [placeName()];
    const watch = new MutationObserver(() => names.at(-1) !== placeName() && placeName() && names.push(placeName()));
    watch.observe(document.body, { childList: true, subtree: true, characterData: true });
    onTestFinished(() => watch.disconnect());
    await choose();
    await waitFor(() => expect(placeName()).toBe("Support triage"));
    answer();
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${OTHER_PROJECT}`));
    expect(await screen.findByRole("heading", { name: "Overview", level: 1 })).toBeInTheDocument();
    await act(() => new Promise((resolve) => setTimeout(resolve, 300)));
    expect(names).toEqual(["Checkout assistant", "Support triage"]);
    act(() => router.history.back());
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${PROJECT}/limits`));
  });

  it("stays where the person went while the other project's rights were on their way", async () => {
    signedIn();
    on("GET", "orgs/:org/projects/:project/limits", page([]));
    const { user, router } = await renderApp(`/orgs/${ORG}/projects/${PROJECT}/limits`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    await user.click(await within(nav).findByRole("button", { name: "Checkout assistant", description: "Switch project" }));
    let answer = () => {};
    const held = new Promise<void>((resolve) => (answer = resolve));
    on("GET", "orgs/:org/projects/:project/my-rights", async () => {
      await held;
      return myRights(ALL_PROJECT_RIGHTS, OTHER_PROJECT);
    });
    await user.type(await screen.findByRole("combobox", { name: "Search projects" }), "supp{Enter}");
    await user.click(within(nav).getByRole("link", { name: "Home" }));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}`));
    answer();
    await act(() => new Promise((resolve) => setTimeout(resolve, 50)));
    expect(router.state.location.pathname).toBe(`/orgs/${ORG}`);
  });

  it("opens the other project's overview where the person may not open the same page", async () => {
    signedIn();
    on("GET", "orgs/:org/projects/:project/limits", page([]));
    const { user, router } = await renderApp(`/orgs/${ORG}/projects/${PROJECT}/limits`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    const name = await within(nav).findByRole("button", { name: "Checkout assistant" });
    signedIn({ projectRights: ["usage.view"] });
    await user.click(name);
    await user.click(await screen.findByRole("option", { name: "Support triage" }));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${OTHER_PROJECT}`));
  });
});

describe("the account switcher", () => {
  it("names the person and signs them out, and leaves Settings to the rail beside it", async () => {
    signedIn();
    const { user } = await renderApp(`/orgs/${ORG}/projects`);
    await user.click(await screen.findByRole("button", { name: "Ada Okafor", description: "Sign out and more" }));
    const menu = await screen.findByRole("menu");
    expect(screen.getByText("owner@example.com")).toBeInTheDocument();
    expect(
      within(menu)
        .getAllByRole("menuitem")
        .map((i) => i.textContent),
    ).toEqual(["Sign out"]);
    expect(
      within(railOf(screen.getByRole("navigation", { name: "Console", hidden: true }))).getByRole("link", { name: "Settings", hidden: true }),
    ).toHaveAttribute("href", "/settings/account/profile");
    expect(within(menu).queryByRole("menuitemradio")).not.toBeInTheDocument();
  });

  it.each(["macos", "windows", "linux"] as const)("switches to another instance from the Kaeso app on %s, and only there", async (platform) => {
    const posted: Record<string, unknown>[] = [];
    Object.defineProperty(window, "kaesoShell", { configurable: true, value: { platform, post: (m: Record<string, unknown>) => posted.push(m) } });
    try {
      signedIn();
      const { user } = await renderApp(`/orgs/${ORG}/projects`);
      await user.click(await screen.findByRole("button", { name: "Ada Okafor", description: "Sign out and more" }));
      const menu = await screen.findByRole("menu");
      const items = within(menu)
        .getAllByRole("menuitem")
        .map((i) => i.textContent);
      expect(items.slice(-2)).toEqual(["Switch", "Sign out"]);
      expect(within(menu).queryByRole("separator"), "one even list").not.toBeInTheDocument();
      await user.click(within(menu).getByRole("menuitem", { name: "Switch" }));
      expect(posted).toEqual([{ type: "switch-instance" }]);
    } finally {
      Reflect.deleteProperty(window, "kaesoShell");
    }
  });

  it("offers no instance switch in a browser", async () => {
    signedIn();
    const { user } = await renderApp(`/orgs/${ORG}/projects`);
    await user.click(await screen.findByRole("button", { name: "Ada Okafor", description: "Sign out and more" }));
    const menu = await screen.findByRole("menu");
    expect(within(menu).queryByRole("menuitem", { name: "Switch" })).not.toBeInTheDocument();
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
    await user.click(
      await within(await screen.findByRole("navigation", { name: "Console" })).findByRole("button", {
        name: "Northwind Labs",
        description: "Switch or create an organization",
      }),
    );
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
    await user.click(
      await within(await screen.findByRole("navigation", { name: "Console" })).findByRole("button", {
        name: "Northwind Labs",
        description: "Switch or create an organization",
      }),
    );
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
    await user.click(
      await within(await screen.findByRole("navigation", { name: "Console" })).findByRole("button", {
        name: "Northwind Labs",
        description: "Switch or create an organization",
      }),
    );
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
    await user.click(await screen.findByRole("button", { name: "Ada Okafor", description: "Sign out and more" }));
    const menu = await screen.findByRole("menu");
    expect(within(menu).getByRole("menuitem", { name: "Legal notice" })).toHaveAttribute("href", legal.imprint_url);
    expect(within(menu).getByRole("menuitem", { name: "Privacy" })).toHaveAttribute("href", legal.privacy_url);
    const items = within(menu)
      .getAllByRole("menuitem")
      .map((i) => i.textContent);
    expect(items.slice(-3)).toEqual(["Legal notice", "Privacy", "Sign out"]);
    expect(within(menu).queryByRole("separator"), "one even list").not.toBeInTheDocument();
  });

  it("links the installation guide from a demo's account menu, in the console's language", async () => {
    signedIn({ session: whoAmI({ demo: true }) });
    const { user } = await renderApp(`/orgs/${ORG}/projects`, { locale: "de" });
    await user.click(await screen.findByRole("button", { name: "Ada Okafor", description: "Abmelden und mehr" }));
    const menu = await screen.findByRole("menu");
    expect(within(menu).getByRole("menuitem", { name: "Kaeso installieren" })).toHaveAttribute("href", "https://docs.kaeso.app/de/self-hosting/installation");
  });

  it("shows no installation guide and no demo notice on an install that isn't a demo", async () => {
    signedIn();
    const { user } = await renderApp(`/orgs/${ORG}/projects`);
    await user.click(await screen.findByRole("button", { name: "Ada Okafor", description: "Sign out and more" }));
    const menu = await screen.findByRole("menu");
    expect(within(menu).queryByRole("menuitem", { name: "Install Kaeso" })).not.toBeInTheDocument();
    expect(screen.queryByText(/read-only demo/)).not.toBeInTheDocument();
  });

  it("links no legal pages on an install that sets none, even a demo", async () => {
    signedIn({ session: whoAmI({ demo: true }) });
    const { user } = await renderApp(`/orgs/${ORG}/projects`);
    await user.click(await screen.findByRole("button", { name: "Ada Okafor", description: "Sign out and more" }));
    const menu = await screen.findByRole("menu");
    expect(within(menu).getByRole("menuitem", { name: "Sign out" })).toBeInTheDocument();
    expect(within(menu).queryByRole("menuitem", { name: /Legal notice|Privacy/ })).not.toBeInTheDocument();
  });

  it("goes to the sign-in page when the session had already ended", async () => {
    signedIn();
    const { user, router } = await renderApp(`/orgs/${ORG}/projects`);
    signedOut();
    on("POST", "auth/logout", apiError(401, "authentication", "Sign in to continue."));
    await user.click(await screen.findByRole("button", { name: "Ada Okafor", description: "Sign out and more" }));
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

  it("leaves Recent out until something was opened", async () => {
    signedIn();
    await renderApp(`/orgs/${ORG}/projects`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    await within(nav).findByRole("link", { name: "Checkout assistant" });
    expect(within(nav).queryByText("Recent")).not.toBeInTheDocument();
  });

  it("shows under Recent only what the person may still open", async () => {
    const entry = (kind: string, page: string, label: string) => ({ kind, id: label, label, href: `/orgs/${ORG}/projects/${PROJECT}/${page}` });
    window.localStorage.setItem("kaeso:recent", JSON.stringify([entry("key", "keys?key=1", "checkout-web"), entry("model", "models?model=2", "GPT-6 Sol")]));
    signedIn({
      session: whoAmI({ memberships: [membership({ rights: ["org.view"], project_rights: [] })] }),
      projectRights: ["limits.view", "models.view"],
    });
    on("GET", "orgs/:org/projects/:project/limits", page([]));
    const { router } = await renderApp(`/orgs/${ORG}/projects/${PROJECT}/limits`);
    const recent = await within(sidebar()).findByRole("group", { name: "Recent" });
    expect(names(recent)).toEqual(["GPT-6 Sol"]);
    await act(() => router.navigate({ to: "/orgs/$org", params: { org: ORG } }));
    expect(names(await within(sidebar()).findByRole("group", { name: "Recent" }))).toEqual(["GPT-6 Sol"]);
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
    await user.click(await screen.findByRole("button", { name: "Ada Okafor", description: "Sign out and more" }));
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
    await user.click(await screen.findByRole("button", { name: "Ada Okafor", description: "Sign out and more" }));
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
    await user.click(await screen.findByRole("button", { name: "Ada Okafor", description: "Sign out and more" }));
    await user.click(await screen.findByRole("menuitem", { name: "Sign out" }));
    await waitFor(() => expect(router.state.location.pathname).toBe("/sign-in"));
    expect(requests("POST", "auth/logout")).toHaveLength(1);
    expect(await notifications().findByText("You're signed out")).toBeInTheDocument();
  });

  it("stays signed in and says why when signing out fails", async () => {
    signedIn();
    on("POST", "auth/logout", apiError(500, "internal", "The gateway hit an error."));
    const { user, router } = await renderApp(`/orgs/${ORG}/projects`);
    await user.click(await screen.findByRole("button", { name: "Ada Okafor", description: "Sign out and more" }));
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
    await within(sidebar()).findByRole("link", { name: "Checkout assistant" });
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
    await user.click(
      await within(await screen.findByRole("navigation", { name: "Console" })).findByRole("button", {
        name: "Northwind Labs",
        description: "Switch or create an organization",
      }),
    );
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
    const switcher = await screen.findByRole("button", { name: "Ada Okafor", description: "Sign out and more" });
    await waitFor(() => expect(switcher.querySelector('img[src="/avatars/ada.webp"]')).not.toBeNull());
    await user.click(switcher);
    const menu = await screen.findByRole("menu");
    expect(within(menu).getByRole("menuitem", { name: "Create organization" })).toBeInTheDocument();
    expect(within(menu).queryByRole("menuitemradio")).not.toBeInTheDocument();
    expect(
      within(railOf(screen.getByRole("navigation", { name: "Console", hidden: true }))).getByRole("link", { name: "Settings", hidden: true }),
    ).toHaveAttribute("href", "/settings/account/profile");
  });
});

describe("the sidebar on an install without request logs", () => {
  it("leaves request logs out", async () => {
    signedIn({ session: whoAmI({ request_logs: false }) });
    on("GET", "orgs/:org/projects/:project/limits", page([]));
    await renderApp(`/orgs/${ORG}/projects/${PROJECT}/limits`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    await within(nav).findByRole("link", { name: "Limits" });
    expect(within(nav).queryByRole("link", { name: "Request logs" })).not.toBeInTheDocument();
  });
});
