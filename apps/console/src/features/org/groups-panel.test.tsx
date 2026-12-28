import { describe, expect, it } from "vitest";
import { screen, waitFor, within } from "@testing-library/react";
import type { GroupDetail, GroupView } from "~/api/generated/types";
import { ADMIN_ORG_RIGHTS, ORG, OTHER_PROJECT, PROJECT, asAdmin, membership, project, signedIn, whoAmI, withRights } from "~/test/fixtures";
import { OTHER_USER, member, notifications, paged } from "~/test/fixtures/org";
import { apiError, noContent, on, requests, type ApiRequest } from "~/test/network";
import { asPhone } from "~/test/phone";
import { renderApp } from "~/test/render";
import { catalogueModel } from "~/test/fixtures/project";

const PATH = `/settings/orgs/${ORG}/members?tab=groups`;
const LONG = "Plattform- und Infrastrukturteam für die Zahlungsabwicklung 平台与基础设施团队";

const view = (over: Partial<GroupView>): GroupView => ({
  id: "grp_platform",
  name: "Platform-Team",
  external_id: null,
  source: "manual",
  members: 0,
  synced_at: null,
  created_at: "2026-12-01T10:00:00Z",
  updated_at: "2026-12-01T10:00:00Z",
  ...over,
});

const detail = (over: Partial<GroupDetail>): GroupDetail => ({
  ...view({}),
  people: [],
  rules: [],
  grants: { role: null, projects: [] },
  ...over,
});

const list = [
  view({ id: "grp_scim", name: "Engineering", external_id: "6f1c2a8e", source: "scim", members: 2, synced_at: "2026-12-18T09:00:00Z" }),
  view({ id: "grp_long", name: LONG, members: 1 }),
  view({ id: "grp_sso", name: "data-team", external_id: "data-team", source: "sso", members: 1, synced_at: "2026-12-17T09:00:00Z" }),
];

