import { act, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, onTestFinished } from "vitest";
import { setViewAs } from "~/auth/view-as";
import { ALL_PROJECT_RIGHTS, ORG, OTHER_PROJECT, PROJECT, membership, myMembership, project, signedIn, user as person, whoAmI } from "~/test/fixtures";
import { key } from "~/test/fixtures/instance-account";
import { security, sso } from "~/test/fixtures/org";
import { apiKey, limit, projectData } from "~/test/fixtures/project";
import { apiError, noContent, on, page, requests, type ApiRequest } from "~/test/network";
import { defined } from "~/test/defined";
import { asPhone, builtMenu, menuButton, openMenu } from "~/test/phone";
import { renderApp } from "~/test/render";

const LIMITS = `/orgs/${ORG}/projects/${PROJECT}/limits`;

const menu = () => within(defined(document.querySelector<HTMLElement>("[data-nav-sheet][data-open] [data-phone-nav]")));
const areas = () =>
  [...defined(document.querySelector("[data-nav-sheet] [data-phone-nav-areas]")).children].map((a) => a.querySelector(".phone-area-name")?.textContent);
const list = () => within(defined(document.querySelector<HTMLElement>("[data-nav-sheet] [data-phone-nav-list]")));
const links = () =>
  list()
    .queryAllByRole("link")
    .map((a) => a.textContent);

async function open(path = LIMITS) {
  on("GET", "orgs/:org/projects/:project/limits", page([]));
  const app = await renderApp(path);
  const user = userEvent.setup({ pointerEventsCheck: 0 });
  await openMenu(user);
  await waitFor(() => expect(document.querySelector("[data-nav-sheet][data-open] [data-phone-nav] li")).not.toBeNull());
  return { ...app, user };
}

