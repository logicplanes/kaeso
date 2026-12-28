import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it, onTestFinished } from "vitest";
import { ORG, PROJECT, membership, myMembership, project, signedIn, whoAmI } from "~/test/fixtures";
import { projectData } from "~/test/fixtures/project";
import { on, page, type ApiRequest } from "~/test/network";
import { onScreen } from "~/test/phone";
import { renderApp } from "~/test/render";

const OTHER = "proj_01J9Z8QK3V5T7X9B1D3F5H7K9Q";
const GLOBEX = "org_01J9Z8QK3V5T7X9B1D3F5H7K9G";
const HIDDEN = "kaeso:kaeso:sidebar:collapsed";

const column = () => document.querySelector<HTMLElement>("[data-sidebar-panel]");
const over = () => !!column()?.hasAttribute("data-panel-over");
const nav = () => screen.getByRole("navigation", { name: /Console|Settings/, hidden: true });
const tile = (area: string) => nav().querySelector<HTMLElement>(`[data-area=${area}]`) as HTMLElement;

function tap(el: Element) {
  fireEvent.pointerDown(el, { pointerType: "touch" });
  fireEvent.click(el, { detail: 1 });
}

/** A tablet held sideways whose panel is hidden, on the organization's overview, with the project's pages brought over it. */
async function overThePage(path: string, bring: () => void, size = { width: 1180, height: 820, touch: true }) {
  onScreen(size);
  window.localStorage.setItem(HIDDEN, "true");
  signedIn({
    projects: [project({ name: "Checkout assistant" }), project({ id: OTHER, name: "Search ranking" })],
    session: whoAmI({ memberships: [membership(), membership({ org_id: GLOBEX, org_name: "Globex" })] }),
    memberships: [myMembership(), myMembership({ org_id: GLOBEX, org_name: "Globex" })],
  });
  projectData();
  // The other places' pages take a moment, in which the last one stays.
  on("GET", "orgs/:org/projects/:project/limits", async (r: ApiRequest) => {
    if (r.path.includes(OTHER)) await new Promise((resolve) => setTimeout(resolve, 60));
    return page([]);
  });
  const app = await renderApp(path);
  await waitFor(() => expect(screen.getByRole("main").querySelector("h1")).not.toBeNull());
  // The part of the sidebar that listens to the page arrives once the page is idle.
  await act(() => new Promise((resolve) => setTimeout(resolve, 300)));
  bring();
  await waitFor(() => expect(over()).toBe(true));
  await within(nav()).findByRole("button", { name: "Checkout assistant", description: "Switch project" });

  // No moment in which the panel is gone and the last page still there, nor one with the next page under the panel.
  const first = screen.getByRole("main").querySelector("h1")?.closest("header");
  let wrong = 0;
  const watch = new MutationObserver(() => (wrong += Number(over() !== !!first?.isConnected)));
  watch.observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ["data-panel-over"] });
  onTestFinished(() => watch.disconnect());
  return { ...app, wrong: () => wrong };
}

const onTablet = () => overThePage(`/orgs/${ORG}`, () => tap(tile("project")));

describe("a panel that only looks over the page", () => {
  it.each([
    ["another project", "Search ranking", OTHER],
    ["the project it names, from the organization's page", "Checkout assistant", PROJECT],
    ["all projects", "All projects", "/projects"],
  ])("goes with the page when %s is chosen at its head", async (_what, choice, path) => {
    const { user, router, wrong } = await onTablet();
    await user.click(within(nav()).getByRole("button", { name: "Checkout assistant", description: "Switch project" }));
    await user.click(await screen.findByRole("option", { name: choice }));
    await waitFor(() => expect(over()).toBe(false));
    await waitFor(() => expect(router.state.location.pathname).toContain(path));
    expect(wrong()).toBe(0);
    // What was chosen before for this window stays.
    expect(window.localStorage.getItem(HIDDEN)).toBe("true");
  });

  it("goes with the page from the organization's and the person's menu, and with a page of its own", async () => {
    const { user, router, wrong } = await onTablet();
    await user.click(within(nav()).getByRole("button", { name: /Ada|Grace|Account/, description: "Settings and sign out" }));
    await user.click(await screen.findByRole("menuitem", { name: "Settings" }));
    await waitFor(() => expect(over()).toBe(false));
    expect(router.state.location.pathname).toBe("/settings/account/profile");
    expect(wrong()).toBe(0);
  });

  it("goes when another organization is chosen", async () => {
    const { user, router, wrong } = await onTablet();
    await user.click(within(nav()).getByRole("button", { description: "Switch or create an organization" }));
    await user.click(await screen.findByRole("menuitemradio", { name: /Globex/ }));
    await waitFor(() => expect(over()).toBe(false));
    expect(router.state.location.pathname).toBe(`/orgs/${GLOBEX}`);
    expect(wrong()).toBe(0);
  });

  it("goes at once with a mouse and by keyboard when people choose where they are", async () => {
    const { user, router } = await overThePage(`/orgs/${ORG}/projects/${PROJECT}/limits`, () => fireEvent.keyDown(window, { key: "[" }), {
      width: 700,
      height: 800,
      touch: false,
    });
    const name = within(nav()).getByRole("button", { name: "Checkout assistant", description: "Switch project" });
    act(() => name.focus());
    await user.keyboard("{Enter}");
    await screen.findByRole("option", { name: "Checkout assistant" });
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("option")).toBeNull());
    expect(over()).toBe(true);
    await user.keyboard("{Enter}");
    await user.click(await screen.findByRole("option", { name: "Checkout assistant" }));
    await waitFor(() => expect(over()).toBe(false));
    await waitFor(() => expect(tile("project")).toHaveFocus());
    expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${PROJECT}/limits`);
  });

  it("goes at once with its row for the overview people are on, whose own address ends in a slash", async () => {
    const { user } = await overThePage(`/orgs/${ORG}/projects/${PROJECT}`, () => fireEvent.keyDown(window, { key: "[" }), {
      width: 700,
      height: 800,
      touch: false,
    });
    await user.click(within(nav()).getByRole("link", { name: "Overview" }));
    await waitFor(() => expect(over()).toBe(false));
  });
});
