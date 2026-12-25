import { act, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { mcpServersQuery } from "~/api/queries/mcp-servers";
import { projectServersQuery } from "~/api/queries/tools";
import { queryClient } from "~/query";
import { ORG, OTHER_PROJECT, PROJECT, myMembership, signedIn, whoAmI, membership } from "~/test/fixtures";
import { apiKey, listed, me, projectData, projectPath } from "~/test/fixtures/project";
import { methods } from "~/test/fixtures/public";
import { logRow } from "~/test/fixtures/project-logs";
import { apiError, on, page, requests } from "~/test/network";
import { renderApp, type RenderedApp } from "~/test/render";

const OTHER_ORG = "org_contoso";
const sidebar = () => screen.getByRole("navigation", { name: "Console" });
const frame = () => document.querySelector("[data-app-frame]");
const skeletons = () => document.querySelectorAll(".animate-skeleton");

function project() {
  signedIn({
    session: whoAmI({ memberships: [membership(), membership({ org_id: OTHER_ORG, org_name: "Contoso Research" })] }),
    memberships: [myMembership(), myMembership({ org_id: OTHER_ORG, org_name: "Contoso Research", projects: [] })],
  });
  projectData({ keys: [apiKey()], members: [me()] });
  on("GET", "orgs/:org/projects/:project/logs", listed([logRow({ id: "req_latest" })]));
  on("GET", "orgs/:org/projects/:project/usage", { data: [] });
  on("GET", "orgs/:org/projects/:project/usage/timeline", { data: [] });
  on("GET", "orgs/:org/projects/:project/audit-log", page([]));
  on("GET", "orgs/:org/usage", { data: [] });
  on("GET", "orgs/:org/usage/timeline", { data: [] });
  on("GET", "orgs/:org/members", page([]));
  on("GET", "orgs/:org/invites", page([]));
  on("GET", "orgs/:org/credentials", page([]));
  on("GET", "orgs/:org/mcp-servers", page([]));
  on("GET", "orgs/:org/audit-log", page([]));
}

async function go(app: RenderedApp, href: string) {
  await act(() => app.router.navigate({ href }));
  await waitFor(() => expect(app.router.state.status).toBe("idle"));
}

async function back(app: RenderedApp) {
  await act(async () => {
    app.router.history.back();
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
  await waitFor(() => expect(app.router.state.status).toBe("idle"));
}

describe("moving around the console", () => {
  it("keeps the frame and the sidebar mounted across pages, projects, the projects list, settings and organizations", async () => {
    project();
    const app = await renderApp(projectPath());
    await screen.findByRole("heading", { name: "Overview", level: 1 });
    const kept = { frame: frame(), sidebar: sidebar() };

    for (const href of [projectPath("keys"), projectPath("logs"), `/orgs/${ORG}/projects`, `/orgs/${ORG}`, `/orgs/${ORG}/projects/proj_support`]) {
      await go(app, href);
      expect(frame()).toBe(kept.frame);
      expect(sidebar()).toBe(kept.sidebar);
    }

    await go(app, "/settings/account/appearance");
    await screen.findByRole("heading", { name: "Appearance", level: 1 });
    expect(frame()).toBe(kept.frame);

    await go(app, `/orgs/${OTHER_ORG}`);
    expect(frame()).toBe(kept.frame);
    const theirs = sidebar();
    await go(app, `/orgs/${ORG}`);
    expect(frame()).toBe(kept.frame);
    expect(sidebar()).toBe(theirs);
  });

  it("shows a loading page while the first page's data is on its way, not a blank one", async () => {
    project();
    const held: (() => void)[] = [];
    on("GET", "orgs/:org/projects/:project/keys", () => new Promise((resolve) => held.push(() => resolve(page([apiKey()])))));
    const opening = renderApp(projectPath("keys"));
    expect(await screen.findByRole("navigation", { name: "Console" }, { timeout: 4000 })).toBeInTheDocument();
    expect(await screen.findByRole("grid", { name: "Loading" }, { timeout: 4000 })).toHaveAttribute("aria-busy", "true");
    act(() => held.splice(0).forEach((answer) => answer()));
    await opening;
    expect(await screen.findByRole("heading", { name: "API keys", level: 1 }, { timeout: 4000 })).toBeInTheDocument();
  });

  it("shows a loading settings page while an organization's data is on its way", async () => {
    project();
    const held: (() => void)[] = [];
    on("GET", "instance/orgs/:org", () => new Promise((resolve) => held.push(() => resolve(apiError(404, "not_found", "No such organization.")))));
    const opening = renderApp(`/settings/instance/orgs/${ORG}`);
    await waitFor(() => expect(skeletons().length).toBeGreaterThan(0), { timeout: 4000 });
    expect(screen.getByRole("navigation", { name: "Settings" })).toBeInTheDocument();
    expect(screen.queryByRole("grid", { name: "Loading" })).not.toBeInTheDocument();
    act(() => held.splice(0).forEach((answer) => answer()));
    await opening;
  });

  it("says it is opening while the sign-in page's methods are on their way", async () => {
    on("GET", "auth/session", apiError(401, "authentication", "Sign in to continue."));
    const held: (() => void)[] = [];
    on("GET", "auth/methods", () => new Promise((resolve) => held.push(() => resolve(methods()))));
    const opening = renderApp("/sign-in");
    expect(await screen.findByRole("heading", { name: "Opening Kaeso…" }, { timeout: 4000 })).toBeInTheDocument();
    act(() => held.splice(0).forEach((answer) => answer()));
    await opening;
    expect(await screen.findByRole("heading", { name: "Sign in" }, { timeout: 4000 })).toBeInTheDocument();
  });

  it("shows a loading page when the next page's data takes a moment, not the last page", async () => {
    project();
    const held: (() => void)[] = [];
    on("GET", "orgs/:org/projects/:project/keys", () => new Promise((resolve) => held.push(() => resolve(page([apiKey()])))));
    const app = await renderApp(projectPath("members"));
    await screen.findByRole("heading", { name: "Members", level: 1 });
    await app.user.click(within(sidebar()).getByRole("link", { name: "API keys" }));
    expect(await screen.findByRole("grid", { name: "Loading" }, { timeout: 4000 })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "API keys", level: 1 })).toBeInTheDocument();
    // Beside the sidebar the bars come with the name: the wait before them is behind the press already (styles.css).
    expect(screen.getByRole("grid", { name: "Loading" }).closest("[data-bars-at-once]")).not.toBeNull();
    expect(screen.queryByRole("heading", { name: "Members", level: 1 })).not.toBeInTheDocument();
    act(() => held.splice(0).forEach((answer) => answer()));
    expect(await screen.findByRole("gridcell", { name: /checkout-web/ }, { timeout: 4000 })).toBeInTheDocument();
    expect(screen.queryByRole("grid", { name: "Loading" })).not.toBeInTheDocument();
  });

  it("keeps the page's header while the keys a filter asks for are on their way", async () => {
    project();
    const held: (() => void)[] = [];
    on("GET", "orgs/:org/projects/:project/keys", ({ query }: { query: URLSearchParams }) =>
      query.get("user") ? new Promise((resolve) => held.push(() => resolve(page([apiKey()])))) : page([apiKey()]),
    );
    const app = await renderApp(projectPath("keys"));
    const title = await screen.findByRole("heading", { name: "API keys", level: 1 });
    act(() => void app.router.navigate({ href: projectPath("keys?owner=user:usr_ada") }));
    await new Promise((resolve) => setTimeout(resolve, 1300));
    expect(title).toBeVisible();
    expect(screen.getByRole("grid", { name: "Keys" })).toHaveAttribute("aria-busy", "true");
    act(() => held.splice(0).forEach((answer) => answer()));
    expect(await screen.findByRole("gridcell", { name: /checkout-web/ })).toBeInTheDocument();
  });

  it("shows a loading page, not another project's buttons, while that project's keys are on their way", async () => {
    project();
    const held: (() => void)[] = [];
    on("GET", "orgs/:org/projects/:project/keys", ({ params }: { params: Record<string, string> }) =>
      params.project === OTHER_PROJECT ? new Promise((resolve) => held.push(() => resolve(page([])))) : page([apiKey()]),
    );
    const app = await renderApp(projectPath("keys"));
    await screen.findByRole("gridcell", { name: /checkout-web/ });
    act(() => void app.router.navigate({ href: `/orgs/${ORG}/projects/${OTHER_PROJECT}/keys` }));
    expect(await screen.findByRole("grid", { name: "Loading" }, { timeout: 4000 })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Create key" })).not.toBeInTheDocument();
    act(() => held.splice(0).forEach((answer) => answer()));
    expect(await screen.findByText("No keys yet", undefined, { timeout: 4000 })).toBeInTheDocument();
  });

  it.each([
    ["a project's", projectPath("analytics"), "orgs/:org/projects/:project/mcp-servers", projectServersQuery(ORG, PROJECT).queryKey],
    ["the organization's", `/orgs/${ORG}/analytics`, "orgs/:org/mcp-servers", mcpServersQuery(ORG).queryKey],
  ])("keeps %s analytics while its server list is asked for again with another period", async (_whose, path, servers, queryKey) => {
    project();
    on("GET", servers, page([]));
    const app = await renderApp(path);
    const title = await screen.findByRole("heading", { name: "Analytics", level: 1 });
    const known = queryClient.getQueryCache().find({ queryKey });
    expect(known?.state.data).toBeDefined();
    known?.setState({ dataUpdatedAt: 0 });
    let asked = 0;
    on("GET", servers, () => new Promise(() => void asked++));
    act(() => void app.router.navigate({ href: `${path}?period=30d` }));
    await new Promise((resolve) => setTimeout(resolve, 1300));
    expect(asked).toBe(1);
    expect(title).toBeVisible();
  });

  it("opens analytics without asking for servers someone may not see", async () => {
    signedIn({ projectRights: ["project.view", "usage.view"] });
    projectData();
    await renderApp(projectPath("analytics"));
    expect(await screen.findByRole("heading", { name: "Analytics", level: 1 })).toBeInTheDocument();
    expect(requests("GET", "orgs/:org/projects/:project/mcp-servers")).toHaveLength(0);
  });

  it("starts a page's data when a pointer reaches its link in the sidebar, before the click", async () => {
    project();
    const app = await renderApp(`/orgs/${ORG}/projects`);
    await screen.findByRole("heading", { name: "Projects", level: 1 });
    // The page's own question: the sidebar asks for all limits once a page has rested, for its marks.
    const asked = () => requests("GET", "orgs/:org/projects/:project/limits").filter((r) => r.query.has("level"));
    expect(asked()).toHaveLength(0);

    await app.user.hover(within(sidebar()).getByRole("link", { name: /Checkout assistant/ }));
    await waitFor(() => expect(asked()).toHaveLength(1));
    expect(app.router.state.location.pathname).toBe(`/orgs/${ORG}/projects`);

    await app.user.click(within(sidebar()).getByRole("link", { name: /Checkout assistant/ }));
    await screen.findByRole("heading", { name: "Overview", level: 1 });
    expect(asked()).toHaveLength(1);
  });

  it("starts a page's data when a link to it in the page gets the keyboard's focus", async () => {
    project();
    await renderApp(projectPath());
    const latest = await screen.findByRole("list", { name: "Latest requests" });
    await waitFor(() => expect(within(latest).getAllByRole("listitem")).toHaveLength(1));
    const fullList = () => requests("GET", "orgs/:org/projects/:project/logs").filter((r) => r.query.get("limit") === "100");
    expect(fullList()).toHaveLength(0);

    act(() =>
      screen
        .getByRole("main")
        .querySelector<HTMLElement>(`a[href="${projectPath("logs")}"]`)
        ?.focus(),
    );
    await waitFor(() => expect(fullList()).toHaveLength(1));
  });

  it("returns a page to where it was scrolled on Back and on Forward, and opens a new page at its top", async () => {
    project();
    const app = await renderApp(projectPath());
    await screen.findByRole("heading", { name: "Overview", level: 1 });
    const body = () => {
      const scroller = document.querySelector<HTMLElement>("main > div[data-frame-body]");
      if (!scroller) throw new Error("The page has no body to scroll.");
      return scroller;
    };
    const scrollTo = (top: number) =>
      act(() => {
        body().scrollTop = top;
        body().dispatchEvent(new Event("scroll", { bubbles: true }));
      });
    scrollTo(320);

    await go(app, projectPath("keys"));
    await screen.findByRole("heading", { name: "API keys", level: 1 });
    expect(body().scrollTop).toBe(0);
    scrollTo(40);

    await back(app);
    await screen.findByRole("heading", { name: "Overview", level: 1 });
    await waitFor(() => expect(body().scrollTop).toBe(320));

    await act(async () => {
      app.router.history.forward();
      await new Promise((resolve) => setTimeout(resolve, 0));
    });
    await screen.findByRole("heading", { name: "API keys", level: 1 });
    await waitFor(() => expect(body().scrollTop).toBe(40));
  });

  it("opens a page seen before with its data at once, no skeleton, and doesn't ask again while that is fresh", async () => {
    project();
    const app = await renderApp(projectPath());
    const latest = await screen.findByRole("list", { name: "Latest requests" });
    await waitFor(() => expect(within(latest).getAllByRole("listitem")).toHaveLength(1));
    await waitFor(() => expect(skeletons()).toHaveLength(0));
    const asked = requests("GET").length;
    const newest = requests("GET", "orgs/:org/projects/:project/logs").length;

    await go(app, projectPath("keys"));
    await screen.findByRole("heading", { name: "API keys", level: 1 });
    await back(app);

    expect(screen.getByRole("heading", { name: "Overview", level: 1 })).toBeInTheDocument();
    expect(within(screen.getByRole("list", { name: "Latest requests" })).getAllByRole("listitem")).toHaveLength(1);
    expect(skeletons()).toHaveLength(0);
    expect(requests("GET", "orgs/:org/projects/:project/logs")).toHaveLength(newest);
    expect(
      requests("GET")
        .slice(asked)
        .map((r) => r.path),
    ).not.toContain(`/platform/v1/orgs/${ORG}/projects/${PROJECT}/members`);
  });

  it("asks again, quietly, for moving data older than a minute, but not for settled data four minutes old", async () => {
    project();
    const app = await renderApp(projectPath("keys"));
    await screen.findByRole("heading", { name: "API keys", level: 1 });
    await go(app, projectPath("members"));
    await screen.findByRole("heading", { name: "Members", level: 1 });
    const age = (key: readonly unknown[], ms: number) => {
      for (const q of queryClient.getQueryCache().findAll({ queryKey: key })) q.setState({ dataUpdatedAt: Date.now() - ms });
    };
    const keysAsked = requests("GET", "orgs/:org/projects/:project/keys").length;

    age(["orgs", ORG, "projects", PROJECT, "keys"], 61_000);
    age(["orgs", ORG, "projects", PROJECT, "members"], 4 * 60_000);
    const membersAsked = requests("GET", "orgs/:org/projects/:project/members").length;
    await back(app);
    expect(screen.getByRole("heading", { name: "API keys", level: 1 })).toBeInTheDocument();
    expect(skeletons()).toHaveLength(0);
    await waitFor(() => expect(requests("GET", "orgs/:org/projects/:project/keys").length).toBeGreaterThan(keysAsked));

    await go(app, projectPath("members"));
    expect(skeletons()).toHaveLength(0);
    expect(requests("GET", "orgs/:org/projects/:project/members")).toHaveLength(membersAsked);
  });
});
