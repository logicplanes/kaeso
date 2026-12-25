import { afterEach, describe, expect, it } from "vitest";
import { screen, within } from "@testing-library/react";
import type { MemberUser, RoleView } from "~/api/generated/types";
import { api } from "~/api/client";
import { isApiError } from "~/api/errors";
import { ORG, PROJECT, roles, signedIn, whoAmI } from "~/test/fixtures";
import { OTHER_USER, member, memberRights, membersData, roleGrant } from "~/test/fixtures/org";
import { on, requests } from "~/test/network";
import { renderApp } from "~/test/render";
import { forgetUserData } from "./user-data";
import { projectRightsAs, projectsAs, sessionAs, setViewAs, viewAsMember, viewAsRole, viewingAs } from "./view-as";

afterEach(() => setViewAs(null));

const held = (right: string) => ({ right, sources: [{ kind: "role" as const }] });

const grace = member({ user: { id: OTHER_USER, name: "Grace Hopper", email: "grace@example.com" }, grant: roleGrant("member", "Member") });
const graceRights = memberRights({
  user_id: OTHER_USER,
  org: { role: { id: "member", kind: "builtin", name: "Member" }, rights: [held("org.view")], removed: [] },
  every_project: [held("usage.view")],
  projects: [
    {
      project: { id: PROJECT, name: "Checkout assistant", avatar_url: null },
      role: { id: "viewer", kind: "builtin", name: "Viewer" },
      rights: [held("project.view"), held("logs.view")],
      removed: [],
    },
  ],
});

const auditor: RoleView = {
  ...(roles[0] as RoleView),
  id: "role_audit",
  kind: "custom",
  name: "Auditor",
  description: "",
  holders: 0,
  rights: ["org.view", "audit.view"],
  project_rights: ["project.view"],
  updated_at: null,
};

describe("the rights a preview stands for", () => {
  it("gives a member their own organization and project rights", () => {
    const view = viewAsMember(ORG, grace.user, graceRights);
    const session = sessionAs(whoAmI(), view);
    expect(session.user).toMatchObject({ id: OTHER_USER, name: "Grace Hopper", email: "grace@example.com" });
    expect(session.can_administer_instance).toBe(false);
    expect(session.can_create_orgs).toBe(false);
    // Whoever previews may be one; the person the console is seen as isn't shown the instance for that.
    expect(session.user.is_instance_admin).toBe(false);
    expect(session.memberships).toHaveLength(1);
    expect(session.memberships[0]).toMatchObject({ org_id: ORG, rights: ["org.view"], project_rights: ["usage.view"], can_mint_platform_keys: false });
    expect(projectRightsAs(ORG, PROJECT, view)).toEqual({ rights: new Set(["usage.view", "project.view", "logs.view"]), member: true });
    expect(projectRightsAs(ORG, "proj_other", view)).toEqual({ rights: new Set(["usage.view"]), member: false });
    expect(projectsAs(ORG, [{ id: PROJECT }, { id: "proj_other" }], view)).toEqual([{ id: PROJECT }]);
  });

  it("previews a member whose address and picture the person may not see", () => {
    const view = viewAsMember(ORG, { id: OTHER_USER, name: "Grace Hopper" } as MemberUser, graceRights);
    expect(sessionAs(whoAmI(), view).user).toMatchObject({ id: OTHER_USER, name: "Grace Hopper", email: null, avatar_url: null });
  });

  it("gives a role its rights in every project", () => {
    const view = viewAsRole(ORG, auditor);
    expect(sessionAs(whoAmI(), view).memberships[0]).toMatchObject({ rights: ["org.view", "audit.view"], project_rights: ["project.view"] });
    expect(projectRightsAs(ORG, PROJECT, view)).toEqual({ rights: new Set(["project.view"]), member: false });
    expect(projectsAs(ORG, [{ id: PROJECT }, { id: "proj_other" }], view)).toHaveLength(2);
  });

  it("shows a role without project access no projects", () => {
    const view = viewAsRole(ORG, { ...auditor, rights: ["org.view"], project_rights: [] });
    expect(sessionAs(whoAmI(), view).user.id).toBe(whoAmI().user.id);
    expect(projectsAs(ORG, [{ id: PROJECT }, { id: "proj_other" }], view)).toEqual([]);
    expect(projectRightsAs(ORG, PROJECT, view)).toEqual({ rights: new Set(), member: false });
  });

  it("reaches every project through the organization rights that do", () => {
    const sees = viewAsRole(ORG, { ...auditor, rights: ["org.view", "projects.view.all"], project_rights: [] });
    expect(projectsAs(ORG, [{ id: PROJECT }, { id: "proj_other" }], sees)).toHaveLength(2);
    expect(projectRightsAs(ORG, PROJECT, sees)?.rights).toEqual(new Set(["project.view"]));
    const archives = viewAsRole(ORG, { ...auditor, rights: ["projects.archive.any"], project_rights: [] });
    expect(projectRightsAs(ORG, PROJECT, archives)?.rights).toEqual(new Set(["project.view", "project.archive"]));
  });

  it("ends with the session", () => {
    setViewAs(viewAsRole(ORG, auditor));
    forgetUserData();
    expect(viewingAs()).toBeNull();
  });

  it("leaves everything alone outside a preview", () => {
    const session = whoAmI();
    expect(sessionAs(session, null)).toBe(session);
    expect(projectRightsAs(ORG, PROJECT, null)).toBeNull();
    expect(projectsAs(ORG, [{ id: PROJECT }], null)).toEqual([{ id: PROJECT }]);
  });
});

