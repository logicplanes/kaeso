import { describe, expect, it } from "vitest";
import { screen, waitFor, within } from "@testing-library/react";
import type { UserEvent } from "@testing-library/user-event";
import type { InstanceOrgView } from "~/api/generated/types";
import { signedIn, whoAmI } from "~/test/fixtures";
import { instanceOrg, instanceUser } from "~/test/fixtures/instance-account";
import { hoverReason, notifications, paged } from "~/test/fixtures/org";
import { apiError, json, on, requests } from "~/test/network";
import { asPhone } from "~/test/phone";
import { renderApp } from "~/test/render";
import { atFixtureTime } from "~/test/clock";
/** The search field's own clear circle, which shares its name with the empty state's Clear search. */
function fieldClear() {
  const button = screen.getAllByRole("button", { name: "Clear search" }).find((b) => !b.closest("[role=grid], [role=table]"));
  if (!button) throw new Error("the search field has no clear button");
  return button;
}

atFixtureTime();

const PATH = "/settings/instance/orgs";
const NORTHWIND = instanceOrg();
const CONTOSO = instanceOrg({
  id: "org_contoso",
  name: "Contoso",
  state: "scheduled_for_deletion",
  deletion_due_at: "2026-10-22T12:00:00Z",
  members: 12,
  projects: 3,
});
const FABRIKAM = instanceOrg({ id: "org_fabrikam", name: "Fabrikam", state: "scheduled_for_deletion", deletion_due_at: null });
const ORPHAN = instanceOrg({ id: "org_orphan", name: "Orphanage", owners: 0 });

function orgs(list: InstanceOrgView[] = [NORTHWIND, CONTOSO, FABRIKAM, ORPHAN]) {
  on("GET", "instance/orgs", ({ query }: { query: URLSearchParams }) =>
    paged(list.filter((o) => !query.get("search") || o.name.includes(query.get("search") ?? ""))),
  );
}

const orgQueries = () => requests("GET", "instance/orgs").map((r) => Object.fromEntries(r.query));
const table = () => screen.getByRole("grid", { name: "Organizations" });

async function rowMenu(user: UserEvent, name: string) {
  await user.pointer({ keys: "[MouseRight]", target: await within(table()).findByText(name) });
  return screen.findByRole("menu");
}