describe("the console's menu on a phone", () => {
  beforeEach(asPhone);

  it("shows the project's pages the person may open, in their groups, and marks the one they are on", async () => {
    signedIn({ projectRights: ALL_PROJECT_RIGHTS.filter((r) => r !== "keys.all.view") });
    await open();
    await waitFor(() => expect(list().getByRole("link", { name: "Limits" })).toHaveAttribute("aria-current", "page"));
    expect(list().getAllByRole("link", { current: "page" })).toHaveLength(1);
    expect(within(list().getByRole("group", { name: "Gateway" })).getAllByRole("link")).toHaveLength(5);
    expect(list().queryByRole("link", { name: "API keys" })).not.toBeInTheDocument();
    expect(menu().getByRole("button", { name: "Checkout assistant" })).toHaveAttribute("aria-expanded", "false");
    expect(areas()).toEqual(["Home", "Project", "Settings", "Help"]);
  });

  it("changes the pages with the area and leaves the page alone", async () => {
    signedIn();
    const { router, user } = await open();
    await user.click(menu().getByRole("button", { name: "Settings" }));
    expect(list().getByRole("link", { name: "Webhooks" })).toHaveAttribute("href", `/settings/orgs/${ORG}/webhooks`);
    expect(menu().getByRole("button", { name: "Settings" })).toHaveAttribute("aria-pressed", "true");
    await user.click(menu().getByRole("button", { name: "Home" }));
    expect(within(list().getByRole("group", { name: "Projects" })).getByRole("link", { name: "Support triage" })).toBeInTheDocument();
    // They stand in Settings alone, as beside the rail: a page in two areas makes one ask where one is.
    for (const name of ["Members", "Limits", "Audit log"]) expect(list().queryByRole("link", { name })).not.toBeInTheDocument();
    expect(router.state.location.pathname).toBe(LIMITS);
  });

  it("lists every setting under whose it is, with the person at the top and signing out at the end", async () => {
    signedIn({ session: whoAmI({ feedback: true }) });
    const { router, user } = await open();
    await user.click(menu().getByRole("button", { name: "Settings" }));
    expect(menu().getByText("Ada Okafor")).toBeInTheDocument();
    expect(menu().queryByRole("button", { name: "Checkout assistant" })).not.toBeInTheDocument();
    const groups = list().getAllByRole("group");
    expect(groups.map((g) => (g.getAttribute("aria-labelledby") ? document.getElementById(g.getAttribute("aria-labelledby") ?? "")?.textContent : ""))).toEqual(
      ["Account", "Northwind Labs", "Instance", ""],
    );
    expect(
      within(defined(groups[1]))
        .getAllByRole("link")
        .map((l) => l.textContent)
        .slice(0, 3),
    ).toEqual(["General", "Members", "Security"]);
    expect(
      within(defined(groups[3]))
        .getAllByRole("listitem")
        .map((i) => i.textContent),
    ).toEqual(["About", "Send feedback", "Sign out"]);
    await user.click(within(defined(groups[2])).getByRole("link", { name: "Logging" }));
    await waitFor(() => expect(router.state.location.pathname).toBe("/settings/instance/logging"));
    await openMenu(user);
    expect(
      list()
        .getAllByRole("link", { current: "page" })
        .map((l) => l.getAttribute("href")),
    ).toEqual(["/settings/instance/logging"]);
  });

  it("leads from the settings of one organization straight to another's, and stays there on the person's own pages", async () => {
    const globex = { org_id: "org_globex", org_name: "Globex" };
    signedIn({
      session: whoAmI({ memberships: [membership(), membership({ ...globex, rights: ["members.view"] })] }),
      memberships: [myMembership(), myMembership(globex)],
    });
    on("GET", "orgs/:org/members", page([]));
    const { router, user } = await open(`/settings/orgs/${ORG}/general`);
    const own = within(list().getByRole("group", { name: "Northwind Labs" }));
    await user.click(own.getByRole("button", { name: "Switch organization" }));
    expect(document.querySelector("[data-nav-sheet][data-open]")).not.toBeNull();
    expect(list().getAllByRole("group")).toHaveLength(1);
    expect(list().getByRole("link", { name: "Northwind Labs" })).toHaveAttribute("aria-current", "page");
    await user.click(list().getByRole("link", { name: "Globex" }));
    await waitFor(() => expect(router.state.location.pathname).toBe("/settings/orgs/org_globex/members"));
    await act(() => router.navigate({ to: "/settings/account/appearance" }));
    await openMenu(user);
    expect(
      within(list().getByRole("group", { name: "Globex" }))
        .getAllByRole("link")
        .map((l) => l.textContent),
    ).toEqual(["Members"]);
    expect(list().queryByRole("group", { name: "Northwind Labs" })).not.toBeInTheDocument();
  });

  it("offers no switch in the settings to a person in one organization", async () => {
    signedIn();
    await open(`/settings/orgs/${ORG}/general`);
    expect(list().getByRole("link", { name: "Webhooks" })).toBeInTheDocument();
    expect(list().queryByRole("button", { name: "Switch organization" })).not.toBeInTheDocument();
  });

  it("closes with a page, and stands ready at the area of the page when it opens again", async () => {
    signedIn();
    const { router, user } = await open();
    await user.click(menu().getByRole("button", { name: "Settings" }));
    await user.click(list().getByRole("link", { name: "Webhooks" }));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/settings/orgs/${ORG}/webhooks`));
    expect(document.querySelector("[data-nav-sheet][data-open]")).toBeNull();
    await act(() => router.navigate({ href: LIMITS }));
    await openMenu(user);
    await waitFor(() => expect(menu().getByRole("button", { name: "Project" })).toHaveAttribute("aria-pressed", "true"));
  });

  it("leaves the next page's name and shape where it was, and never the last page, while that page still loads", async () => {
    signedIn();
    projectData();
    let arrive: () => void = () => undefined;
    const arrived = new Promise<void>((resolve) => (arrive = resolve));
    on("GET", "orgs/:org/projects/:project/keys", async () => {
      await arrived;
      return page([apiKey()]);
    });
    const { user } = await open();
    await waitFor(() => expect(list().getByRole("link", { name: "API keys" })).toBeInTheDocument());
    const last = within(screen.getByRole("main", { hidden: true })).getByRole("button", { name: "Add limit", hidden: true });
    await user.click(list().getByRole("link", { name: "API keys" }));
    expect(document.querySelector("[data-nav-sheet][data-open]")).toBeNull();
    expect(last).not.toBeInTheDocument();
    const name = within(screen.getByRole("main")).getByRole("heading", { level: 1 });
    expect(name).toHaveTextContent("API keys");
    // Longer than the router waits before it shows a shape of its own, in whose place this one stays.
    await act(() => new Promise((r) => setTimeout(r, 350)));
    expect(name).toBeInTheDocument();
    arrive();
    expect(await within(screen.getByRole("main")).findByText("checkout-web")).toBeInTheDocument();
  });

  it("keeps the last page on every other way, also after a press in the menu that led nowhere", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/keys", () => new Promise(() => undefined));
    const { router, user } = await open();
    const last = within(screen.getByRole("main", { hidden: true })).getByRole("button", { name: "Add limit", hidden: true });
    await waitFor(() => expect(list().getByRole("link", { name: "Limits" })).toBeInTheDocument());
    await user.click(list().getByRole("link", { name: "Limits" }));
    expect(last).toBeInTheDocument();
    await act(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
    void act(() => void router.navigate({ href: LIMITS.replace("limits", "keys") }));
    await act(() => new Promise((r) => setTimeout(r, 40)));
    expect(last).toBeInTheDocument();
  });

  it("asks before it takes the person from a page they entered something on, and leaves that page as it is", async () => {
    signedIn();
    on("GET", "orgs/:org/security", security({ sso: sso() }));
    on("GET", "orgs/:org/security/sso/groups", { claim: "groups", scopes: [], mode: "add", rules: [], claim_missing_at: null, your_last_groups: null });
    const { user } = await renderApp(`/settings/orgs/${ORG}/security`);
    const claim = await screen.findByRole("textbox", { name: "Groups claim" });
    await user.clear(claim);
    await user.type(claim, "roles");
    await openMenu(user);
    await waitFor(() => expect(list().getByRole("link", { name: "Webhooks" })).toBeInTheDocument());
    await user.click(list().getByRole("link", { name: "Webhooks" }));
    const question = await screen.findByRole("alertdialog", { name: "Close without saving?" });
    await user.click(within(question).getByRole("button", { name: "Go back" }));
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
    expect(screen.getByRole("textbox", { name: "Groups claim" })).toBe(claim);
    expect(claim).toHaveValue("roles");
  });

  it("closes with the button in the place of the one that opened it, and with Escape, and gives the focus back", async () => {
    signedIn();
    const { user } = await open();
    await user.click(menu().getByRole("button", { name: "Close navigation" }));
    await waitFor(() => expect(document.querySelector("[data-nav-sheet][data-open]")).toBeNull());
    await waitFor(async () => expect(await menuButton()).toHaveFocus());
    await openMenu(user);
    await user.keyboard("{Escape}");
    await waitFor(() => expect(document.querySelector("[data-nav-sheet][data-open]")).toBeNull());
  });

  it("shows no organizations to switch to for a person in one who can't create another", async () => {
    signedIn({ session: whoAmI({ user: person({ is_instance_admin: false }), can_administer_instance: false, can_create_orgs: false }) });
    const { user } = await open();
    await user.click(await menu().findByRole("button", { name: "Checkout assistant" }));
    expect(within(list().getByRole("group", { name: "Projects" })).getByRole("link", { name: "Support triage" })).toBeInTheDocument();
    expect(list().queryByRole("group", { name: "Organizations" })).not.toBeInTheDocument();
  });

  it("switches project on the same page from the name, where what was opened last and the organizations stand too", async () => {
    signedIn({ memberships: [myMembership(), myMembership({ org_id: "org_globex", org_name: "Globex" })] });
    window.localStorage.setItem(
      "kaeso:recent",
      JSON.stringify([{ kind: "key", id: "one", label: "checkout-web", href: `/orgs/${ORG}/projects/${PROJECT}/keys?key=one` }]),
    );
    const { router, user } = await open();
    await user.click(await menu().findByRole("button", { name: "Checkout assistant" }));
    expect(within(list().getByRole("group", { name: "Recent" })).getByRole("link", { name: "checkout-web" })).toBeInTheDocument();
    const projects = within(list().getByRole("group", { name: "Projects" }));
    expect(projects.getByRole("link", { name: "Checkout assistant" })).toHaveAttribute("aria-current", "page");
    await user.click(projects.getByRole("link", { name: "Support triage" }));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${OTHER_PROJECT}/limits`));
  });

  it("finds pages as the command palette does, in place of the list, and opens the first with Enter alone", async () => {
    signedIn();
    const { router, user } = await open();
    const field = menu().getByRole("searchbox", { name: "Search" });
    await user.click(field);
    await user.keyboard("webh");
    expect(await list().findByRole("button", { name: /^Webhooks/ })).toBeInTheDocument();
    expect(links()).toEqual([]);
    // Typing on never opens anything by itself.
    await user.keyboard("ooks");
    await act(() => new Promise((resolve) => setTimeout(resolve, 50)));
    expect(router.state.location.pathname).toBe(LIMITS);
    await user.keyboard("{Enter}");
    await waitFor(() => expect(router.state.location.pathname).toBe(`/settings/orgs/${ORG}/webhooks`));
    expect(document.querySelector("[data-nav-sheet][data-open]")).toBeNull();
  });

  it("says when nothing is found, and Escape empties the field before it closes the menu", async () => {
    signedIn();
    const { user } = await open();
    await user.click(menu().getByRole("searchbox", { name: "Search" }));
    await user.keyboard("zzzz");
    expect(await list().findByText("Nothing matches. Try another word.")).toBeInTheDocument();
    await user.keyboard("{Escape}");
    expect(menu().getByRole("searchbox", { name: "Search" })).toHaveValue("");
    expect(list().getByRole("link", { name: "Limits" })).toBeInTheDocument();
  });

  it("keeps the mark of a budget that is nearly used up, and leads to it", async () => {
    signedIn();
    on("GET", "orgs/:org/projects/:project/prompts", page([]));
    on("GET", "orgs/:org/projects/:project/limits", page([limit({ amount: "100", used: "93" })]));
    await renderApp(`/orgs/${ORG}/projects/${PROJECT}/limits`);
    on("GET", "orgs/:org/projects/:project/limits", page([limit({ amount: "100", used: "93" })]));
    const user = userEvent.setup({ pointerEventsCheck: 0 });
    await openMenu(user);
    const marked = await waitFor(() => list().getByRole("link", { name: "Limits: a budget is over 90% used" }), { timeout: 4000 });
    expect(marked).toHaveAttribute("href", `${LIMITS}?sort=used`);
  });

  it("offers a first project where there is none, and no area without anything in it", async () => {
    signedIn({ projects: [] });
    await open(`/orgs/${ORG}`);
    expect(await list().findByRole("link", { name: "Create project" })).toHaveAttribute("href", `/orgs/${ORG}/projects?create=true`);
    expect(areas()).toEqual(["Home", "Settings", "Help"]);
  });

  it("leaves out what a person with few rights can't open, and the way elsewhere where there is none", async () => {
    signedIn({
      session: whoAmI({
        user: person({ is_instance_admin: false }),
        can_administer_instance: false,
        can_create_orgs: false,
        memberships: [membership({ rights: [] })],
      }),
      memberships: [myMembership()],
      projects: [project()],
      projectRights: ["limits.view"],
    });
    await open();
    await waitFor(() => expect(links()).toEqual(["Limits"]));
    expect(menu().queryByRole("button", { name: "Checkout assistant" })).not.toBeInTheDocument();
    expect(menu().getByText("Checkout assistant")).toBeInTheDocument();
    expect(areas()).toEqual(["Home", "Project", "Settings", "Help"]);
  });

  it("links the installation guide on a demo, after the settings", async () => {
    signedIn({ session: whoAmI({ demo: true }) });
    const { user } = await open();
    await user.click(menu().getByRole("button", { name: "Settings" }));
    const guide = list().getByRole("link", { name: /^Install Kaeso/ });
    expect(guide.getAttribute("href")).toMatch(/^https:\/\/docs\.kaeso\.app\/.*self-hosting\/installation/);
    expect(guide).toHaveAttribute("target", "_blank");
  });

  it("shows no installation guide on an install that isn't a demo", async () => {
    signedIn();
    const { user } = await open();
    await user.click(menu().getByRole("button", { name: "Settings" }));
    expect(list().getByRole("button", { name: "Sign out" })).toBeInTheDocument();
    expect(list().queryByRole("link", { name: /^Install Kaeso/ })).not.toBeInTheDocument();
  });

  it("is no open dialog while it waits beside the screen, so the shortcuts go on working", async () => {
    signedIn();
    on("GET", "orgs/:org/projects/:project/limits", page([]));
    const { user } = await renderApp(LIMITS);
    const waiting = await builtMenu();
    expect(waiting).not.toHaveAttribute("role");
    await user.keyboard("?");
    expect(await screen.findByRole("dialog", { name: "Keyboard shortcuts" })).toBeInTheDocument();
  });

  it("lists the person's and the instance's settings for an instance admin without an organization", async () => {
    signedIn({ session: whoAmI({ memberships: [] }), memberships: [], projects: [] });
    const { user } = await open("/settings/account/profile");
    expect(areas()).toEqual(["Settings", "Help"]);
    await user.click(menu().getByRole("button", { name: "Settings" }));
    expect(within(list().getByRole("group", { name: "Instance" })).getByRole("link", { name: "Users" })).toHaveAttribute("href", "/settings/instance/users");
  });

  it("lists only the settings a person may open", async () => {
    signedIn({
      session: whoAmI({ user: person({ is_instance_admin: false }), can_administer_instance: false, memberships: [membership({ rights: ["webhooks.view"] })] }),
      memberships: [myMembership()],
    });
    const { user } = await open();
    await user.click(menu().getByRole("button", { name: "Settings" }));
    expect(
      within(list().getByRole("group", { name: "Northwind Labs" }))
        .getAllByRole("link")
        .map((l) => l.textContent),
    ).toEqual(["Webhooks"]);
    expect(list().queryByRole("group", { name: "Instance" })).not.toBeInTheDocument();
  });

  const TEAMS = Array.from({ length: 30 }, (_, i) => project({ id: `proj_${i}`, name: `Team ${String(i).padStart(2, "0")}` }));

  it("shows a preview neither the instance nor the projects one opened oneself", async () => {
    signedIn({ projects: TEAMS });
    window.localStorage.setItem("kaeso:recent-projects", '["proj_17"]');
    window.localStorage.setItem("kaeso:pins", JSON.stringify({ [person().id]: ["proj_19"] }));
    window.localStorage.setItem(
      "kaeso:recent",
      JSON.stringify([{ kind: "key", id: "one", label: "webhooks-key", href: `/orgs/${ORG}/projects/proj_1/keys?key=one` }]),
    );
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
    const { user } = await open(`/orgs/${ORG}`);
    await list().findByRole("link", { name: "Team 00" });
    for (const name of ["Team 17", "Team 19"]) expect(list().queryByRole("link", { name })).not.toBeInTheDocument();
    await user.click(menu().getByRole("button", { name: "Settings" }));
    expect(list().getByRole("link", { name: "General" })).toBeInTheDocument();
    expect(list().queryByRole("group", { name: "Instance" })).not.toBeInTheDocument();
    await user.type(menu().getByRole("searchbox", { name: "Search" }), "general");
    expect(await list().findByRole("button", { name: /^General/ })).toBeInTheDocument();
    await user.clear(menu().getByRole("searchbox", { name: "Search" }));
    await user.type(menu().getByRole("searchbox", { name: "Search" }), "webhooks");
    await waitFor(() => expect(list().getByText("Nothing matches. Try another word.")).toBeInTheDocument());
  });

  it("asks for the projects when it opens, and lists a few of many under the organizations, with a way to all of them", async () => {
    signedIn({ projects: TEAMS, memberships: [myMembership(), myMembership({ org_id: "org_globex", org_name: "Globex" })] });
    const { user } = await renderApp("/settings/account/profile");
    await builtMenu();
    expect(requests("GET", "orgs/:org/projects")).toHaveLength(0);
    await openMenu(user);
    await user.click(await waitFor(() => menu().getByRole("button", { name: "Home" })));
    await user.click(await menu().findByRole("button", { name: "Northwind Labs" }));
    await list().findByRole("link", { name: "All 30 projects" });
    expect(requests("GET", "orgs/:org/projects")).toHaveLength(1);
    expect(
      list()
        .getAllByRole("group")
        .map((g) => g.firstElementChild?.textContent),
    ).toEqual(["Organizations", "Projects"]);
    expect(within(list().getByRole("group", { name: "Projects" })).getAllByRole("link")).toHaveLength(6);
  });

  it("holds the rows of the projects while they load, so nothing under them moves", async () => {
    window.localStorage.setItem("kaeso:sidebar-projects", "4");
    signedIn();
    let answer = () => {};
    const held = new Promise<void>((resolve) => (answer = resolve));
    on("GET", "orgs/:org/projects", async () => (await held, page([project()])));
    const app = await renderApp("/settings/account/profile");
    await openMenu(app.user);
    await app.user.click(await waitFor(() => menu().getByRole("button", { name: "Home" })));
    const rows = within(list().getByRole("group", { name: "Projects" })).getByRole("status", { name: "Loading navigation" });
    expect(rows.children).toHaveLength(4);
    act(() => answer());
    expect(await list().findByRole("link", { name: "Checkout assistant" })).toBeInTheDocument();
    expect(rows).not.toBeInTheDocument();
  });

  it("says that the projects couldn't load instead of loading them forever, and tries again when asked", async () => {
    signedIn();
    on("GET", "orgs/:org/projects", () => apiError(500, "internal", "Not now"));
    const { user } = await renderApp("/settings/account/profile");
    await openMenu(user);
    await user.click(await waitFor(() => menu().getByRole("button", { name: "Home" })));
    const failed = await list().findByRole("button", { name: /^Projects couldn't load/ }, { timeout: 8000 });
    expect(list().queryByRole("status")).not.toBeInTheDocument();
    on("GET", "orgs/:org/projects", page([project()]));
    await user.click(failed);
    expect(await list().findByRole("link", { name: "Checkout assistant" })).toBeInTheDocument();
    expect(document.querySelector("[data-nav-sheet][data-open]")).not.toBeNull();
  }, 15_000);

  it("keeps the areas where they are while nobody knows yet which project one was in", async () => {
    signedIn();
    let answer = () => {};
    const held = new Promise<void>((resolve) => (answer = resolve));
    on("GET", "orgs/:org/projects", async () => (await held, page([project()])));
    const { user } = await renderApp("/settings/account/profile");
    await openMenu(user);
    await waitFor(() => expect(areas()).toEqual(["Home", "Project", "Settings", "Help"]));
    await user.click(menu().getByRole("button", { name: "Project" }));
    expect(list().getByRole("status", { name: "Loading navigation" })).toBeInTheDocument();
    act(() => answer());
    expect(await list().findByRole("link", { name: "API keys" })).toHaveAttribute("href", `/orgs/${ORG}/projects/${PROJECT}/keys`);
    expect(areas()).toEqual(["Home", "Project", "Settings", "Help"]);
  });

  it("settles before it opens whether the name leads elsewhere, and changes that only while it is closed", async () => {
    signedIn({
      session: whoAmI({ user: person({ is_instance_admin: false }), can_administer_instance: false, can_create_orgs: false }),
      projects: [project()],
    });
    let answer = () => {};
    const held = new Promise<void>((resolve) => (answer = resolve));
    on("GET", "orgs/:org/projects", async () => (await held, page([project()])));
    const { user } = await renderApp("/settings/account/profile");
    await openMenu(user);
    await user.click(await waitFor(() => menu().getByRole("button", { name: "Home" })));
    expect(menu().getByRole("button", { name: "Northwind Labs" })).toBeInTheDocument();
    act(() => answer());
    await list().findByRole("link", { name: "Checkout assistant" });
    expect(menu().getByRole("button", { name: "Northwind Labs" })).toBeInTheDocument();
    await user.click(menu().getByRole("button", { name: "Close navigation" }));
    await waitFor(() => expect(document.querySelector("[data-nav-sheet][data-open]")).toBeNull());
    await openMenu(user);
    await user.click(await waitFor(() => menu().getByRole("button", { name: "Home" })));
    expect(menu().queryByRole("button", { name: "Northwind Labs" })).not.toBeInTheDocument();
    expect(window.localStorage.getItem("kaeso:sidebar-projects")).toBe("1");
  });

  it("opens nothing with Enter in a field that was emptied", async () => {
    signedIn();
    const { router, user } = await open();
    const field = menu().getByRole("searchbox", { name: "Search" });
    await user.type(field, "webh");
    await list().findByRole("button", { name: /^Webhooks/ });
    await user.clear(field);
    await user.keyboard("{Enter}");
    await act(() => new Promise((resolve) => setTimeout(resolve, 50)));
    expect(router.state.location.pathname).toBe(LIMITS);
    expect(document.querySelector("[data-nav-sheet][data-open]")).not.toBeNull();
  });

  it("finds the one key among many projects of the same word, and says how much it found", async () => {
    signedIn({ projects: TEAMS });
    on("GET", "orgs/:org/projects/:project/keys", page([key({ id: "key_team", name: "team-web" })]));
    const { user } = await open();
    await user.type(menu().getByRole("searchbox", { name: "Search" }), "team");
    expect(await list().findByRole("button", { name: /^team-web/ })).toBeInTheDocument();
    const heard = menu()
      .getAllByRole("status")
      .find((s) => s.classList.contains("sr-only"));
    await waitFor(() => expect(heard).toHaveTextContent(/^\d+ results$/), { timeout: 2000 });
  });

  it("says that not every key could be searched instead of that nothing matches", async () => {
    signedIn();
    on("GET", "orgs/:org/projects/:project/keys", (request: ApiRequest) => {
      if (request.query.has("search")) return apiError(500, "internal", "Not now");
      return request.query.has("after") ? page([]) : page([key({ name: "checkout-web" })], "more");
    });
    const { user } = await open();
    await user.type(menu().getByRole("searchbox", { name: "Search" }), "zzzz");
    expect(await list().findByText("Not every key could be searched. Try again in a moment.", undefined, { timeout: 4000 })).toBeInTheDocument();
    expect(list().queryByText("Nothing matches. Try another word.")).not.toBeInTheDocument();
  });

  it("leads from its search to the other organizations and finds one by its name", async () => {
    signedIn({ memberships: [myMembership(), myMembership({ org_id: "org_globex", org_name: "Globex" })] });
    const { user } = await open();
    const field = menu().getByRole("searchbox", { name: "Search" });
    await user.type(field, "globex");
    expect(await list().findByRole("button", { name: "Globex" })).toBeInTheDocument();
    await user.clear(field);
    await user.type(field, "switch org");
    expect(await list().findByRole("button", { name: "Switch organization" })).toBeInTheDocument();
    await user.keyboard("{Enter}");
    expect(await list().findByRole("link", { name: "Globex" })).toHaveAttribute("href", "/orgs/org_globex");
  });

  it("signs out at the end of the settings", async () => {
    signedIn();
    on("POST", "auth/logout", noContent);
    const { user } = await open();
    await user.click(menu().getByRole("button", { name: "Settings" }));
    await user.click(list().getByRole("button", { name: "Sign out" }));
    await waitFor(() => expect(requests("POST", "auth/logout")).toHaveLength(1));
  });
});