describe("viewing as a member", () => {
  it("shows the console with their rights and changes nothing until stopped", async () => {
    signedIn();
    membersData([member(), grace], () => graceRights);
    const { user } = await renderApp(`/settings/orgs/${ORG}/members?member=${OTHER_USER}`);
    const sheet = await screen.findByRole("dialog", { name: "Grace Hopper" });
    await user.click(await within(sheet).findByRole("button", { name: "View as Grace Hopper" }));

    expect(await screen.findByText("Viewing as Grace Hopper. You see what they are allowed to; nothing here can be changed.")).toBeInTheDocument();

    on("POST", "orgs/:org/projects", { id: "proj_new" });
    const refused: unknown = await api.POST("/platform/v1/orgs/{org}/projects", { params: { path: { org: ORG } }, body: { name: "New" } as never }).then(
      () => undefined,
      (e: unknown) => e,
    );
    expect(isApiError(refused) && refused.message).toBe("Stop viewing as Grace Hopper to change things.");
    expect(requests("POST", "orgs/:org/projects")).toHaveLength(0);

    await user.click(screen.getByRole("button", { name: "Stop viewing" }));
    expect(await screen.findByRole("grid", { name: "Members" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Stop viewing" })).not.toBeInTheDocument();
  });

  it("offers no preview of yourself", async () => {
    signedIn();
    membersData([member()]);
    await renderApp(`/settings/orgs/${ORG}/members?member=${member().user.id}`);
    const sheet = await screen.findByRole("dialog", { name: member().user.name });
    await within(sheet).findByText("User id");
    expect(within(sheet).queryByRole("button", { name: /^View as/ })).not.toBeInTheDocument();
  });
});

describe("viewing as a role", () => {
  it("shows the console with the role's rights", async () => {
    signedIn();
    membersData([member()]);
    on("GET", "orgs/:org/roles", { data: [...roles, auditor] });
    const { user } = await renderApp(`/settings/orgs/${ORG}/members?tab=roles&role=org:role_audit`);
    const sheet = await screen.findByRole("dialog", { name: "Auditor" });
    await user.click(await within(sheet).findByRole("button", { name: "View as role" }));

    expect(await screen.findByText("Viewing as the Auditor role. You see what it allows; nothing here can be changed.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Stop viewing" }));
    expect(await screen.findByRole("tab", { name: /Roles/, selected: true })).toBeInTheDocument();
  });
});
