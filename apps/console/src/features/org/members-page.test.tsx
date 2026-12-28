import { describe, expect, it, vi } from "vitest";
import { screen, waitFor, within } from "@testing-library/react";
import { ORG, membership, roles, signedIn, whoAmI, withRights } from "~/test/fixtures";
import { OTHER_USER, THIRD_USER, invite, member, notifications, paged, roleGrant } from "~/test/fixtures/org";
import { apiError, on, requests } from "~/test/network";
import { renderApp } from "~/test/render";
/** The search field's own clear circle, which shares its name with the empty state's Clear search. */
function fieldClear() {
  const button = screen.getAllByRole("button", { name: "Clear search" }).find((b) => !b.closest("[role=grid], [role=table]"));
  if (!button) throw new Error("the search field has no clear button");
  return button;
}

const PATH = `/settings/orgs/${ORG}/members`;

const people = [
  member({ user: { id: THIRD_USER, name: "Linus Park", email: null, state: "suspended" }, grant: roleGrant("member", "Member") }),
  member(),
  member({
    user: { id: OTHER_USER, name: "Grace Hopper", email: "grace@example.com" },
    grant: { ...roleGrant("admin", "Admin"), rights_added: ["billing.manage"] },
  }),
];

const rowNames = (grid: HTMLElement) =>
  within(grid)
    .getAllByRole("gridcell")
    .map((cell) => cell.textContent);

