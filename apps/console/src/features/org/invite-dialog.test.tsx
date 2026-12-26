import { describe, expect, it } from "vitest";
import { act, screen, waitFor, within } from "@testing-library/react";
import { ORG, OTHER_PROJECT, PROJECT, project, roles as allRoles, signedIn } from "~/test/fixtures";
import { me } from "~/test/fixtures/instance-account";
import { hoverReason, invite, member, notifications, paged, fill } from "~/test/fixtures/org";
import { methods, signedInReply } from "~/test/fixtures/public";
import { apiError, on, page, requests } from "~/test/network";
import { renderApp } from "~/test/render";

const PATH = `/settings/orgs/${ORG}/members?invite=true`;

type InviteBody = { email: string; role: string; project_roles: { project_id: string; role: string }[] };

async function openDialog() {
  const view = await renderApp(PATH);
  const dialog = await screen.findByRole("dialog", { name: "Invite members" });
  return { ...view, dialog };
}

describe("inviting members", () => {
  it("sends one invitation with a role and a project", async () => {
    signedIn();
    on("GET", "orgs/:org/members", paged([member()]));
    on("POST", "orgs/:org/invites", ({ body }: { body: InviteBody }) => invite({ email: body.email }));
    const { user, dialog, router } = await openDialog();
    expect(within(dialog).getByText("Each gets a link by email that works for 21 days.")).toBeInTheDocument();
    await hoverReason(user, within(dialog).getByRole("button", { name: /^Send/ }), "Add at least one email address");
    await fill(user, within(dialog).getByRole("textbox", { name: "Email addresses" }), "Grace@Example.com");
    await user.keyboard("{Enter}");
    expect(await within(dialog).findByText("grace@example.com")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("combobox", { name: "Role in the organization" }));
    await user.click(await screen.findByRole("option", { name: /Developer/ }));
    await user.click(within(dialog).getByRole("button", { name: "Add a project" }));
    expect(within(dialog).getByRole("combobox", { name: "Project" })).toHaveTextContent("Checkout assistant");
    await user.click(within(dialog).getByRole("combobox", { name: "Role in the project" }));
    await user.click(await screen.findByRole("option", { name: /Viewer/ }));
    await user.click(within(dialog).getByRole("button", { name: "Send invitation" }));
    expect(await notifications().findByText("Invitation sent to grace@example.com")).toBeInTheDocument();
    expect(requests("POST", "orgs/:org/invites").map((r) => r.body)).toEqual([
      { email: "grace@example.com", role: "developer", project_roles: [{ project_id: PROJECT, role: "viewer" }] },
    ]);
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Invite members" })).not.toBeInTheDocument());
    expect(router.state.location.search).toEqual({});
  });

  it("creates an invitation and doesn't claim it was sent where the install sends no email", async () => {
    signedIn();
    on("GET", "auth/methods", methods({ sends_email: false }));
    on("GET", "orgs/:org/members", paged([member()]));
    on("POST", "orgs/:org/invites", ({ body }: { body: InviteBody }) => invite({ email: body.email }));
    const { user, dialog } = await openDialog();
    expect(await within(dialog).findByText(/^Nobody is told of an invitation\./)).toBeInTheDocument();
    expect(within(dialog).queryByText(/link by email/)).not.toBeInTheDocument();
    await user.type(within(dialog).getByRole("textbox", { name: "Email addresses" }), "grace@example.com lin@example.com");
    for (const email of ["grace@example.com", "lin@example.com"]) expect(dialog).toHaveTextContent(`kaeso-instance user invite-link ${email}`);
    await user.click(within(dialog).getByRole("button", { name: "Create 2 invitations" }));
    expect(await notifications().findByText("2 invitations created")).toBeInTheDocument();
    expect(notifications().queryByText(/sent/)).not.toBeInTheDocument();
  });

  it("names the one invitation it created where the install sends no email", async () => {
    signedIn();
    on("GET", "auth/methods", methods({ sends_email: false }));
    on("GET", "orgs/:org/members", paged([member()]));
    on("POST", "orgs/:org/invites", ({ body }: { body: InviteBody }) => invite({ email: body.email }));
    const { user, dialog } = await openDialog();
    await fill(user, within(dialog).getByRole("textbox", { name: "Email addresses" }), "grace@example.com");
    await user.click(await within(dialog).findByRole("button", { name: "Create invitation" }));
    expect(await notifications().findByText("Invitation for grace@example.com created")).toBeInTheDocument();
  });

  it("sends to an address that was typed but not added yet", async () => {
    signedIn();
    on("GET", "orgs/:org/members", paged([member()]));
    on("POST", "orgs/:org/invites", ({ body }: { body: InviteBody }) => invite({ email: body.email }));
    const { user, dialog } = await openDialog();
    await user.type(within(dialog).getByRole("textbox", { name: "Email addresses" }), "grace@example.com");
    await user.click(within(dialog).getByRole("button", { name: "Send invitation" }));
    expect(await notifications().findByText("Invitation sent to grace@example.com")).toBeInTheDocument();
    expect(requests("POST", "orgs/:org/invites").map((r) => (r.body as InviteBody).email)).toEqual(["grace@example.com"]);
  });

  it("says when roles and projects can't be loaded, and loads them again", async () => {
    signedIn();
    on("GET", "orgs/:org/members", paged([member()]));
    const down = apiError(503, "unavailable", "The gateway is starting.");
    on("GET", "orgs/:org/roles", down);
    on("GET", "orgs/:org/projects", down);
    const { user, dialog } = await openDialog();
    expect(await within(dialog).findByText("The roles couldn't load")).toBeInTheDocument();
    expect(await within(dialog).findByText("The projects couldn't load")).toBeInTheDocument();
    expect(within(dialog).queryByText("Loading…")).not.toBeInTheDocument();
    expect(within(dialog).queryByText("The organization has no projects yet.")).not.toBeInTheDocument();
    await user.type(within(dialog).getByRole("textbox", { name: "Email addresses" }), "grace@example.com");
    await hoverReason(user, within(dialog).getByRole("button", { name: "Send invitation" }), "The roles couldn't load");

    on("GET", "orgs/:org/roles", page(allRoles));
    on("GET", "orgs/:org/projects", page([project()]));
    for (const again of within(dialog).getAllByRole("button", { name: "Try again" })) await user.click(again);
    expect(await within(dialog).findByRole("combobox", { name: "Role in the organization" })).toHaveTextContent("Member");
    expect(await within(dialog).findByRole("button", { name: "Add a project" })).toBeInTheDocument();
  });

  it("says nothing it doesn't know yet, and keeps the room of what is on its way", async () => {
    signedIn();
    on("GET", "orgs/:org/members", paged([member()]));
    const arrive: (() => void)[] = [];
    const late = (answer: unknown) => () => new Promise((resolve) => arrive.push(() => resolve(answer)));
    on("GET", "orgs/:org/roles", late(page(allRoles)));
    on("GET", "orgs/:org/projects", late(page([project()])));
    const { dialog } = await openDialog();
    expect(within(dialog).queryByText("The organization has no projects yet.")).not.toBeInTheDocument();
    const add = within(dialog).getByRole("button", { name: "Add a project" });
    expect(add).toBeDisabled();
    const described = "Sees the organization and its members; works in the projects they are added to.";
    expect(dialog.querySelector(`[data-text="${described}"]`)).toBeInTheDocument();

    act(() => arrive.forEach((go) => go()));
    expect(await within(dialog).findByText(described)).toBeInTheDocument();
    await waitFor(() => expect(add).toBeEnabled());
  });

  it("adds a project and takes it out again", async () => {
    signedIn();
    on("GET", "orgs/:org/members", paged([member()]));
    const { user, dialog } = await openDialog();
    await fill(user, within(dialog).getByRole("textbox", { name: "Email addresses" }), "grace@example.com");
    await user.keyboard("{Enter}");
    await user.click(await within(dialog).findByRole("button", { name: "Add a project" }));
    await user.click(within(dialog).getByRole("button", { name: "Remove this project" }));
    expect(within(dialog).queryByRole("combobox", { name: "Project" })).not.toBeInTheDocument();
    expect(within(dialog).getByRole("button", { name: "Add a project" })).toBeInTheDocument();
  });

  it("gives each project its own role", async () => {
    signedIn({
      projects: [
        project(),
        project({ id: OTHER_PROJECT, name: "Support triage" }),
        project({ id: "proj_search", name: "Search ranking" }),
        project({ id: "proj_billing", name: "Billing bot" }),
      ],
    });
    on("GET", "orgs/:org/members", paged([member()]));
    on("POST", "orgs/:org/invites", ({ body }: { body: InviteBody }) => invite({ email: body.email }));
    const { user, dialog } = await openDialog();
    await fill(user, within(dialog).getByRole("textbox", { name: "Email addresses" }), "grace@example.com");
    await user.keyboard("{Enter}");
    await user.click(await within(dialog).findByRole("button", { name: "Add a project" }));
    await user.click(within(dialog).getByRole("button", { name: "Add a project" }));
    const second = () => within(dialog).getAllByRole("combobox", { name: "Project" })[1] as HTMLElement;
    expect(second()).toHaveTextContent("Support triage");
    await user.click(second());
    await user.click(await screen.findByRole("option", { name: "Billing bot" }));
    expect(second()).toHaveTextContent("Billing bot");
    await user.click(within(dialog).getAllByRole("combobox", { name: "Role in the project" })[1] as HTMLElement);
    await user.click(await screen.findByRole("option", { name: /Viewer/ }));
    await user.click(within(dialog).getByRole("button", { name: "Send invitation" }));
    expect(await notifications().findByText("Invitation sent to grace@example.com")).toBeInTheDocument();
    expect(requests("POST", "orgs/:org/invites").map((r) => r.body)).toEqual([
      {
        email: "grace@example.com",
        role: "member",
        project_roles: [
          { project_id: PROJECT, role: "developer" },
          { project_id: "proj_billing", role: "viewer" },
        ],
      },
    ]);
  });

  it("sends nothing when a fresh sign-in is asked for and cancelled", async () => {
    signedIn();
    on("GET", "me", me());
    on("GET", "orgs/:org/members", paged([member()]));
    on("POST", "orgs/:org/invites", apiError(403, "recent_sign_in_required", "Sign in again to do this."));
    const { user, dialog } = await openDialog();
    await fill(user, within(dialog).getByRole("textbox", { name: "Email addresses" }), "grace@example.com");
    await user.keyboard("{Enter}");
    await user.click(await within(dialog).findByRole("button", { name: "Send invitation" }));
    const again = await screen.findByRole("dialog", { name: "Sign in again to continue" });
    await user.click(within(again).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Sign in again to continue" })).not.toBeInTheDocument());
    expect(screen.getByRole("dialog", { name: "Invite members" })).toBeInTheDocument();
    expect(screen.queryByText(/Sign in again to do this/)).not.toBeInTheDocument();
    expect(requests("POST", "orgs/:org/invites")).toHaveLength(1);
  });

  it("sends the rest once a fresh sign-in is given, without sending an address twice", async () => {
    signedIn();
    on("GET", "me", me());
    on("GET", "orgs/:org/members", paged([member()]));
    on("GET", "me/sign-in-again", { password: true, magic_link: false, sso: [] });
    on("POST", "auth/password", signedInReply());
    let asked = false;
    on("POST", "orgs/:org/invites", ({ body }: { body: InviteBody }) => {
      if (body.email === "b@example.com" && !asked) {
        asked = true;
        return apiError(403, "recent_sign_in_required", "Sign in again to do this.");
      }
      return invite({ email: body.email });
    });
    const { user, dialog } = await openDialog();
    await fill(user, within(dialog).getByRole("textbox", { name: "Email addresses" }), "a@example.com, b@example.com");
    await user.keyboard("{Enter}");
    await user.click(await within(dialog).findByRole("button", { name: "Send 2 invitations" }));
    const again = await screen.findByRole("dialog", { name: "Sign in again to continue" });
    await fill(user, within(again).getByLabelText("Password"), "correct horse battery");
    await user.click(within(again).getByRole("button", { name: "Sign in" }));
    expect(await notifications().findByText("2 invitations sent")).toBeInTheDocument();
    expect(requests("POST", "orgs/:org/invites").map((r) => (r.body as InviteBody).email)).toEqual(["a@example.com", "b@example.com", "b@example.com"]);
  });

  it("sends nothing when Enter is pressed once more after an address", async () => {
    signedIn();
    on("GET", "orgs/:org/members", paged([member()]));
    on("POST", "orgs/:org/invites", ({ body }: { body: InviteBody }) => invite({ email: body.email }));
    const { user, dialog } = await openDialog();
    await user.type(within(dialog).getByRole("textbox", { name: "Email addresses" }), "grace@example.com{Enter}{Enter}");
    expect(within(dialog).getByText("grace@example.com")).toBeInTheDocument();
    expect(requests("POST", "orgs/:org/invites")).toHaveLength(0);
    await user.keyboard("{Control>}{Enter}{/Control}");
    expect(await notifications().findByText("Invitation sent to grace@example.com")).toBeInTheDocument();
  });

  it("refuses text that isn't an email address", async () => {
    signedIn();
    on("GET", "orgs/:org/members", paged([member()]));
    const { user, dialog } = await openDialog();
    await fill(user, within(dialog).getByRole("textbox", { name: "Email addresses" }), "grace");
    await user.keyboard("{Enter}");
    expect(await within(dialog).findByText("Not an email address; remove it or fix it")).toBeInTheDocument();
    await hoverReason(user, within(dialog).getByRole("button", { name: /^Send/ }), "grace isn't an email address");
    await user.click(within(dialog).getByRole("button", { name: /^Send/ }));
    expect(requests("POST", "orgs/:org/invites")).toHaveLength(0);
    await user.click(within(dialog).getByRole("button", { name: "Remove grace" }));
    await fill(user, within(dialog).getByRole("textbox", { name: "Email addresses" }), "grace@example.com");
    await waitFor(() => expect(within(dialog).getByRole("button", { name: "Send invitation" })).not.toHaveAttribute("aria-disabled", "true"));
  });

  it("sends nothing while the one being typed isn't an email address, whichever key is pressed", async () => {
    signedIn();
    on("GET", "orgs/:org/members", paged([member()]));
    const { user, dialog } = await openDialog();
    const field = within(dialog).getByRole("textbox", { name: "Email addresses" });
    await fill(user, field, "ada@example.com");
    await user.keyboard("{Enter}");
    await user.type(field, "bob");
    await hoverReason(user, within(dialog).getByRole("button", { name: /^Send/ }), "bob isn't an email address");
    await user.click(field);
    await user.keyboard("{Meta>}{Enter}{/Meta}");
    expect(requests("POST", "orgs/:org/invites")).toHaveLength(0);
  });

  it("sends several invitations at once and keeps the ones that failed", async () => {
    signedIn();
    on("GET", "orgs/:org/members", paged([member()]));
    on("POST", "orgs/:org/invites", ({ body }: { body: InviteBody }) =>
      body.email === "taken@example.com" ? apiError(409, "conflict", "Already a member.") : invite({ email: body.email }),
    );
    const { user, dialog } = await openDialog();
    const emails = within(dialog).getByRole("textbox", { name: "Email addresses" });
    await user.click(emails);
    await user.paste("A@example.com, taken@example.com; b@example.com nope bad a@example.com");
    await hoverReason(user, within(dialog).getByRole("button", { name: /^Send/ }), "nope, bad aren't email addresses");
    await user.click(within(dialog).getByRole("button", { name: "Remove nope" }));
    await user.click(within(dialog).getByRole("button", { name: "Remove bad" }));
    await user.click(await within(dialog).findByRole("button", { name: "Send 3 invitations" }));
    expect((await notifications().findAllByText("taken@example.com: Already a member.")).length).toBeGreaterThan(0);
    expect(await notifications().findByText("2 invitations sent")).toBeInTheDocument();
    expect(requests("POST", "orgs/:org/invites").map((r) => (r.body as InviteBody).email)).toEqual(["a@example.com", "taken@example.com", "b@example.com"]);
    expect(screen.getByRole("dialog", { name: "Invite members" })).toBeInTheDocument();
    expect(within(dialog).getByText("taken@example.com")).toBeInTheDocument();
    expect(within(dialog).queryByText("a@example.com")).not.toBeInTheDocument();
  });

  it("names the number of invitations on the send button", async () => {
    signedIn();
    on("GET", "orgs/:org/members", paged([member()]));
    on("POST", "orgs/:org/invites", apiError(422, "invalid_request", "That address can't be invited.", { param: "email" }));
    const { user, dialog } = await openDialog();
    await user.type(within(dialog).getByRole("textbox", { name: "Email addresses" }), "a@example.com{Enter}b@example.com{Enter}");
    await user.click(await within(dialog).findByRole("button", { name: "Send 2 invitations" }));
    expect((await notifications().findAllByText("a@example.com: That address can't be invited.")).length).toBeGreaterThan(0);
    expect((await notifications().findAllByText("b@example.com: That address can't be invited.")).length).toBeGreaterThan(0);
    expect(notifications().queryByText(/invitations sent/)).not.toBeInTheDocument();
  });

  it("stops at an error that isn't about one address and keeps the addresses not sent yet", async () => {
    signedIn();
    on("GET", "orgs/:org/members", paged([member()]));
    on("POST", "orgs/:org/invites", ({ body }: { body: InviteBody }) =>
      body.email === "a@example.com" ? invite({ email: body.email }) : apiError(503, "unavailable", "Kaeso is busy; try again."),
    );
    const { user, dialog } = await openDialog();
    await user.type(within(dialog).getByRole("textbox", { name: "Email addresses" }), "a@example.com{Enter}b@example.com{Enter}c@example.com{Enter}");
    await user.click(await within(dialog).findByRole("button", { name: "Send 3 invitations" }));
    expect((await notifications().findAllByText("Kaeso is busy; try again.")).length).toBeGreaterThan(0);
    expect(notifications().queryByText(/b@example.com:/)).not.toBeInTheDocument();
    expect(requests("POST", "orgs/:org/invites").map((r) => (r.body as InviteBody).email)).toEqual(["a@example.com", "b@example.com"]);
    await waitFor(() => expect(within(dialog).queryByText("a@example.com")).not.toBeInTheDocument());
    expect(within(dialog).getByText("b@example.com")).toBeInTheDocument();
    expect(within(dialog).getByText("c@example.com")).toBeInTheDocument();
  });

  it("goes to sign-in when the session ended", async () => {
    signedIn();
    on("GET", "orgs/:org/members", paged([member()]));
    const { user, dialog, router } = await openDialog();
    await fill(user, within(dialog).getByRole("textbox", { name: "Email addresses" }), "grace@example.com");
    await user.keyboard("{Enter}");
    on("POST", "orgs/:org/invites", apiError(401, "authentication", "Sign in to continue."));
    on("GET", "auth/session", apiError(401, "authentication", "Sign in to continue."));
    await user.click(await within(dialog).findByRole("button", { name: "Send invitation" }));
    await waitFor(() => expect(router.state.location.pathname).toBe("/sign-in"));
    expect(notifications().queryByText(/grace@example.com:/)).not.toBeInTheDocument();
  });

  it("says when the organization has no projects yet", async () => {
    signedIn({ projects: [] });
    on("GET", "orgs/:org/members", paged([member()]));
    const { user, dialog } = await openDialog();
    await fill(user, within(dialog).getByRole("textbox", { name: "Email addresses" }), "grace@example.com");
    await user.keyboard("{Enter}");
    expect(await within(dialog).findByText("The organization has no projects yet.")).toBeInTheDocument();
    expect(within(dialog).queryByRole("button", { name: "Add a project" })).not.toBeInTheDocument();
  });

  it("adds another project than the first one offered", async () => {
    signedIn();
    on("GET", "orgs/:org/members", paged([member()]));
    const { user, dialog } = await openDialog();
    await fill(user, within(dialog).getByRole("textbox", { name: "Email addresses" }), "grace@example.com");
    await user.keyboard("{Enter}");
    await user.click(await within(dialog).findByRole("button", { name: "Add a project" }));
    await user.click(within(dialog).getByRole("combobox", { name: "Project" }));
    await user.click(await screen.findByRole("option", { name: "Support triage" }));
    expect(within(dialog).getByRole("combobox", { name: "Project" })).toHaveTextContent("Support triage");
    expect(within(dialog).getByRole("button", { name: "Add a project" })).toBeInTheDocument();
    expect(requests("GET", `orgs/:org/projects/${PROJECT}/my-rights`).length).toBeGreaterThan(0);
  });
});
