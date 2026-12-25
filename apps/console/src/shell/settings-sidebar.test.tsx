import { screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { ORG, PROJECT, membership, signedIn, user as person, whoAmI } from "~/test/fixtures";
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
const links = (nav: HTMLElement) =>
  within(panel(nav))
    .getAllByRole("link")
    .map((l) => l.textContent);

describe("the settings sidebar", () => {
  it("lists the organization's pages under its name, the ones opened most first, then the instance's", async () => {
    signedIn();
    on("GET", "orgs/:org/members", page([member()]));
    await renderApp(MEMBERS);
    const nav = await sidebar();
    await within(nav).findByRole("link", { name: "Members" });
    expect(within(panel(nav)).getByText("Northwind Labs")).toBeInTheDocument();
    expect(links(nav).slice(0, 5)).toEqual(["Members", "Limits", "Audit log", "General", "Security"]);
    expect(within(nav).getByRole("link", { name: "Members" })).toHaveAttribute("aria-current", "page");
    expect(within(nav).getByRole("link", { name: "Platform keys" })).toHaveAttribute("href", `/settings/orgs/${ORG}/platform-keys`);
    expect(within(within(nav).getByRole("group", { name: "Instance" })).getByRole("link", { name: "System" })).toHaveAttribute(
      "href",
      "/settings/instance/system",
    );
    expect(within(nav).queryByRole("link", { name: "Profile" })).not.toBeInTheDocument();
    expect(within(nav).getByRole("link", { name: "Organization settings" })).toHaveAttribute("aria-current");
  });

  it("shows the person's own pages beside their picture, and the rail leads back to where they were", async () => {
    signedIn();
    on("GET", "me", me());
    window.localStorage.setItem("kaeso:last", JSON.stringify({ org: ORG, project: PROJECT }));
    await renderApp(PROFILE);
    const nav = await sidebar();
    expect(await within(nav).findByRole("link", { name: "Profile" })).toHaveAttribute("aria-current", "page");
    expect(within(nav).queryByRole("link", { name: "Members" })).not.toBeInTheDocument();
    expect(within(nav).getByRole("button", { name: "Ada Okafor" })).toHaveAttribute("aria-current");
    expect(within(nav).getByRole("link", { name: "Project" })).toHaveAttribute("href", `/orgs/${ORG}/projects/${PROJECT}`);
    expect(within(nav).getByRole("link", { name: "Home" })).toHaveAttribute("href", `/orgs/${ORG}`);
  });

  it("is headed Instance for an instance admin outside every organization", async () => {
    signedIn({ session: whoAmI({ memberships: [] }), memberships: [] });
    on("GET", "instance/updates", updates());
    await renderApp("/settings/instance/updates");
    const nav = await sidebar();
    expect(await within(nav).findByRole("link", { name: "Updates" })).toHaveAttribute("aria-current", "page");
    expect(within(panel(nav)).getByText("Instance")).toBeInTheDocument();
    expect(within(nav).getByRole("link", { name: "Instance" })).toHaveAttribute("aria-current");
    expect(links(nav)).not.toContain("Members");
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
    expect(within(within(nav).getByRole("group", { name: "Settings" })).getByRole("link", { name: "General" })).toHaveAttribute(
      "href",
      `/settings/orgs/${ORG}/general`,
    );
    expect(within(nav).getByRole("link", { name: "Organizations" })).toHaveAttribute("aria-current", "page");
  });

  it("draws a different icon beside every page of a group, Guardrails apart from Security", async () => {
    signedIn();
    await renderApp(MEMBERS);
    const nav = await sidebar();
    const org = await within(nav).findByRole("group", { name: "Settings" });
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
    await within(nav).findByRole("link", { name: "General" });
    expect(links(nav)).toEqual(["General", "Security", "Logging"]);
  });

  it("ends the person's pages with About, and finds it by name from the organization's too", async () => {
    signedIn();
    on("GET", "me", me());
    on("GET", "orgs/:org/members", page([member()]));
    on("GET", "instance/updates", updates());
    const { user, router } = await renderApp(MEMBERS);
    const nav = await sidebar();
    const search = await within(nav).findByRole("searchbox", { name: "Search settings" });
    await user.type(search, "abo");
    expect(links(nav)).toEqual(["About"]);
    await user.type(search, "{Enter}");
    await waitFor(() => expect(router.state.location.pathname).toBe("/settings/about"));
    expect(within(nav).getByRole("link", { name: "About" })).toHaveAttribute("aria-current", "page");
    await user.clear(await within(nav).findByRole("searchbox", { name: "Search settings" }));
    expect(links(nav).at(0)).toBe("Profile");
    expect(links(nav).at(-1)).toBe("About");
  });

  it("finds a page of every kind, each under whose it is", async () => {
    signedIn();
    on("GET", "me", me());
    const { user } = await renderApp(PROFILE);
    const nav = await sidebar();
    await user.type(await within(nav).findByRole("searchbox", { name: "Search settings" }), "audit");
    expect(links(within(nav).getByRole("group", { name: "Northwind Labs" }).closest("nav") as HTMLElement)).toEqual(["Audit log", "Audit log"]);
    expect(within(nav).getByRole("group", { name: "Instance" })).toHaveTextContent("Audit log");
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
    expect(links(nav)).toEqual(["Sessions"]);
    await user.type(search, "{Enter}");
    await waitFor(() => expect(router.state.location.pathname).toBe("/settings/account/sessions"));
  });

  it("empties the search from its clear button or with Escape, which brings every page back", async () => {
    signedIn();
    on("GET", "me", me());
    const { user } = await renderApp(PROFILE);
    const nav = await sidebar();
    const all = links(nav);
    const search = within(nav).getByRole("searchbox", { name: "Search settings" });
    await user.type(search, "sess");
    expect(links(nav)).toEqual(["Sessions"]);
    await user.click(within(nav).getByRole("button", { name: "Clear search" }));
    expect(search).toHaveValue("");
    expect(search).toHaveFocus();
    expect(links(nav)).toEqual(all);
    await user.type(search, "sess");
    await user.keyboard("{Escape}");
    expect(search).toHaveValue("");
    expect(links(nav)).toEqual(all);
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
