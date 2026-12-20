import { describe, expect, it } from "vitest";
import { screen, waitFor, within } from "@testing-library/react";
import type { GroupDetail, GroupView } from "~/api/generated/types";
import { ORG, signedIn, withRights } from "~/test/fixtures";
import { OTHER_USER, member, notifications, paged } from "~/test/fixtures/org";
import { noContent, on, requests, type ApiRequest } from "~/test/network";
import { renderApp } from "~/test/render";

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
    on("GET", "orgs/:org/members", paged([member(), member({ user: { id: OTHER_USER, name: "Grace Hopper", email: "grace@example.com" } })]));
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
    expect(confirm).toHaveTextContent("Nobody is in it.");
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

  it("offers no changes to someone who can only see members", async () => {
    withRights(["org.view", "members.view"], { role: "member" });
    on("GET", "orgs/:org/groups", paged(list));
    on("GET", "orgs/:org/groups/:group", detail({ id: "grp_long", name: LONG }));
    await renderApp(`${PATH}&group=grp_long`);
    const sheet = await screen.findByRole("dialog", { name: LONG });
    expect(await within(sheet).findByText("Nobody in it yet")).toBeInTheDocument();
    expect(within(sheet).getByRole("textbox", { name: "Name" })).toBeDisabled();
    expect(within(sheet).queryByRole("button", { name: "Delete group" })).not.toBeInTheDocument();
    expect(within(sheet).queryByRole("combobox", { name: "Add a member" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Create group" })).not.toBeInTheDocument();
  });
});