describe("organization groups", () => {
  it("lists the groups by name with where they come from, their members and their last sync", async () => {
    signedIn();
    on("GET", "orgs/:org/groups", paged(list));
    await renderApp(PATH);
    const grid = await screen.findByRole("grid", { name: "Groups" });
    await waitFor(() => expect(within(grid).getAllByRole("gridcell")).toHaveLength(3));
    const [data, engineering, long] = within(grid).getAllByRole("gridcell") as [HTMLElement, HTMLElement, HTMLElement];
    expect(data).toHaveTextContent("From sign-ins");
    expect(data).not.toHaveTextContent("data-teamdata-team");
    expect(engineering).toHaveTextContent("6f1c2a8e");
    expect(engineering).toHaveTextContent("From SCIM");
    expect(engineering).toHaveTextContent("2 members");
    expect(engineering).toHaveTextContent("Synced 18 Dec 2026");
    expect(long).toHaveTextContent(LONG);
    expect(long).toHaveTextContent("Made in Kaeso");
    expect(long).toHaveTextContent("1 member");
  });

  it("on a phone, says a group's members beside its last sync", async () => {
    asPhone();
    signedIn();
    on("GET", "orgs/:org/groups", paged(list));
    await renderApp(PATH);
    expect(await screen.findByText(/^2 members\s· Synced 18 Dec 2026$/)).toBeInTheDocument();
  });

  it("shows a group SCIM manages without ways to change it", async () => {
    signedIn();
    on("GET", "orgs/:org/groups", paged(list));
    on(
      "GET",
      "orgs/:org/groups/:group",
      detail({
        ...list[0],
        people: [
          { user: OTHER_USER, name: "Grace Hopper", email: "grace@example.com", avatar_url: null, member: true, added_at: "2026-12-18T09:00:00Z" },
          { user: "usr_gone", name: "Linus Park", email: null, avatar_url: null, member: false, added_at: "2026-12-18T09:00:00Z" },
        ],
        rules: [{ group: "6f1c2a8e", role: "admin", projects: [] }],
      }),
    );
    await renderApp(`${PATH}&group=grp_scim`);
    const sheet = await screen.findByRole("dialog", { name: "Engineering" });
    expect(await within(sheet).findByText("Grace Hopper")).toBeInTheDocument();
    expect(within(sheet).getByText("Not a member")).toBeInTheDocument();
    expect(within(sheet).getByText("From SCIM")).toBeInTheDocument();
    expect(within(sheet).getByText("Organization role: Admin")).toBeInTheDocument();
    expect(within(sheet).queryByRole("button", { name: "Delete group" })).not.toBeInTheDocument();
    expect(within(sheet).queryByRole("combobox", { name: "Add a member" })).not.toBeInTheDocument();
    expect(within(sheet).queryByRole("textbox", { name: "Name" })).not.toBeInTheDocument();
    expect(within(sheet).getByText("Your identity provider manages this group through SCIM; change its name and members there.")).toBeInTheDocument();
  });

  it("makes a group for an identity provider id and opens it", async () => {
    signedIn();
    let groups = [...list];
    on("GET", "orgs/:org/groups", () => paged(groups));
    on("POST", "orgs/:org/groups", () => {
      const made = detail({ id: "grp_new", name: "Payments", external_id: "payments", source: "sso" });
      groups = [...groups, made];
      return made;
    });
    on("GET", "orgs/:org/groups/:group", detail({ id: "grp_new", name: "Payments", external_id: "payments", source: "sso" }));
    const { user } = await renderApp(PATH);
    await screen.findByRole("grid", { name: "Groups" });
    await user.click(screen.getAllByRole("button", { name: "Create group" })[0] as HTMLElement);
    const dialog = await screen.findByRole("dialog", { name: "Create group" });
    await user.type(within(dialog).getByRole("textbox", { name: "Name" }), "Payments");
    await user.click(within(dialog).getByRole("radio", { name: /Sign-ins/ }));
    const submit = within(dialog).getByRole("button", { name: "Create group" });
    expect(submit).toHaveAttribute("aria-disabled", "true");
    await user.type(within(dialog).getByRole("textbox", { name: "Identity provider id" }), "payments");
    await user.click(submit);
    expect(await notifications().findByText("Payments added")).toBeInTheDocument();
    expect(requests("POST", "orgs/:org/groups").map((r) => r.body)).toEqual([{ name: "Payments", external_id: "payments" }]);
    expect(await screen.findByRole("dialog", { name: "Payments" })).toBeInTheDocument();
  });

  it("adds and removes members of a group made in Kaeso, and deletes it", async () => {
    signedIn();
    on("GET", "orgs/:org/groups", paged(list));
    on(
      "GET",
      "orgs/:org/members",
      paged([member(), member({ user: { id: OTHER_USER, name: "Grace Hopper", email: null, avatar_url: "/platform/v1/me/avatars/abc" } })]),
    );
    let people: GroupDetail["people"] = [];
    const current = () => detail({ id: "grp_long", name: LONG, people, members: people.length });
    on("GET", "orgs/:org/groups/:group", current);
    on("PUT", "orgs/:org/groups/:group/members/:user", ({ params }: ApiRequest) => {
      people = [
        { user: params.user ?? "", name: "Grace Hopper", email: "grace@example.com", avatar_url: null, member: true, added_at: "2026-12-19T10:00:00Z" },
      ];
      return current();
    });
    on("DELETE", "orgs/:org/groups/:group/members/:user", () => {
      people = [];
      return current();
    });
    on("DELETE", "orgs/:org/groups/:group", () => noContent());
    const { user } = await renderApp(`${PATH}&group=grp_long`);
    const sheet = await screen.findByRole("dialog", { name: LONG });
    const add = await within(sheet).findByRole("combobox", { name: "Add a member" });
    await user.click(add);
    await user.keyboard("Grace");
    await waitFor(() => expect(document.querySelectorAll('[role="option"]')).toHaveLength(1));
    await user.keyboard("{Enter}");
    await user.click(within(sheet).getByRole("button", { name: "Add" }));
    expect(await within(sheet).findByText("Grace Hopper")).toBeInTheDocument();
    expect(requests("PUT", "orgs/:org/groups/:group/members/:user").map((r) => r.params.user)).toEqual([OTHER_USER]);
    await user.click(within(sheet).getByRole("button", { name: "Remove Grace Hopper from the group" }));
    expect(await within(sheet).findByText("Nobody in it yet")).toBeInTheDocument();
    await user.click(within(sheet).getByRole("button", { name: "Delete group" }));
    const confirm = await screen.findByRole("alertdialog");
    expect(confirm).toHaveTextContent("Nobody is in");
    await user.click(within(confirm).getByRole("button", { name: "Delete group" }));
    expect(await notifications().findByText(`${LONG} deleted`)).toBeInTheDocument();
    expect(requests("DELETE", "orgs/:org/groups/:group").map((r) => r.params.group)).toEqual(["grp_long"]);
  });

  it("renames a group sign-ins name and changes its identity provider id", async () => {
    signedIn();
    on("GET", "orgs/:org/groups", paged(list));
    on("GET", "orgs/:org/groups/:group", detail({ ...list[2] }));
    on("PATCH", "orgs/:org/groups/:group", ({ body }: ApiRequest) => detail({ ...list[2], ...(body as object) }));
    const { user } = await renderApp(`${PATH}&group=grp_sso`);
    const sheet = await screen.findByRole("dialog", { name: "data-team" });
    const name = await within(sheet).findByRole("textbox", { name: "Name" });
    await user.clear(name);
    await user.type(name, "Data");
    await user.click(within(sheet).getByRole("button", { name: "Save" }));
    expect(await notifications().findByText("Group saved")).toBeInTheDocument();
    expect(requests("PATCH", "orgs/:org/groups/:group").map((r) => r.body)).toEqual([{ name: "Data", external_id: "data-team" }]);
    expect(within(sheet).queryByRole("combobox", { name: "Add a member" })).not.toBeInTheDocument();
  });

  it("asks before what a group gives is lost to Escape, and not right after saving it", async () => {
    signedIn();
    on("GET", "orgs/:org/groups", paged(list));
    on("GET", "orgs/:org/groups/:group", detail({ ...list[2] }));
    on("PUT", "orgs/:org/groups/:group/grants", ({ body }: ApiRequest) => ({ ...detail({ ...list[2] }), grants: body }));
    const { user, router } = await renderApp(`${PATH}&group=grp_sso`);
    const sheet = await screen.findByRole("dialog", { name: "data-team" });
    await user.click(await within(sheet).findByRole("combobox", { name: "Organization role" }));
    await user.click(await screen.findByRole("option", { name: /^Admin/ }));
    await user.keyboard("{Escape}");
    const question = await screen.findByRole("alertdialog", { name: "Close without saving?" });
    await user.click(within(question).getByRole("button", { name: "Go back" }));
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
    expect(within(sheet).getByRole("combobox", { name: "Organization role" })).toHaveTextContent("Admin");
    await user.click(within(sheet).getByRole("button", { name: "Save" }));
    expect(await notifications().findByText("What data-team gives is saved")).toBeInTheDocument();
    await user.click(within(sheet).getByRole("button", { name: "Close" }));
    await waitFor(() => expect((router.state.location.search as { group?: string }).group).toBeUndefined());
    expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument();
  });

  it("offers no changes to someone who can only see members", async () => {
    withRights(["org.view", "members.view"], { role: "member" });
    on("GET", "orgs/:org/groups", paged(list));
    on("GET", "orgs/:org/groups/:group", detail({ id: "grp_long", name: LONG }));
    await renderApp(`${PATH}&group=grp_long`);
    const sheet = await screen.findByRole("dialog", { name: LONG });
    expect(await within(sheet).findByText("Nobody in it yet")).toBeInTheDocument();
    expect(within(sheet).getByRole("textbox", { name: "Name" })).toBeDisabled();
    expect(within(sheet).getAllByText(/You need Change member roles/).length).toBeGreaterThan(0);
    expect(within(sheet).queryByRole("button", { name: "Delete group" })).not.toBeInTheDocument();
    expect(within(sheet).queryByRole("combobox", { name: "Add a member" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Create group" })).not.toBeInTheDocument();
  });

  it("finds groups by name or identity provider id, and says when none match", async () => {
    signedIn();
    on("GET", "orgs/:org/groups", paged(list));
    const { user } = await renderApp(PATH);
    const grid = await screen.findByRole("grid", { name: "Groups" });
    await waitFor(() => expect(within(grid).getAllByRole("gridcell")).toHaveLength(3));
    const search = screen.getByRole("searchbox", { name: "Search groups by name or identity provider id" });
    await user.type(search, "6f1c");
    await waitFor(() => expect(within(screen.getByRole("grid", { name: "Groups" })).getAllByRole("gridcell")).toHaveLength(1));
    await user.clear(search);
    await user.type(search, "nothing like it");
    expect(await screen.findByText("No groups match “nothing like it”")).toBeInTheDocument();
    const clear = screen.getAllByRole("button", { name: "Clear search" }).find((b) => b.closest("[role=grid], [role=table]"));
    await user.click(clear as HTMLElement);
    await waitFor(() => expect(within(screen.getByRole("grid", { name: "Groups" })).getAllByRole("gridcell")).toHaveLength(3));
    await user.type(search, "data");
    const own = screen.getAllByRole("button", { name: "Clear search" }).find((b) => !b.closest("[role=grid], [role=table]"));
    await user.click(own as HTMLElement);
    expect(search).toHaveValue("");
  });

  it("opens a group from the list and closes it again", async () => {
    signedIn();
    on("GET", "orgs/:org/groups", paged(list));
    on("GET", "orgs/:org/groups/:group", detail({ ...list[1] }));
    const { user, router } = await renderApp(PATH);
    const grid = await screen.findByRole("grid", { name: "Groups" });
    await waitFor(() => expect(within(grid).getAllByRole("gridcell")).toHaveLength(3));
    await user.click(within(grid).getByText(LONG));
    await waitFor(() => expect(router.state.location.search).toEqual({ tab: "groups", group: "grp_long" }));
    expect(await screen.findByRole("dialog", { name: LONG })).toBeInTheDocument();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(router.state.location.search).toEqual({ tab: "groups" }));
    await user.click(screen.getAllByRole("button", { name: "Create group" })[0] as HTMLElement);
    expect(await screen.findByRole("dialog", { name: "Create group" })).toBeInTheDocument();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Create group" })).not.toBeInTheDocument());
  });

  it("offers to make the first group, and says when the list can't load", async () => {
    signedIn();
    on("GET", "orgs/:org/groups", paged([]));
    const { user } = await renderApp(PATH);
    expect(await screen.findByText("No groups yet")).toBeInTheDocument();
    const create = screen.getAllByRole("button", { name: "Create group" });
    await user.click(create[create.length - 1] as HTMLElement);
    const dialog = await screen.findByRole("dialog", { name: "Create group" });
    on("POST", "orgs/:org/groups", apiError(409, "conflict", "Another group has this name."));
    await user.type(within(dialog).getByRole("textbox", { name: "Name" }), "Platform-Team{Enter}");
    expect(await notifications().findByText("Another group has this name.")).toBeInTheDocument();
  });

  it("says the list couldn't load", async () => {
    signedIn();
    on("GET", "orgs/:org/groups", apiError(500, "internal_error", "Kaeso had a problem."));
    await renderApp(PATH);
    expect(await screen.findByText("The groups couldn't load")).toBeInTheDocument();
  });

  it("says when a group is gone or can't be shown, and closes", async () => {
    signedIn();
    on("GET", "orgs/:org/groups", paged(list));
    on("GET", "orgs/:org/groups/:group", ({ params }: ApiRequest) =>
      params.group === "grp_gone"
        ? apiError(404, "not_found", "No such group, or you cannot see it.")
        : apiError(500, "internal_error", "Kaeso had a problem."),
    );
    const { user, router } = await renderApp(`${PATH}&group=grp_gone`);
    expect(await screen.findByText("This group doesn't exist or was deleted.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Back to groups" }));
    await waitFor(() => expect(router.state.location.search).toEqual({ tab: "groups" }));
    await router.navigate({ to: "/settings/orgs/$org/members", params: { org: ORG }, search: { tab: "groups", group: "grp_broken" } });
    expect(await screen.findByText("This group can't be shown right now.")).toBeInTheDocument();
  });

  it("shows the sign-in rules that name a group, with their projects, and leads to them", async () => {
    signedIn({ projects: [project()] });
    on("GET", "orgs/:org/groups", paged(list));
    on("GET", "orgs/:org/projects", paged([project()]));
    on(
      "GET",
      "orgs/:org/groups/:group",
      detail({
        ...list[2],
        people: [
          { user: OTHER_USER, name: "Grace Hopper", email: null, avatar_url: "/platform/v1/me/avatars/abc", member: true, added_at: "2026-12-18T09:00:00Z" },
        ],
        rules: [
          {
            group: "data-team",
            role: null,
            projects: [
              { project: PROJECT, role: "developer" },
              { project: "proj_gone", role: "role_gone" },
            ],
          },
        ],
      }),
    );
    const { user, router } = await renderApp(`${PATH}&group=grp_sso`);
    const sheet = await screen.findByRole("dialog", { name: "data-team" });
    const rules = await within(sheet).findByRole("grid", { name: "Sign-in rules" });
    expect(within(rules).getByText("No organization role")).toBeInTheDocument();
    expect(await within(sheet).findByText(/as Developer/)).toBeInTheDocument();
    expect(within(sheet).getByText(/proj_gone as role_gone/)).toBeInTheDocument();
    await user.click(within(sheet).getByRole("button", { name: "Edit rules" }));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/settings/orgs/${ORG}/security`));
  });

  it("puts back what was typed, and keeps the group when deleting it fails", async () => {
    signedIn();
    on("GET", "orgs/:org/groups", paged(list));
    on("GET", "orgs/:org/groups/:group", detail({ ...list[2] }));
    on("DELETE", "orgs/:org/groups/:group", apiError(409, "conflict", "Your identity provider manages this group through SCIM; change it there."));
    const { user } = await renderApp(`${PATH}&group=grp_sso`);
    const sheet = await screen.findByRole("dialog", { name: "data-team" });
    const id = await within(sheet).findByRole("textbox", { name: "Identity provider id" });
    await user.type(id, "-2");
    await user.click(within(sheet).getByRole("button", { name: "Cancel" }));
    expect(within(sheet).getByRole("textbox", { name: "Identity provider id" })).toHaveValue("data-team");
    expect(within(sheet).queryByRole("button", { name: "Save" })).not.toBeInTheDocument();
    await user.click(within(sheet).getByRole("button", { name: "Delete group" }));
    const confirm = await screen.findByRole("alertdialog");
    await user.click(within(confirm).getByRole("button", { name: "Delete group" }));
    expect(await notifications().findByText("Your identity provider manages this group through SCIM; change it there.")).toBeInTheDocument();
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
    expect(screen.getByRole("dialog", { name: "data-team" })).toBeInTheDocument();
  });

  it("sets what a group gives: an organization role and a role in projects", async () => {
    signedIn({ projects: [project()] });
    on("GET", "orgs/:org/groups", paged(list));
    on("GET", "orgs/:org/projects", paged([project()]));
    let current = detail({ ...list[0], grants: { role: null, projects: [] } });
    on("GET", "orgs/:org/groups/:group", () => current);
    on("PUT", "orgs/:org/groups/:group/grants", ({ body }: ApiRequest) => {
      current = { ...current, grants: body as GroupDetail["grants"] };
      return current;
    });
    const { user } = await renderApp(`${PATH}&group=grp_scim`);
    const sheet = await screen.findByRole("dialog", { name: "Engineering" });
    await user.click(await within(sheet).findByRole("combobox", { name: "Organization role" }));
    await user.click(await screen.findByRole("option", { name: /^Developer/ }));
    await user.click(within(sheet).getByRole("button", { name: "Add a project" }));
    await user.click(within(sheet).getByRole("combobox", { name: "Role in project 1" }));
    await user.click(await screen.findByRole("option", { name: /^Viewer/ }));
    await user.click(within(sheet).getByRole("button", { name: "Save" }));
    expect(await notifications().findByText("What Engineering gives is saved")).toBeInTheDocument();
    expect(requests("PUT", "orgs/:org/groups/:group/grants").map((r) => r.body)).toEqual([
      { role: "developer", projects: [{ project: PROJECT, role: "viewer" }] },
    ]);
    await user.click(within(sheet).getByRole("button", { name: "Remove Checkout assistant" }));
    expect(within(sheet).getByRole("button", { name: "Save" })).toBeInTheDocument();
    await user.click(within(sheet).getByRole("button", { name: "Cancel" }));
    expect(within(sheet).getByRole("combobox", { name: "Role in project 1" })).toBeInTheDocument();
  });

  it("says why an admin can't let a group give a role with rights they don't hold, and keeps one it gives already", async () => {
    asAdmin();
    on("GET", "orgs/:org/groups", paged(list));
    on("GET", "orgs/:org/projects", paged([project()]));
    on("GET", "orgs/:org/groups/:group", detail({ ...list[0], grants: { role: "billing", projects: [{ project: PROJECT, role: "admin" }] } }));
    const { user } = await renderApp(`${PATH}&group=grp_scim`);
    const sheet = await screen.findByRole("dialog", { name: "Engineering" });
    const role = await within(sheet).findByRole("combobox", { name: "Organization role" });
    await waitFor(() => expect(role).toHaveTextContent("Billing"));
    await user.click(role);
    const billing = await screen.findByRole("option", { name: /^Billing/ });
    expect(billing).toHaveAttribute("aria-disabled", "true");
    expect(billing).toHaveTextContent("You can't give it: you don't hold Manage billing");
    expect(screen.getByRole("option", { name: /^Developer/ })).not.toHaveAttribute("aria-disabled", "true");
  });

  it("offers the project roles whose rights somebody holds in every project, as the gateway checks them", async () => {
    const admin = { id: "admin", kind: "builtin" as const, name: "Admin" };
    signedIn({ session: whoAmI({ memberships: [membership({ rights: ADMIN_ORG_RIGHTS, project_rights: ["project.view"], role: admin, preset: "admin" })] }) });
    on("GET", "orgs/:org/groups", paged(list));
    on("GET", "orgs/:org/projects", paged([project()]));
    on("GET", "orgs/:org/groups/:group", detail({ ...list[0], grants: { role: null, projects: [{ project: PROJECT, role: "admin" }] } }));
    const { user } = await renderApp(`${PATH}&group=grp_scim`);
    const sheet = await screen.findByRole("dialog", { name: "Engineering" });
    const role = await within(sheet).findByRole("combobox", { name: "Role in project 1" });
    await user.click(role);
    expect(await screen.findByRole("option", { name: /^Developer/ })).toHaveTextContent("You can't give it: you don't hold");
    expect(role).toHaveTextContent("Admin");
  });

  it("limits a project's models for the group, keeping a model the catalogue no longer has by its id", async () => {
    signedIn({ projects: [project()] });
    on("GET", "orgs/:org/groups", paged(list));
    on("GET", "orgs/:org/projects", paged([project()]));
    on("GET", "orgs/:org/projects/:project/models", paged([catalogueModel()]));
    let current = detail({ ...list[0], grants: { role: null, projects: [{ project: PROJECT, role: "developer", models: ["cm_gone"] }] } });
    on("GET", "orgs/:org/groups/:group", () => current);
    on("PUT", "orgs/:org/groups/:group/grants", ({ body }: ApiRequest) => {
      current = { ...current, grants: body as GroupDetail["grants"] };
      return current;
    });
    const { user } = await renderApp(`${PATH}&group=grp_scim`);
    const sheet = await screen.findByRole("dialog", { name: "Engineering" });
    expect(await within(sheet).findByText(/their lists add up/)).toBeInTheDocument();
    await user.click(within(sheet).getByRole("button", { description: "Models in project 1" }));
    await user.click(await screen.findByRole("option", { name: /cm_gone/ }));
    await user.click(await screen.findByRole("option", { name: /claude-sonnet-4-5|Sonnet/ }));
    await user.keyboard("{Escape}");
    await user.click(within(sheet).getByRole("button", { name: "Save" }));
    expect(await notifications().findByText("What Engineering gives is saved")).toBeInTheDocument();
    expect(requests("PUT", "orgs/:org/groups/:group/grants").map((r) => r.body)).toEqual([
      { role: null, projects: [{ project: PROJECT, role: "developer", models: ["cm_sonnet"] }] },
    ]);
    await user.click(within(sheet).getByRole("button", { description: "Models in project 1" }));
    await user.click(await screen.findByRole("option", { name: /claude-sonnet-4-5|Sonnet/ }));
    await user.keyboard("{Escape}");
    await user.click(within(sheet).getByRole("button", { name: "Save" }));
    await waitFor(() =>
      expect(requests("PUT", "orgs/:org/groups/:group/grants").at(-1)?.body).toEqual({
        role: null,
        projects: [{ project: PROJECT, role: "developer", models: null }],
      }),
    );
  });

  it("says when a project's list lost every model it named", async () => {
    signedIn({ projects: [project()] });
    on("GET", "orgs/:org/groups", paged(list));
    on("GET", "orgs/:org/projects", paged([project()]));
    on("GET", "orgs/:org/projects/:project/models", paged([catalogueModel()]));
    on("GET", "orgs/:org/groups/:group", detail({ ...list[0], grants: { role: null, projects: [{ project: PROJECT, role: "developer", models: [] }] } }));
    const { user } = await renderApp(`${PATH}&group=grp_scim`);
    const sheet = await screen.findByRole("dialog", { name: "Engineering" });
    expect(await within(sheet).findByText("No model: the models it listed left the catalogue. Choose some here.")).toBeInTheDocument();
    const picker = within(sheet).getByRole("button", { description: "Models in project 1" });
    expect(picker).toHaveTextContent("No model");
    await user.click(picker);
    const every = await screen.findByRole("option", { name: "Every model in the catalogue" });
    expect(every).toHaveAttribute("aria-selected", "false");
    await user.click(every);
    expect(picker).toHaveTextContent("Every model in the catalogue");
  });

  it("moves a project's grant to another project and takes the organization role away", async () => {
    const third = project({ id: "proj_search", name: "Search" });
    const projects = [project(), project({ id: OTHER_PROJECT, name: "Support desk" }), third];
    signedIn({ projects });
    on("GET", "orgs/:org/groups", paged(list));
    on("GET", "orgs/:org/projects", paged(projects));
    on("GET", "orgs/:org/groups/:group", detail({ ...list[0], grants: { role: "developer", projects: [{ project: PROJECT, role: "viewer" }] } }));
    on("PUT", "orgs/:org/groups/:group/grants", ({ body }: ApiRequest) => detail({ ...list[0], grants: body as GroupDetail["grants"] }));
    const { user } = await renderApp(`${PATH}&group=grp_scim`);
    const sheet = await screen.findByRole("dialog", { name: "Engineering" });
    await user.click(await within(sheet).findByRole("combobox", { name: "Organization role" }));
    await user.click(await screen.findByRole("option", { name: "No organization role" }));
    await user.click(within(sheet).getByRole("button", { name: "Add a project" }));
    await user.click(within(sheet).getByRole("combobox", { name: "Project 1" }));
    await user.click(await screen.findByRole("option", { name: "Search" }));
    await user.click(within(sheet).getByRole("button", { name: "Save" }));
    expect(await notifications().findByText("What Engineering gives is saved")).toBeInTheDocument();
    expect(requests("PUT", "orgs/:org/groups/:group/grants").map((r) => r.body)).toEqual([
      {
        role: null,
        projects: [
          { project: "proj_search", role: "viewer", models: null },
          { project: OTHER_PROJECT, role: "developer" },
        ],
      },
    ]);
  });

  it("reads a group that gives nothing yet, and offers no project once it gives a role in every one", async () => {
    signedIn({ projects: [project()] });
    on("GET", "orgs/:org/groups", paged(list));
    on("GET", "orgs/:org/projects", paged([project()]));
    on("GET", "orgs/:org/groups/:group", detail({ ...list[0], grants: {} }));
    const { user } = await renderApp(`${PATH}&group=grp_scim`);
    const sheet = await screen.findByRole("dialog", { name: "Engineering" });
    expect(await within(sheet).findByRole("combobox", { name: "Organization role" })).toHaveTextContent("No organization role");
    expect(within(sheet).queryByRole("button", { name: "Save" })).not.toBeInTheDocument();
    await user.click(within(sheet).getByRole("button", { name: "Add a project" }));
    const add = within(sheet).getByRole("button", { name: "Add a project" });
    expect(add).toHaveAttribute("aria-disabled", "true");
    await user.click(add);
    expect(within(sheet).queryByRole("combobox", { name: "Project 2" })).not.toBeInTheDocument();
    await user.click(within(sheet).getByRole("button", { name: "Cancel" }));
    expect(within(sheet).queryByRole("combobox", { name: "Project 1" })).not.toBeInTheDocument();
  });

  it("removes one person from a group and keeps the others", async () => {
    signedIn();
    on("GET", "orgs/:org/groups", paged(list));
    on("GET", "orgs/:org/members", paged([member()]));
    const person = (user: string, name: string) => ({ user, name, email: null, avatar_url: null, member: true, added_at: "2026-12-19T10:00:00Z" });
    let people: GroupDetail["people"] = [person(OTHER_USER, "Grace Hopper"), person("usr_mei", "Mei Chen")];
    const current = () => detail({ id: "grp_long", name: LONG, people, members: people.length });
    on("GET", "orgs/:org/groups/:group", current);
    let answer = () => {};
    on(
      "DELETE",
      "orgs/:org/groups/:group/members/:user",
      ({ params }: ApiRequest) =>
        new Promise((resolve) => {
          answer = () => {
            people = people.filter((p) => p.user !== params.user);
            resolve(current());
          };
        }),
    );
    const { user } = await renderApp(`${PATH}&group=grp_long`);
    const sheet = await screen.findByRole("dialog", { name: LONG });
    await user.click(await within(sheet).findByRole("button", { name: "Remove Grace Hopper from the group" }));
    await waitFor(() => expect(within(sheet).getByRole("button", { name: "Remove Grace Hopper from the group" })).toHaveAttribute("aria-busy", "true"));
    expect(within(sheet).getByRole("button", { name: "Remove Mei Chen from the group" })).not.toHaveAttribute("aria-busy", "true");
    answer();
    await waitFor(() => expect(within(sheet).queryByText("Grace Hopper")).not.toBeInTheDocument());
    expect(within(sheet).getByText("Mei Chen")).toBeInTheDocument();
    expect(requests("DELETE", "orgs/:org/groups/:group/members/:user").map((r) => r.params.user)).toEqual([OTHER_USER]);
  });

  it("renames a group made in Kaeso by its name alone", async () => {
    signedIn();
    on("GET", "orgs/:org/groups", paged(list));
    on("GET", "orgs/:org/groups/:group", detail({ ...list[1] }));
    on("PATCH", "orgs/:org/groups/:group", ({ body }: ApiRequest) => detail({ ...list[1], ...(body as object) }));
    const { user } = await renderApp(`${PATH}&group=grp_long`);
    const sheet = await screen.findByRole("dialog", { name: LONG });
    const name = await within(sheet).findByRole("textbox", { name: "Name" });
    await user.clear(name);
    await user.type(name, "Platform");
    await user.click(within(sheet).getByRole("button", { name: "Save" }));
    expect(await notifications().findByText("Group saved")).toBeInTheDocument();
    expect(requests("PATCH", "orgs/:org/groups/:group").map((r) => r.body)).toEqual([{ name: "Platform" }]);
  });

  it("puts back an empty identity provider id", async () => {
    signedIn();
    on("GET", "orgs/:org/groups", paged(list));
    on("GET", "orgs/:org/groups/:group", detail({ ...list[2], external_id: null }));
    const { user } = await renderApp(`${PATH}&group=grp_sso`);
    const sheet = await screen.findByRole("dialog", { name: "data-team" });
    await user.type(await within(sheet).findByRole("textbox", { name: "Identity provider id" }), "data");
    expect(within(sheet).getByRole("button", { name: "Save" })).toBeInTheDocument();
    await user.click(within(sheet).getByRole("button", { name: "Cancel" }));
    expect(within(sheet).getByRole("textbox", { name: "Identity provider id" })).toHaveValue("");
  });

  it("shows what a group gives, locked, to someone who can't change it", async () => {
    withRights(["org.view", "members.view"], { role: "member" });
    on("GET", "orgs/:org/groups", paged(list));
    on("GET", "orgs/:org/projects", paged([project()]));
    on("GET", "orgs/:org/groups/:group", detail({ ...list[0], grants: { role: "admin", projects: [{ project: PROJECT, role: "developer" }] } }));
    await renderApp(`${PATH}&group=grp_scim`);
    const sheet = await screen.findByRole("dialog", { name: "Engineering" });
    expect(await within(sheet).findByRole("combobox", { name: "Organization role" })).toBeDisabled();
    expect(within(sheet).queryByRole("button", { name: "Add a project" })).not.toBeInTheDocument();
    expect(within(sheet).getAllByText(/You need Change member roles/).length).toBeGreaterThan(0);
  });
});
