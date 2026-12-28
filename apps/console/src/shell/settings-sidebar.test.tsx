import { screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it, onTestFinished, vi } from "vitest";
import { ORG, PROJECT, membership, myMembership, signedIn, user as person, whoAmI } from "~/test/fixtures";
import { available, instanceOrg, me, orgUsage, updates } from "~/test/fixtures/instance-account";
import { member } from "~/test/fixtures/org";
import { on, page, requests } from "~/test/network";
import { defined } from "~/test/defined";
import { renderApp } from "~/test/render";

const PROFILE = "/settings/account/profile";

async function sidebar() {
  return screen.findByRole("navigation", { name: "Settings" });
}

const MEMBERS = `/settings/orgs/${ORG}/members`;

const panel = (nav: HTMLElement) => defined(nav.querySelector<HTMLElement>("[data-sidebar-panel]"));
const links = (part: HTMLElement) =>
  within(part)
    .getAllByRole("link")
    .map((l) => l.textContent);

describe("the settings sidebar", () => {
  it("lists the person's settings, the organization's and the instance's in one list, each under whose they are, and About last", async () => {
    signedIn();
    on("GET", "orgs/:org/members", page([member()]));
    window.localStorage.setItem("kaeso:last", JSON.stringify({ org: ORG, project: PROJECT }));
    await renderApp(MEMBERS);
    const nav = await sidebar();
    await within(nav).findByRole("link", { name: "Members" });
    expect(within(panel(nav)).getByText("Settings")).toBeInTheDocument();
    const own = (name: string) => links(within(nav).getByRole("group", { name }));
    expect(own("Account")).toEqual(["Profile", "Security", "Sessions", "API keys", "Agents", "Connections", "Memberships", "Notifications", "Appearance"]);
    expect(own("Northwind Labs")).toEqual([
      "General",
      "Members",
      "Security",
      "Guardrails",
      "Limits",
      "Platform keys",
      "Webhooks",
      "Shared links",
      "Logging",
      "Audit log",
    ]);
    expect(own("Instance")).toEqual(["General", "Users", "Organizations", "Logging", "Updates", "System", "Audit log"]);
    expect(links(panel(nav))).toEqual([...own("Account"), ...own("Northwind Labs"), ...own("Instance"), "About"]);
    expect(within(nav).getByRole("link", { name: "Members" })).toHaveAttribute("aria-current", "page");
    expect(within(nav).getByRole("link", { name: "Settings" })).toHaveAttribute("aria-current");
    expect(within(nav).getByRole("button", { name: "Ada Okafor" })).not.toHaveAttribute("aria-current");
    expect(within(nav).getByRole("link", { name: "Project" })).toHaveAttribute("href", `/orgs/${ORG}/projects/${PROJECT}`);
    expect(within(nav).getByRole("link", { name: "Home" })).toHaveAttribute("href", `/orgs/${ORG}`);
  });

  it("is one and the same list, row by row, while pages of every owner are chosen in it", async () => {
    signedIn();
    on("GET", "me", me());
    const { user, router } = await renderApp(PROFILE);
    const nav = await sidebar();
    const list = defined(panel(nav).querySelector<HTMLElement>("[data-sidebar-list]"));
    const rows = [...list.querySelectorAll("a")];
    for (const [owner, name, path] of [
      ["Northwind Labs", "Security", `/settings/orgs/${ORG}/security`],
      ["Instance", "Logging", "/settings/instance/logging"],
      ["Account", "Security", "/settings/account/security"],
    ] as const) {
      await user.click(within(within(nav).getByRole("group", { name: owner })).getByRole("link", { name }));
      await waitFor(() => expect(router.state.location.pathname).toBe(path));
      await waitFor(() =>
        expect(
          within(list)
            .getAllByRole("link", { current: "page" })
            .map((l) => l.getAttribute("href")),
        ).toEqual([path]),
      );
      expect(panel(nav).querySelector("[data-sidebar-list]")).toBe(list);
      expect([...list.querySelectorAll("a")]).toEqual(rows);
    }
  });

  it("has the person's and the instance's settings for an instance admin outside every organization", async () => {
    signedIn({ session: whoAmI({ memberships: [] }), memberships: [] });
    on("GET", "instance/updates", updates());
    await renderApp("/settings/instance/updates");
    const nav = await sidebar();
    expect(await within(nav).findByRole("link", { name: "Updates" })).toHaveAttribute("aria-current", "page");
    expect(
      within(nav)
        .getAllByRole("group")
        .map((g) => g.firstElementChild?.textContent),
    ).toEqual(["Account", "Instance"]);
    expect(within(nav).getByRole("link", { name: "Settings" })).toHaveAttribute("aria-current");
  });

  it("stays on the person's own organization while an instance admin looks at another one", async () => {
    signedIn();
    const other = "org_01k7c0nt0s0c0nt0s0c0nt0s00";
    on("GET", "instance/orgs/:org", instanceOrg({ id: other, name: "Contoso Research" }));
    on("GET", "instance/orgs/:org/usage", orgUsage());
    on("GET", "instance/orgs/:org/members", page([]));
    on("GET", "instance/orgs/:org/projects", page([]));
    await renderApp(`/settings/instance/orgs/${other}`);
    expect(await screen.findByRole("heading", { name: "Contoso Research", level: 1 })).toBeInTheDocument();
    const nav = await sidebar();
    expect(await within(panel(nav)).findByText("Northwind Labs")).toBeInTheDocument();
    expect(within(within(nav).getByRole("group", { name: "Northwind Labs" })).getByRole("link", { name: "General" })).toHaveAttribute(
      "href",
      `/settings/orgs/${ORG}/general`,
    );
    expect(within(nav).getByRole("link", { name: "Organizations" })).toHaveAttribute("aria-current", "page");
  });

  it("stays with the organization whose settings were opened, on the pages of the account and the instance too", async () => {
    const globex = { org_id: "org_globex", org_name: "Globex" };
    signedIn({ session: whoAmI({ memberships: [membership(), membership(globex)] }), memberships: [myMembership(), myMembership(globex)] });
    on("GET", "me", me());
    on("GET", "orgs/:org/members", page([]));
    window.localStorage.setItem("kaeso:last", JSON.stringify({ org: ORG, project: PROJECT }));
    const { user, router } = await renderApp("/settings/orgs/org_globex/members");
    const nav = await sidebar();
    await within(nav).findByRole("group", { name: "Globex" });
    await user.click(within(nav).getByRole("link", { name: "Profile" }));
    await waitFor(() => expect(router.state.location.pathname).toBe(PROFILE));
    expect(within(nav).getByRole("group", { name: "Globex" })).toBeInTheDocument();
    expect(within(nav).queryByRole("group", { name: "Northwind Labs" })).not.toBeInTheDocument();
  });

  it("stands at the page the press will open while the pointer rests on Settings", async () => {
    signedIn();
    window.localStorage.setItem("kaeso:areas", JSON.stringify({ settings: "instance/updates" }));
    const box = vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
      return this.getAttribute("href") === "/settings/instance/updates" ? new DOMRect(0, 900, 200, 30) : new DOMRect(0, 100, 200, 400);
    });
    onTestFinished(() => box.mockRestore());
    const { user } = await renderApp(`/orgs/${ORG}/projects`);
    const nav = await screen.findByRole("navigation", { name: "Console" });
    await screen.findByRole("separator");
    const gear = within(nav).getByRole("link", { name: "Settings" });
    await waitFor(() => expect(gear).toHaveAttribute("href", "/settings/instance/updates"));
    await user.hover(gear);
    await within(panel(nav)).findByRole("link", { name: "Updates" }, { timeout: 3000 });
    expect(defined(panel(nav).querySelector("[data-sidebar-list]")).scrollTop).toBe(900 - 100 - 185);
  });

  it("draws a different icon beside every page of a group, Guardrails apart from Security", async () => {
    signedIn();
    await renderApp(MEMBERS);
    const nav = await sidebar();
    const org = await within(nav).findByRole("group", { name: "Northwind Labs" });
    const drawing = (link: HTMLElement) => link.querySelector("svg")?.innerHTML ?? "";
    expect(drawing(within(org).getByRole("link", { name: "Guardrails" }))).not.toBe(drawing(within(org).getByRole("link", { name: "Security" })));
    for (const group of within(nav).getAllByRole("group")) {
      const drawings = within(group).getAllByRole("link").map(drawing);
      expect(new Set(drawings).size, group.textContent ?? "").toBe(drawings.length);
    }
  });

  it("marks Updates while a new version waits for the admin", async () => {
    signedIn();
    on("GET", "orgs/:org/members", page([member()]));
    on("GET", "instance/updates", available({ can_apply: false }));
    await renderApp(MEMBERS);
    expect(await within(await sidebar()).findByRole("link", { name: /^Updates.*New$/ })).toHaveAttribute("href", "/settings/instance/updates");
  });

  it("shows only the organization pages the person may see and no instance pages to members", async () => {
    signedIn({ session: whoAmI({ user: person({ is_instance_admin: false }), memberships: [membership({ rights: ["org.view"] })] }) });
    await renderApp(`/settings/orgs/${ORG}/general`);
    const nav = await sidebar();
    expect(links(await within(nav).findByRole("group", { name: "Northwind Labs" }))).toEqual(["General", "Security", "Logging"]);
    expect(within(nav).queryByRole("group", { name: "Instance" })).not.toBeInTheDocument();
  });

  it("finds a page of every kind, each under whose it is, and by its owner's name, too", async () => {
    signedIn();
    on("GET", "me", me());
    on("GET", "instance/updates", updates());
    const { user, router } = await renderApp(PROFILE);
    const nav = await sidebar();
    const search = await within(nav).findByRole("searchbox", { name: "Search settings" });
    const found = () =>
      within(panel(nav))
        .getAllByRole("link")
        .map((l) => l.getAttribute("href"));
    await user.type(search, "audit");
    expect(found()).toEqual([`/settings/orgs/${ORG}/audit-log`, "/settings/instance/audit-log"]);
    await user.clear(search);
    await user.type(search, "northwind audit");
    expect(found()).toEqual([`/settings/orgs/${ORG}/audit-log`]);
    // As one word, which is how Chinese writes the two.
    await user.clear(search);
    await user.type(search, "instanceupdates");
    expect(links(panel(nav))).toEqual(["Updates"]);
    await user.clear(search);
    await user.type(search, "abo");
    expect(found()).toEqual(["/settings/about"]);
    await user.clear(search);
    // A page of just this name comes before one that only begins with it.
    await user.type(search, "members{Enter}");
    await waitFor(() => expect(router.state.location.pathname).toBe(MEMBERS));
    await user.clear(search);
    await user.type(search, "instance up{Enter}");
    await waitFor(() => expect(router.state.location.pathname).toBe("/settings/instance/updates"));
  });

  it("filters the pages by name and opens the first match with Enter", async () => {
    signedIn();
    on("GET", "me", me());
    const { user, router } = await renderApp(PROFILE);
    const nav = await sidebar();
    const search = within(nav).getByRole("searchbox", { name: "Search settings" });
    await user.type(search, "zzz");
    expect(within(nav).getByText("No settings match")).toBeInTheDocument();
    await user.clear(search);
    await user.type(search, "  sess  ");
    expect(links(panel(nav))).toEqual(["Sessions"]);
    await user.type(search, "{Enter}");
    await waitFor(() => expect(router.state.location.pathname).toBe("/settings/account/sessions"));
  });

  it("empties the search from its clear button or with Escape, which brings every page back", async () => {
    signedIn();
    on("GET", "me", me());
    const { user } = await renderApp(PROFILE);
    const nav = await sidebar();
    const all = links(panel(nav));
    const search = within(nav).getByRole("searchbox", { name: "Search settings" });
    await user.type(search, "sess");
    expect(links(panel(nav))).toEqual(["Sessions"]);
    await user.click(within(nav).getByRole("button", { name: "Clear search" }));
    expect(search).toHaveValue("");
    expect(search).toHaveFocus();
    expect(links(panel(nav))).toEqual(all);
    await user.type(search, "sess");
    await user.keyboard("{Escape}");
    expect(search).toHaveValue("");
    expect(links(panel(nav))).toEqual(all);
  });

  it("prefetches a page's data when the pointer rests on its link", async () => {
    signedIn();
    on("GET", "me", me());
    on("GET", "orgs/:org/webhooks", page([]));
    const { user } = await renderApp(`/settings/orgs/${ORG}/general`);
    const nav = await sidebar();
    await user.hover(await within(nav).findByText("Instance"));
    expect(requests("GET", "orgs/:org/webhooks")).toHaveLength(0);
    await user.hover(within(nav).getByRole("link", { name: "Webhooks" }));
    await waitFor(() => expect(requests("GET", "orgs/:org/webhooks")).toHaveLength(1));
  });
});