describe("instance organizations list", () => {
  it("lists every organization with its state, members, projects and creation day", async () => {
    signedIn();
    orgs();
    await renderApp(PATH);
    expect(await screen.findByRole("heading", { name: "Organizations", level: 1 })).toBeInTheDocument();
    expect(await within(table()).findByText("Northwind Labs")).toBeInTheDocument();
    expect(within(table()).getByText(/^Deletion on 22 Oct/)).toBeInTheDocument();
    expect(within(table()).getByText("Scheduled for deletion")).toBeInTheDocument();
    expect(within(table()).getByText("No owner")).toBeInTheDocument();
    expect(within(table()).getByText("Active")).toBeInTheDocument();
    expect(within(table()).getByText("12")).toBeInTheDocument();
    expect(within(table()).getAllByText("15 Oct 2026")).toHaveLength(4);
    expect(orgQueries()[0]).toEqual({ limit: "100" });
  });

  it("on a phone, says an organization in two lines: its name over its projects, or over what its sign-in requires, and what is wrong over its members", async () => {
    asPhone();
    signedIn();
    orgs([{ ...NORTHWIND, avatar_url: "/avatars/northwind.webp" }, CONTOSO, { ...FABRIKAM, require_sso: true }, ORPHAN]);
    await renderApp(PATH);
    const row = async (name: RegExp) => await screen.findByRole("row", { name });
    const [contoso, end] = within(await row(/Contoso/)).getAllByRole("gridcell");
    expect(contoso).toHaveTextContent(/Contoso3 projects$/);
    expect(end).toHaveTextContent(/12 members$/);
    expect(end).toHaveTextContent(/delet/i);
    expect(await row(/Orphanage/)).toHaveTextContent("No owner");
    expect(await row(/Fabrikam/)).toHaveTextContent("Single sign-on");
    // What is as usual isn't said.
    expect(await row(/Northwind Labs/)).not.toHaveTextContent("Active");
  });

  it("keeps the state as narrow as its words, leaving the names room, until an organization is scheduled for deletion", async () => {
    signedIn();
    orgs([NORTHWIND, ORPHAN]);
    await renderApp(PATH);
    const row = (await within(table()).findByText("Northwind Labs")).closest<HTMLElement>("[role=row]");
    expect(row?.style.gridTemplateColumns.split(" ").slice(0, 3)).toEqual(["minmax(192px,", "1fr)", "104px"]);
  });

  it("widens the state for a deletion date, only as far as the date needs", async () => {
    signedIn();
    orgs([NORTHWIND, CONTOSO]);
    await renderApp(PATH);
    const row = (await within(table()).findByText("Contoso")).closest<HTMLElement>("[role=row]");
    expect(row?.style.gridTemplateColumns.split(" ")[2]).toBe("168px");
  });

  it("searches by name through the URL", async () => {
    signedIn();
    orgs();
    const { user } = await renderApp(PATH);
    await within(table()).findByText("Northwind Labs");
    await user.type(screen.getByRole("searchbox", { name: "Search organizations" }), " Nobody {Enter}");
    expect(await screen.findByText("No organizations match these filters")).toBeInTheDocument();
    expect(screen.getByText("Search by another name or show every kind of sign-in.")).toBeInTheDocument();
    expect(new URLSearchParams(window.location.search).get("q")).toBe("Nobody");
    expect(orgQueries().at(-1)).toEqual({ limit: "100", search: "Nobody" });
    await user.click(within(table()).getByRole("button", { name: "Clear filters" }));
    expect(screen.getByRole("searchbox", { name: "Search organizations" })).toHaveValue("");
    await user.type(screen.getByRole("searchbox", { name: "Search organizations" }), "Nobody{Enter}");
    await user.click(fieldClear());
    await waitFor(() => expect(window.location.search).toBe(""));
    expect(await within(table()).findByText("Northwind Labs")).toBeInTheDocument();
    expect(window.location.search).toBe("");
  });

  it("searches when the field loses focus", async () => {
    signedIn();
    orgs();
    const { user } = await renderApp(PATH);
    await within(table()).findByText("Northwind Labs");
    await user.type(screen.getByRole("searchbox", { name: "Search organizations" }), "Contoso");
    await user.tab();
    await waitFor(() => expect(new URLSearchParams(window.location.search).get("q")).toBe("Contoso"));
    await waitFor(() => expect(within(table()).queryByText("Northwind Labs")).not.toBeInTheDocument());
  });

  it("says when there are no organizations", async () => {
    signedIn();
    orgs([]);
    await renderApp(PATH);
    expect(await screen.findByText("No organizations")).toBeInTheDocument();
  });

  it("says what each organization requires at sign-in", async () => {
    signedIn();
    orgs([
      NORTHWIND,
      instanceOrg({ id: "org_a", name: "Both", require_sso: true, require_2fa: true }),
      instanceOrg({ id: "org_b", name: "Sso", require_sso: true }),
      instanceOrg({ id: "org_c", name: "Tfa", require_2fa: true }),
    ]);
    await renderApp(PATH);
    const row = async (name: string) => (await within(table()).findByText(name)).closest('[role="row"]') as HTMLElement;
    expect(await row("Both")).toHaveTextContent("Single sign-on and two-factor");
    expect(await row("Sso")).toHaveTextContent(/Single sign-on(?! and)/);
    expect(await row("Tfa")).toHaveTextContent("Two-factor authentication");
    expect(await row("Northwind Labs")).toHaveTextContent("None");
  });

  it("filters by single sign-on through the URL, keeping the search and the order", async () => {
    signedIn();
    orgs();
    const { user } = await renderApp(`${PATH}?q=North&sort=deletion`);
    await within(table()).findByText("Northwind Labs");
    await user.click(screen.getByRole("combobox", { name: "Single sign-on" }));
    await user.click(await screen.findByRole("option", { name: "With single sign-on" }));
    await waitFor(() => expect(orgQueries().at(-1)).toEqual({ limit: "100", search: "North", sort: "deletion", sso: "true" }));
    expect(Object.fromEntries(new URLSearchParams(window.location.search))).toEqual({ q: "North", sort: "deletion", sso: "with" });
    await user.click(screen.getByRole("combobox", { name: "Single sign-on" }));
    await user.click(await screen.findByRole("option", { name: "Without single sign-on" }));
    await waitFor(() => expect(orgQueries().at(-1)).toEqual({ limit: "100", search: "North", sort: "deletion", sso: "false" }));
    await user.click(screen.getByRole("combobox", { name: "Single sign-on" }));
    await user.click(await screen.findByRole("option", { name: "All sign-in" }));
    await waitFor(() => expect(new URLSearchParams(window.location.search).get("sso")).toBeNull());
    // The unfiltered list is the one the page opened with, so it comes from the cache.
    expect(orgQueries()[0]).toEqual({ limit: "100", search: "North", sort: "deletion" });
  });

  it("sorts by deletion date through the URL", async () => {
    signedIn();
    orgs();
    const { user } = await renderApp(PATH);
    await within(table()).findByText("Northwind Labs");
    await user.click(screen.getByRole("button", { name: "State" }));
    await waitFor(() => expect(new URLSearchParams(window.location.search).get("sort")).toBe("deletion"));
    await waitFor(() => expect(orgQueries().at(-1)).toEqual({ limit: "100", sort: "deletion" }));
    expect(screen.getByRole("button", { name: "State" }).closest('[role="columnheader"]')).toHaveAttribute("aria-sort", "ascending");
    await user.click(screen.getByRole("button", { name: "State" }));
    await waitFor(() => expect(new URLSearchParams(window.location.search).get("sort")).toBeNull());
    expect(screen.getByRole("button", { name: "State" }).closest('[role="columnheader"]')).toHaveAttribute("aria-sort", "none");
  });

  it("keeps the gateway's order, which the other columns can't change", async () => {
    signedIn();
    on("GET", "instance/orgs", ({ query }: { query: URLSearchParams }) =>
      query.get("after") === "cur_2" ? paged([instanceOrg({ id: "org_alpine", name: "Alpine Ski House" })]) : paged([NORTHWIND, CONTOSO], "cur_2"),
    );
    const { user } = await renderApp(PATH);
    await within(table()).findByText("Northwind Labs");
    await user.click(screen.getByRole("button", { name: "Load more" }));
    await within(table()).findByText("Alpine Ski House");

    const rows = within(table()).getAllByRole("row").slice(1);
    ["Northwind Labs", "Contoso", "Alpine Ski House"].forEach((name, i) => expect(rows[i]).toHaveTextContent(name));
    for (const column of within(table())
      .getAllByRole("columnheader")
      .filter((h) => !h.textContent?.startsWith("State"))) {
      expect(column).not.toHaveAttribute("aria-sort");
      expect(within(column).queryByRole("button")).not.toBeInTheDocument();
    }
  });

  it("orders by deletion date with the menu beside the search", async () => {
    signedIn();
    orgs();
    const { user } = await renderApp(PATH);
    await within(table()).findByText("Northwind Labs");
    const order = () => screen.getByRole("combobox", { name: "Order" });
    expect(order()).toHaveTextContent("Newest first");
    await user.click(order());
    await user.click(await screen.findByRole("option", { name: "Deletion due first" }));
    await waitFor(() => expect(new URLSearchParams(window.location.search).get("sort")).toBe("deletion"));
    await user.click(order());
    await user.click(await screen.findByRole("option", { name: "Newest first" }));
    await waitFor(() => expect(new URLSearchParams(window.location.search).get("sort")).toBeNull());
  });

  it("keeps the deletion order from the URL", async () => {
    signedIn();
    orgs();
    await renderApp(`${PATH}?sort=deletion&q=Contoso`);
    expect(await within(table()).findByText("Contoso")).toBeInTheDocument();
    expect(orgQueries()[0]).toEqual({ limit: "100", search: "Contoso", sort: "deletion" });
  });

  it("loads the next page on request", async () => {
    signedIn();
    on("GET", "instance/orgs", ({ query }: { query: URLSearchParams }) => (query.get("after") === "cur_2" ? paged([CONTOSO]) : paged([NORTHWIND], "cur_2")));
    const { user } = await renderApp(PATH);
    await within(table()).findByText("Northwind Labs");
    await user.click(screen.getByRole("button", { name: "Load more" }));
    expect(await within(table()).findByText("Contoso")).toBeInTheDocument();
  });

  it("says when the organizations couldn't load", async () => {
    signedIn();
    on("GET", "instance/orgs", apiError(403, "permission_denied", "Only instance admins can list organizations."));
    const { user } = await renderApp(PATH);
    expect(await screen.findByText("Organizations couldn't load")).toBeInTheDocument();
    expect((await notifications().findAllByText("Only instance admins can list organizations.")).length).toBeGreaterThan(0);
    orgs();
    await user.click(within(table()).getByRole("button", { name: "Try again" }));
    expect(await within(table()).findByText("Northwind Labs")).toBeInTheDocument();
  });

  it("opens an organization from its row", async () => {
    signedIn();
    orgs();
    on("GET", "instance/orgs/:org", NORTHWIND);
    const { user } = await renderApp(PATH);
    await user.click(await within(table()).findByText("Northwind Labs"));
    await waitFor(() => expect(window.location.pathname).toBe("/settings/instance/orgs/org_northwind"));
  });
});