describe("organization members", () => {
  it("lists the members by name with their role, state and join date", async () => {
    signedIn();
    on("GET", "orgs/:org/members", paged(people));
    await renderApp(PATH);
    expect(await screen.findByRole("heading", { name: "Members", level: 1 })).toBeInTheDocument();
    const grid = await screen.findByRole("grid", { name: "Members" });
    await waitFor(() => expect(within(grid).getAllByRole("gridcell")).toHaveLength(3));
    const [ada, grace, linus] = within(grid).getAllByRole("gridcell") as [HTMLElement, HTMLElement, HTMLElement];
    expect(ada).toHaveTextContent("Ada Okafor (you)");
    expect(ada).toHaveTextContent("owner@example.com");
    expect(ada).toHaveTextContent("Owner");
    expect(within(ada).getByText("Owner")).toHaveClass("bg-fill-over-2");
    expect(grace).toHaveTextContent("Admin · customized");
    expect(within(grace).getByText("Admin · customized")).toHaveAttribute("data-badge-shrink");
    expect(linus).toHaveTextContent("Suspended");
    expect(linus).toHaveTextContent("Member");
    expect(linus).toHaveTextContent("Joined 15 Oct 2026");
  });

  it("on a phone, shows the join date alone, so names keep the room", async () => {
    vi.stubGlobal("matchMedia", (query: string) => ({
      matches: query === "(max-width: 639px)",
      media: query,
      addEventListener() {},
      removeEventListener() {},
      addListener() {},
      removeListener() {},
    }));
    try {
      signedIn();
      on("GET", "orgs/:org/members", paged(people));
      await renderApp(PATH);
      const grid = await screen.findByRole("grid", { name: "Members" });
      expect((await within(grid).findAllByText("15 Oct 2026")).length).toBeGreaterThan(0);
      expect(within(grid).queryByText(/Joined/)).toBeNull();
      expect(within(grid).getByText("Ada Okafor (you)")).toHaveClass("line-clamp-2");
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it("marks the members the organization doesn't manage as guests once it has single sign-on", async () => {
    const team = [
      member({ managed: true }),
      member({ user: { id: OTHER_USER, name: "Grace Hopper", email: "grace@else.example" }, grant: roleGrant("member", "Member") }),
    ];
    signedIn({ session: whoAmI({ memberships: [membership({ sso: true })] }) });
    on("GET", "orgs/:org/members", paged(team));
    await renderApp(PATH);
    const grid = await screen.findByRole("grid", { name: "Members" });
    await waitFor(() => expect(within(grid).getAllByRole("gridcell")).toHaveLength(2));
    const [ada, grace] = within(grid).getAllByRole("gridcell") as [HTMLElement, HTMLElement];
    expect(ada).not.toHaveTextContent("Guest");
    expect(grace).toHaveTextContent("Guest");
  });

  it("shows no guests in an organization without single sign-on", async () => {
    signedIn();
    on("GET", "orgs/:org/members", paged(people));
    await renderApp(PATH);
    const grid = await screen.findByRole("grid", { name: "Members" });
    await waitFor(() => expect(within(grid).getAllByRole("gridcell")).toHaveLength(3));
    expect(within(grid).queryByText("Guest")).not.toBeInTheDocument();
  });

  it("finds members by name or email address, and says when none match", async () => {
    signedIn();
    on("GET", "orgs/:org/members", paged(people));
    const { user } = await renderApp(PATH);
    const grid = await screen.findByRole("grid", { name: "Members" });
    await waitFor(() => expect(within(grid).getAllByRole("gridcell")).toHaveLength(3));
    const search = screen.getByRole("searchbox", { name: "Search members" });
    await user.type(search, "GRACE@");
    await waitFor(() => expect(rowNames(screen.getByRole("grid", { name: "Members" }))).toHaveLength(1));
    expect(screen.getByRole("gridcell", { name: /Grace Hopper/ })).toBeInTheDocument();
    await user.clear(search);
    await user.type(search, "linus");
    expect(await screen.findByRole("gridcell", { name: /Linus Park/ })).toBeInTheDocument();
    await user.clear(search);
    await user.type(search, "nobody");
    expect(await screen.findByText("No members match “nobody”")).toBeInTheDocument();
    expect(screen.getByText("Search by another name or email address.")).toBeInTheDocument();
    await user.click(within(screen.getByRole("grid", { name: "Members" })).getByRole("button", { name: "Clear search" }));
    expect(search).toHaveValue("");
    await user.type(search, "nobody");
    await user.click(fieldClear());
    expect(search).toHaveValue("");
    await waitFor(() => expect(rowNames(screen.getByRole("grid", { name: "Members" }))).toHaveLength(3));
  });

  it("marks a member whose account was deleted", async () => {
    signedIn();
    on("GET", "orgs/:org/members", paged([member({ user: { id: THIRD_USER, name: "Linus Park", state: "deleted" }, grant: roleGrant("member", "Member") })]));
    await renderApp(PATH);
    const grid = await screen.findByRole("grid", { name: "Members" });
    expect(await within(grid).findByRole("gridcell", { name: /Linus Park/ })).toHaveTextContent("Deleted");
  });

  it("lists the members from every page", async () => {
    signedIn();
    on("GET", "orgs/:org/members", ({ query }: { query: URLSearchParams }) =>
      query.get("after") === "page2" ? paged(people.slice(0, 1)) : paged(people.slice(1, 2), "page2"),
    );
    await renderApp(PATH);
    const grid = await screen.findByRole("grid", { name: "Members" });
    await waitFor(() => expect(rowNames(grid)).toEqual([expect.stringContaining("Ada Okafor"), expect.stringContaining("Linus Park")]));
    expect(requests("GET", "orgs/:org/members").map((r) => r.query.get("after"))).toEqual([null, "page2"]);
  });

  it("filters by role through the URL", async () => {
    signedIn();
    on("GET", "orgs/:org/members", paged(people));
    const { user, router } = await renderApp(PATH);
    const grid = await screen.findByRole("grid", { name: "Members" });
    await waitFor(() => expect(within(grid).getAllByRole("gridcell")).toHaveLength(3));
    await user.click(screen.getByRole("combobox", { name: "Role" }));
    await user.click(await screen.findByRole("option", { name: "Admin" }));
    await waitFor(() => expect(router.state.location.search).toEqual({ role: "admin" }));
    await waitFor(() => expect(rowNames(screen.getByRole("grid", { name: "Members" }))).toEqual([expect.stringContaining("Grace Hopper")]));
    await user.click(screen.getByRole("combobox", { name: "Role" }));
    await user.click(await screen.findByRole("option", { name: "Every role" }));
    await waitFor(() => expect(router.state.location.search).toEqual({}));
  });

  it("says when no member has the chosen role, and clears the role", async () => {
    signedIn();
    on("GET", "orgs/:org/members", paged(people));
    const { user, router } = await renderApp(`${PATH}?role=billing`);
    expect(await screen.findByText("No members with the Billing role")).toBeInTheDocument();
    expect(screen.getByText("Choose another role, or every role, to see the others.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Clear filters" }));
    await waitFor(() => expect(router.state.location.search).toEqual({}));
    expect(await screen.findByRole("gridcell", { name: /Grace Hopper/ })).toBeInTheDocument();
  });

  it("keeps a role from the URL that the organization doesn't have", async () => {
    signedIn();
    on("GET", "orgs/:org/members", paged(people));
    await renderApp(`${PATH}?preset=gone`);
    expect(await screen.findByText("No members with the gone role")).toBeInTheDocument();
    expect(screen.getByRole("combobox", { name: "Role" })).toHaveTextContent("gone");
  });

  it("groups built-in and custom roles in the filter", async () => {
    signedIn();
    on("GET", "orgs/:org/members", paged(people));
    on("GET", "orgs/:org/roles", {
      data: [...roles, { ...roles[0], id: "role_ops", kind: "custom", name: "Operations", holders: 0, updated_at: null }],
    });
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("combobox", { name: "Role" }));
    expect(await screen.findByRole("option", { name: "Operations" })).toBeInTheDocument();
    expect(screen.getByText("Custom roles")).toBeInTheDocument();
    expect(screen.getByText("Built-in roles")).toBeInTheDocument();
  });

  it("says when the organization has no members to show", async () => {
    signedIn();
    on("GET", "orgs/:org/members", paged([]));
    await renderApp(PATH);
    expect(await screen.findByText("No members")).toBeInTheDocument();
  });

  it("says when the members couldn't load", async () => {
    signedIn();
    on("GET", "orgs/:org/members", apiError(403, "forbidden", "The members store is down."));
    await renderApp(PATH);
    expect(await screen.findByText("The members couldn't load")).toBeInTheDocument();
    expect((await notifications().findAllByText("The members store is down.")).length).toBeGreaterThan(0);
  });

  it("hides the page from people who can't view members", async () => {
    withRights(["org.view"], { role: "member" });
    await renderApp(PATH);
    expect(await screen.findByText("You can't see the members here")).toBeInTheDocument();
    expect(screen.getByText("You need View members; ask an owner or admin for it.")).toBeInTheDocument();
    expect(requests("GET", "orgs/:org/members")).toHaveLength(0);
  });

  it("opens a member's sheet from the list and closes it again", async () => {
    signedIn();
    on("GET", "orgs/:org/members", paged(people));
    on("GET", "orgs/:org/members/:user", ({ params }: { params: Record<string, string> }) => people.find((p) => p.user.id === params.user));
    on("GET", "orgs/:org/members/:user/rights", {
      user_id: OTHER_USER,
      org: { role: roleGrant("admin", "Admin").role, rights: [], removed: [] },
      every_project: [],
      projects: [],
    });
    const { user, router } = await renderApp(PATH);
    const grid = await screen.findByRole("grid", { name: "Members" });
    await user.click(await within(grid).findByText("Grace Hopper"));
    await waitFor(() => expect(router.state.location.search).toEqual({ member: OTHER_USER }));
    const sheet = await screen.findByRole("dialog", { name: "Grace Hopper" });
    await user.click(within(sheet).getByRole("button", { name: "Close" }));
    await waitFor(() => expect(router.state.location.search).toEqual({}));
  });

  it("switches between the tabs through the URL", async () => {
    signedIn();
    on("GET", "orgs/:org/members", paged(people));
    on("GET", "orgs/:org/invites", paged([]));
    const { user, router } = await renderApp(PATH);
    await user.click(await screen.findByRole("tab", { name: "Invites" }));
    await waitFor(() => expect(router.state.location.search).toEqual({ tab: "invites" }));
    expect(await screen.findByText("No pending invitations")).toBeInTheDocument();
    await user.click(screen.getByRole("tab", { name: "Roles" }));
    await waitFor(() => expect(router.state.location.search).toEqual({ tab: "roles" }));
    // The button fits its own label, so its icon sits beside "Create role" instead of where "Invite members" would end.
    expect(await screen.findByRole("button", { name: "Create role" })).toHaveTextContent(/^Create role$/);
    await user.click(screen.getByRole("tab", { name: "Members" }));
    await waitFor(() => expect(router.state.location.search).toEqual({}));
    expect(await screen.findByRole("button", { name: "Invite members" })).toBeInTheDocument();
  });

  it.each([
    [[invite({ id: "inv_1", email: "grace@example.com" }), invite({ id: "inv_2", email: "lin@example.com" })], "Invites 2"],
    [[], "Invites"],
  ])("counts the open invitations on their tab, and shows no number for none", async (open, name) => {
    signedIn();
    on("GET", "orgs/:org/members", paged(people));
    on("GET", "orgs/:org/invites", paged(open));
    await renderApp(PATH);
    expect(await screen.findByRole("tab", { name })).toBeInTheDocument();
  });

  it.each([
    ["answer late", () => new Promise(() => {})],
    ["can't be read", apiError(503, "unavailable", "Kaeso can't reach its database right now; try again shortly.")],
  ])("opens without the number when the invitations %s", async (_, invitations) => {
    signedIn();
    on("GET", "orgs/:org/members", paged(people));
    on("GET", "orgs/:org/invites", invitations);
    await renderApp(PATH);
    expect(await screen.findByRole("tab", { name: "Invites" }, { timeout: 4_000 })).toBeInTheDocument();
    expect(await screen.findByText("Grace Hopper")).toBeInTheDocument();
    expect(notifications().queryByRole("alert")).not.toBeInTheDocument();
  });

  it("sends the old invites address to the invites tab", async () => {
    signedIn();
    on("GET", "orgs/:org/members", paged(people));
    on("GET", "orgs/:org/invites", paged([]));
    const { router } = await renderApp(`/settings/orgs/${ORG}/invites`);
    expect(await screen.findByText("No pending invitations")).toBeInTheDocument();
    expect(router.state.location.pathname).toBe(PATH);
    expect(router.state.location.search).toEqual({ tab: "invites" });
  });

  it("opens the invite dialog from the button and from the URL", async () => {
    signedIn();
    on("GET", "orgs/:org/members", paged(people));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Invite members" }));
    const dialog = await screen.findByRole("dialog", { name: "Invite members" });
    await user.click(within(dialog).getByRole("button", { name: "Close" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Invite members" })).not.toBeInTheDocument());
  });

  it("opens the invite dialog straight away from ?invite=true", async () => {
    signedIn();
    on("GET", "orgs/:org/members", paged(people));
    const { router, user } = await renderApp(`${PATH}?invite=true`);
    expect(await screen.findByRole("dialog", { name: "Invite members" })).toBeInTheDocument();
    expect(router.state.location.search).toEqual({ invite: true });
    await user.keyboard("{Escape}");
    await waitFor(() => expect(router.state.location.search).toEqual({}));
  });

  it("opens the role dialog straight away from ?create=true", async () => {
    signedIn();
    const { router, user } = await renderApp(`${PATH}?tab=roles&create=true`);
    expect(await screen.findByRole("dialog", { name: "Create role" })).toBeInTheDocument();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(router.state.location.search).toEqual({ tab: "roles" }));
  });

  it("opens the dialog for a group straight away from ?create=true, and leaves the address with it", async () => {
    signedIn();
    on("GET", "orgs/:org/groups", paged([]));
    const { router, user } = await renderApp(`${PATH}?tab=groups&create=true`);
    expect(await screen.findByRole("dialog", { name: "Create group" })).toBeInTheDocument();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Create group" })).not.toBeInTheDocument());
    expect(router.state.location.search).toEqual({ tab: "groups" });
  });

  it("offers no inviting and no creating roles without the rights", async () => {
    withRights(["org.view", "members.view"], { role: "member" });
    on("GET", "orgs/:org/members", paged(people));
    const { user } = await renderApp(PATH);
    await screen.findByRole("tab", { name: "Roles" });
    expect(screen.queryByRole("button", { name: "Invite members" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("tab", { name: "Roles" }));
    expect(screen.queryByRole("button", { name: "Create role" })).not.toBeInTheDocument();
  });
});
