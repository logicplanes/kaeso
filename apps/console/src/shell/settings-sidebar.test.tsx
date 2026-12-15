import { screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { ORG, PROJECT, membership, signedIn, user as person, whoAmI } from "~/test/fixtures";
import { instanceOrg, me, orgUsage, updates } from "~/test/fixtures/instance-account";
import { member } from "~/test/fixtures/org";
import { on, page, requests } from "~/test/network";
import { renderApp } from "~/test/render";

const PROFILE = "/settings/account/profile";

async function sidebar() {
  return screen.findByRole("navigation", { name: "Settings" });
}

// The settings' own panel, beside the rail.
const links = (nav: HTMLElement) =>
  within(nav.querySelector<HTMLElement>(".sidebar-panel") ?? nav)
    .getAllByRole("link")
    .map((l) => l.getAttribute("aria-label") ?? l.textContent);

describe("the settings sidebar", () => {
  it("lists the account, organization and instance pages, and the rail's Home leads back to the console", async () => {
    signedIn();
    on("GET", "me", me());
    window.localStorage.setItem("kaeso:last", JSON.stringify({ org: ORG, project: PROJECT }));
    await renderApp(PROFILE);
    const nav = await sidebar();
    await within(nav).findByRole("link", { name: "Profile" });
    expect(within(nav).getByRole("link", { name: "Profile" })).toHaveAttribute("aria-current", "page");
    expect(within(nav).getByRole("link", { name: "Home" })).toHaveAttribute("href", `/orgs/${ORG}/projects/${PROJECT}`);
    expect(within(nav).getByText("Northwind Labs", { selector: ".sidebar-panel *" })).toBeInTheDocument();
    expect(within(nav).getByRole("link", { name: "Platform keys" })).toHaveAttribute("href", `/settings/orgs/${ORG}/platform-keys`);
    expect(within(nav).getByRole("link", { name: "System" })).toHaveAttribute("href", "/settings/instance/system");
    expect(within(nav).queryByRole("link", { name: "Model sources" })).not.toBeInTheDocument();
    expect(within(nav).getAllByRole("link", { name: "Audit log" })).toHaveLength(2);
  });

  it("titles its panel Settings, which the rail's Settings, the current area, hides and shows", async () => {
    signedIn();
    on("GET", "me", me());
    const { user } = await renderApp(PROFILE);
    const nav = await sidebar();
    const title = await within(nav).findByText("Settings", { selector: ".sidebar-panel *" });
    const profile = await within(nav).findByRole("link", { name: "Profile" });
    expect(title.compareDocumentPosition(profile) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    const area = within(nav).getByRole("button", { name: "Settings" });
    expect(area).toHaveAttribute("aria-current", "true");
    await user.click(area);
    expect(area).toHaveAttribute("aria-expanded", "false");
    expect(within(nav).queryByRole("link", { name: "Profile" })).not.toBeInTheDocument();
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
    const org = await within(nav).findByRole("group", { name: "Northwind Labs" });
    expect(within(org).getByRole("link", { name: "General" })).toHaveAttribute("href", `/settings/orgs/${ORG}/general`);
    expect(within(nav).getByRole("link", { name: "Organizations" })).toHaveAttribute("aria-current", "page");
  });

  it("draws a different icon beside every page of a group, Guardrails apart from Security", async () => {
    signedIn();
    on("GET", "me", me());
    await renderApp(PROFILE);
    const nav = await sidebar();
    const org = await within(nav).findByRole("group", { name: "Northwind Labs" });
    const drawing = (link: HTMLElement) => link.querySelector("svg")?.innerHTML ?? "";
    expect(drawing(within(org).getByRole("link", { name: "Guardrails" }))).not.toBe(drawing(within(org).getByRole("link", { name: "Security" })));
    for (const group of within(nav).getAllByRole("group")) {
      const drawings = within(group).getAllByRole("link").map(drawing);
      expect(new Set(drawings).size, group.textContent ?? "").toBe(drawings.length);
    }
  });

  it("shows only the organization pages the person may see and no instance pages to members", async () => {
    signedIn({ session: whoAmI({ user: person({ is_instance_admin: false }), memberships: [membership({ rights: ["org.view"] })] }) });
    on("GET", "me", me());
    await renderApp(PROFILE);
    const nav = await sidebar();
    await within(nav).findByRole("link", { name: "General" });
    expect(links(nav)).toEqual([
      "Profile",
      "Security",
      "Sessions",
      "API keys",
      "Agents",
      "Connections",
      "Memberships",
      "Notifications",
      "Appearance",
      "General",
      "Security",
      "Logging",
      "About",
    ]);
    expect(within(nav).getByRole("link", { name: "Home" })).toHaveAttribute("href", `/orgs/${ORG}`);
  });

  it("ends with About, after the instance's pages, and finds it by name", async () => {
    signedIn();
    on("GET", "me", me());
    on("GET", "instance/updates", updates());
    const { user, router } = await renderApp(PROFILE);
    const nav = await sidebar();
    await within(nav).findByRole("link", { name: "System" });
    expect(links(nav).at(-1)).toBe("About");
    expect(within(nav).getByRole("link", { name: "About" })).toHaveAttribute("href", "/settings/about");
    const search = within(nav).getByRole("searchbox", { name: "Search settings" });
    await user.type(search, "abo");
    expect(links(nav)).toEqual(["About"]);
    await user.type(search, "{Enter}");
    await waitFor(() => expect(router.state.location.pathname).toBe("/settings/about"));
    expect(within(nav).getByRole("link", { name: "About" })).toHaveAttribute("aria-current", "page");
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
    on("GET", "orgs/:org/members", page([member()]));
    const { user } = await renderApp(PROFILE);
    const nav = await sidebar();
    await user.hover(within(nav).getByRole("link", { name: "Members" }));
    await waitFor(() => expect(requests("GET", "orgs/:org/members")).toHaveLength(1));
  });
});