describe("organizations scheduled for deletion", () => {
  it("offers nothing in the menu of an active organization", async () => {
    signedIn();
    orgs();
    const { user } = await renderApp(PATH);
    await user.pointer({ keys: "[MouseRight]", target: await within(table()).findByText("Northwind Labs") });
    expect(screen.queryByRole("menuitem", { name: "Restore organization" })).not.toBeInTheDocument();
  });

  it("restores one from its menu", async () => {
    signedIn();
    orgs();
    on("POST", "instance/orgs/:org/restore", { ...CONTOSO, state: "active", deletion_due_at: null });
    const { user } = await renderApp(PATH);
    const menu = await rowMenu(user, "Contoso");
    await user.click(within(menu).getByRole("menuitem", { name: "Restore organization" }));
    expect(await notifications().findByText("Contoso restored")).toBeInTheDocument();
    expect(requests("POST", "instance/orgs/:org/restore").map((r) => r.params)).toEqual([{ org: "org_contoso" }]);
  });

  it("deletes one now once its name is typed, staying on the list", async () => {
    signedIn();
    orgs();
    on("DELETE", "instance/orgs/:org", () => new Response(null, { status: 202 }));
    const { user } = await renderApp(PATH);
    const menu = await rowMenu(user, "Contoso");
    await user.click(within(menu).getByRole("menuitem", { name: "Delete now" }));
    const dialog = await screen.findByRole("dialog", { name: "Delete organization now?" });
    expect(within(dialog).getByText("Projects, keys, provider keys, settings, usage and logs go for good, at once.")).toBeInTheDocument();
    expect(within(dialog).getByText("22 Oct 2026")).toBeInTheDocument();
    const typed = within(dialog).getByRole("textbox", { name: /^Type .* to confirm$/ });
    await user.type(typed, "Cont");
    await hoverReason(user, within(dialog).getByRole("button", { name: "Delete now" }), "Type Contoso to confirm");
    await user.type(typed, "oso{Enter}");
    expect(await notifications().findByText("Contoso is deleted within minutes")).toBeInTheDocument();
    expect(requests("DELETE", "instance/orgs/:org").map((r) => r.params)).toEqual([{ org: "org_contoso" }]);
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Delete organization now?" })).not.toBeInTheDocument());
    expect(window.location.pathname).toBe(PATH);
  });

  it("says why when deleting now is refused, and keeps the dialog with what was typed", async () => {
    signedIn();
    orgs();
    on("DELETE", "instance/orgs/:org", apiError(409, "conflict", "A deletion is already running."));
    const { user } = await renderApp(PATH);
    const menu = await rowMenu(user, "Fabrikam");
    await user.click(within(menu).getByRole("menuitem", { name: "Delete now" }));
    const dialog = await screen.findByRole("dialog", { name: "Delete organization now?" });
    expect(within(dialog).queryByText("Scheduled for")).not.toBeInTheDocument();
    await user.type(within(dialog).getByRole("textbox", { name: /^Type .* to confirm$/ }), "Fabrikam{Enter}");
    expect((await notifications().findAllByText("A deletion is already running.")).length).toBeGreaterThan(0);
    expect(within(dialog).getByRole("textbox", { name: "Type Fabrikam to confirm" })).toHaveValue("Fabrikam");
    expect(within(dialog).getByRole("button", { name: "Delete now" })).toBeEnabled();
  });

  it("offers only restoring when the install doesn't allow deleting organizations", async () => {
    signedIn({ session: whoAmI({ org_deletion: { allowed: false, grace_days: 7 } }) });
    orgs();
    const { user } = await renderApp(PATH);
    const menu = await rowMenu(user, "Contoso");
    expect(within(menu).getByRole("menuitem", { name: "Restore organization" })).toBeInTheDocument();
    expect(within(menu).queryByRole("menuitem", { name: "Delete now" })).not.toBeInTheDocument();
  });
});

describe("creating an organization", () => {
  const people = [instanceUser(), instanceUser({ id: "usr_linus", name: "Linus Park", email: null })];

  it("creates one with an owner and opens it", async () => {
    signedIn();
    orgs();
    on("GET", "instance/users", paged(people));
    on("POST", "instance/orgs", ({ body }: { body: { name: string } }) => instanceOrg({ id: "org_new", name: body.name }));
    on("GET", "instance/orgs/:org", instanceOrg({ id: "org_new", name: "Initech" }));
    const { user } = await renderApp(PATH);
    await user.click(screen.getByRole("button", { name: "Create organization" }));
    const dialog = await screen.findByRole("dialog", { name: "Create organization" });
    await hoverReason(user, within(dialog).getByRole("button", { name: "Create organization" }), "Give the organization a name");
    await user.type(within(dialog).getByRole("textbox", { name: "Name" }), "  Initech ");
    await user.click(within(dialog).getByRole("combobox", { name: /^Owner/ }));
    expect(await screen.findByRole("option", { name: /Linus Park/ })).toBeInTheDocument();
    await user.click(screen.getByRole("option", { name: /Grace Hopper/ }));
    await user.click(within(dialog).getByRole("button", { name: "Create organization" }));
    expect(await notifications().findByText("Initech created")).toBeInTheDocument();
    expect(requests("POST", "instance/orgs").map((r) => r.body)).toEqual([{ name: "Initech", owner: "usr_grace" }]);
    expect(requests("GET", "instance/users").map((r) => r.query.get("state"))).toContain("active");
    await waitFor(() => expect(window.location.pathname).toBe("/settings/instance/orgs/org_new"));
  });

  it("opens from the URL and creates one without an owner from the keyboard", async () => {
    signedIn();
    orgs();
    on("GET", "instance/users", paged(people));
    on("POST", "instance/orgs", instanceOrg({ id: "org_new", name: "Initech" }));
    on("GET", "instance/orgs/:org", instanceOrg({ id: "org_new", name: "Initech" }));
    const { user, router } = await renderApp(`${PATH}?create=true`);
    await screen.findByRole("dialog", { name: "Create organization" });
    await user.keyboard("{Escape}");
    await waitFor(() => expect(router.state.location.search).toEqual({}));
    await user.keyboard("c");
    const dialog = await screen.findByRole("dialog", { name: "Create organization" });
    await user.keyboard("{Meta>}{Enter}{/Meta}");
    expect(requests("POST", "instance/orgs")).toHaveLength(0);
    await user.type(within(dialog).getByRole("textbox", { name: "Name" }), "Initech");
    await user.keyboard("{Meta>}{Enter}{/Meta}");
    await waitFor(() => expect(requests("POST", "instance/orgs").map((r) => r.body)).toEqual([{ name: "Initech" }]));
  });

  it("keeps the dialog open and shows why when creating is refused", async () => {
    signedIn();
    orgs();
    on("GET", "instance/users", paged([]));
    on("POST", "instance/orgs", json({ error: { type: "conflict", message: "That name is taken.", param: "name", right: null } }, { status: 409 }));
    const { user } = await renderApp(PATH);
    await user.click(screen.getByRole("button", { name: "Create organization" }));
    const dialog = await screen.findByRole("dialog", { name: "Create organization" });
    await user.type(within(dialog).getByRole("textbox", { name: "Name" }), "Northwind Labs");
    await user.click(within(dialog).getByRole("button", { name: "Create organization" }));
    expect((await screen.findAllByText("That name is taken.")).length).toBeGreaterThan(0);
    await user.click(within(dialog).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Create organization" })).not.toBeInTheDocument());
  });

  it("opens from the c shortcut and shows the pictures of organizations and users", async () => {
    signedIn();
    orgs([instanceOrg({ avatar_url: "/avatars/northwind.webp" })]);
    on("GET", "instance/users", paged([instanceUser({ avatar_url: "/avatars/grace.webp" })]));
    const { user } = await renderApp(PATH);
    const name = await within(table()).findByText("Northwind Labs");
    expect(name.parentElement?.querySelector('img[src="/avatars/northwind.webp"]')).not.toBeNull();
    await user.keyboard("c");
    const dialog = await screen.findByRole("dialog", { name: "Create organization" });
    await user.click(within(dialog).getByRole("combobox", { name: /^Owner/ }));
    const option = await screen.findByRole("option", { name: /Grace Hopper/ });
    expect(option.querySelector('img[src="/avatars/grace.webp"]')).not.toBeNull();
  });

  it("closes with Escape and opens again from its one labelled button", async () => {
    signedIn();
    orgs();
    on("GET", "instance/users", paged([]));
    const { user } = await renderApp(`${PATH}?create=true`);
    await screen.findByRole("dialog", { name: "Create organization" });
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Create organization" })).not.toBeInTheDocument());
    const create = screen.getByRole("button", { name: "Create organization" });
    expect(create).toHaveTextContent("Create organization");
    await user.click(create);
    expect(await screen.findByRole("dialog", { name: "Create organization" })).toBeInTheDocument();
    expect(requests("POST", "instance/orgs")).toHaveLength(0);
  });
});
