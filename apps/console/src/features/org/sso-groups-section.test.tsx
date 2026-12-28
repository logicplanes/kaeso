import { describe, expect, it } from "vitest";
import { screen, waitFor, within } from "@testing-library/react";
import type { SsoGroups } from "~/api/generated/types";
import { ORG, PROJECT, asAdmin, signedIn, withRights } from "~/test/fixtures";
import { notifications, security, sso } from "~/test/fixtures/org";
import { apiError, on, page, requests } from "~/test/network";
import { renderApp } from "~/test/render";

const nth = (name: string, i: number) => screen.getAllByRole("button", { name })[i] as HTMLElement;

const PATH = `/settings/orgs/${ORG}/security`;
const GROUPS = "orgs/:org/security/sso/groups";

const groups = (over: Partial<SsoGroups> = {}): SsoGroups => ({
  claim: "groups",
  scopes: [],
  mode: "add",
  rules: [{ group: "kaeso-admins", role: "admin", projects: [{ project: PROJECT, role: "developer" }] }],
  claim_missing_at: null,
  your_last_groups: null,
  ...over,
});

describe("single sign-on groups", () => {
  it("edits the claim, the mode and the rules", async () => {
    signedIn();
    on("GET", "orgs/:org/security", security({ sso: sso() }));
    let current = groups();
    on("GET", GROUPS, () => current);
    on("PUT", GROUPS, ({ body }: { body: SsoGroups }) => (current = groups(body)));
    const { user } = await renderApp(PATH);
    expect(await screen.findByDisplayValue("kaeso-admins")).toBeInTheDocument();
    expect(screen.getByText("Never takes anything away.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Save group rules" })).not.toBeInTheDocument();
    expect(screen.getByText("None yet; sign in through the provider to see yours.")).toBeInTheDocument();

    const claim = screen.getByRole("textbox", { name: "Groups claim" });
    await user.clear(claim);
    await user.type(claim, "roles");
    await user.type(screen.getByRole("textbox", { name: "Extra scopes" }), "groups  offline");
    await user.click(screen.getByRole("radio", { name: "Keep in sync" }));
    expect(screen.getByText("Takes away what a rule gave once no rule gives it.")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Add rule" }));
    await user.type(screen.getByRole("textbox", { name: "Group of rule 2" }), "everyone ");
    await user.click(screen.getByRole("combobox", { name: "Role of rule 2" }));
    await user.click(await screen.findByRole("option", { name: /^Developer/ }));
    await user.click(nth("Add project", 1));
    await user.click(nth("Add project", 1));
    await user.click(screen.getByRole("combobox", { name: "Role in project 2 of rule 2" }));
    await user.click(await screen.findByRole("option", { name: /^Viewer/ }));
    await user.click(screen.getByRole("combobox", { name: "Project 1 of rule 2" }));
    await user.click(await screen.findByRole("option", { name: "Checkout assistant" }));
    await user.click(nth("Remove project", 2));
    await user.click(screen.getByRole("combobox", { name: "Role of rule 1" }));
    await user.click(await screen.findByRole("option", { name: "No organization role" }));

    await user.click(screen.getByRole("button", { name: "Save group rules" }));
    expect(await notifications().findByText("Group rules saved")).toBeInTheDocument();
    await waitFor(() => expect(screen.queryByRole("button", { name: "Save group rules" })).not.toBeInTheDocument());
    expect(requests("PUT", GROUPS).map((r) => r.body)).toEqual([
      {
        claim: "roles",
        scopes: ["groups", "offline"],
        mode: "sync",
        rules: [
          { group: "kaeso-admins", role: null, projects: [{ project: PROJECT, role: "developer" }] },
          { group: "everyone", role: "developer", projects: [{ project: PROJECT, role: "developer" }] },
        ],
      },
    ]);
  });

  it("keeps a refused change on the page, says why where it was made, and asks before it is left", async () => {
    signedIn();
    on("GET", "orgs/:org/security", security({ sso: sso() }));
    on("GET", GROUPS, groups());
    on("PUT", GROUPS, ({ body }: { body: SsoGroups }) =>
      body.claim === "gr oups"
        ? apiError(400, "invalid_request", "Name the claim without spaces.", { param: "claim" })
        : apiError(400, "invalid_request", "Two rules name one group.", { param: "rules" }),
    );
    const { user } = await renderApp(PATH);
    const claim = await screen.findByRole("textbox", { name: "Groups claim" });
    await user.clear(claim);
    await user.type(claim, "gr oups");
    await user.click(screen.getByRole("button", { name: "Save group rules" }));
    await waitFor(() => expect(claim).toHaveAccessibleDescription(expect.stringContaining("Name the claim without spaces.")));
    expect(claim).toHaveValue("gr oups");
    await user.clear(claim);
    await user.type(claim, "roles");
    expect(claim).not.toHaveAccessibleDescription(expect.stringContaining("Name the claim without spaces."));
    await user.click(screen.getByRole("button", { name: "Save group rules" }));
    await waitFor(() => expect(within(screen.getByRole("main")).getByText("Two rules name one group.")).toBeInTheDocument());

    await user.click(within(screen.getByRole("navigation", { name: "Settings" })).getByRole("link", { name: "Limits" }));
    const question = await screen.findByRole("alertdialog", { name: "Close without saving?" });
    await user.click(within(question).getByRole("button", { name: "Go back" }));
    expect(screen.getByRole("textbox", { name: "Groups claim" })).toHaveValue("roles");
  });

  it("keeps what is typed while a change is saved", async () => {
    signedIn();
    let current = groups();
    let answer = () => {};
    on("GET", "orgs/:org/security", security({ sso: sso() }));
    on("GET", GROUPS, () => current);
    on("PUT", GROUPS, ({ body }: { body: SsoGroups }) => new Promise((resolve) => (answer = () => resolve((current = groups(body))))));
    const { user } = await renderApp(PATH);
    const claim = await screen.findByRole("textbox", { name: "Groups claim" });
    await user.clear(claim);
    await user.type(claim, "roles");
    await user.click(screen.getByRole("button", { name: "Save group rules" }));
    await waitFor(() => expect(requests("PUT", GROUPS)).toHaveLength(1));
    await user.type(screen.getByRole("textbox", { name: "Extra scopes" }), "offline");
    answer();
    expect(await notifications().findByText("Group rules saved")).toBeInTheDocument();
    expect(screen.getByRole("textbox", { name: "Extra scopes" })).toHaveValue("offline");
    expect(screen.getByRole("button", { name: "Save group rules" })).toBeInTheDocument();
  });

  it("shows the groups of your last sign-in, a missing claim, and removes a rule", async () => {
    signedIn();
    on("GET", "orgs/:org/security", security({ sso: sso() }));
    on("GET", GROUPS, groups({ your_last_groups: ["kaeso-admins", "everyone"], claim_missing_at: "2026-11-01T00:00:00Z", mode: "sync" }));
    const { user } = await renderApp(PATH);
    expect(await screen.findByText("kaeso-admins, everyone")).toBeInTheDocument();
    expect(screen.getByText(/lacked the claim; nothing changed/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Remove rule" }));
    expect(screen.queryByDisplayValue("kaeso-admins")).not.toBeInTheDocument();
  });

  it("offers no changing without the right to manage single sign-on", async () => {
    withRights(["org.view"], { role: "admin" });
    on("GET", "orgs/:org/projects", page([]));
    on("GET", "orgs/:org/security", security({ sso: sso() }));
    on("GET", GROUPS, groups({ rules: [{ group: "x", role: null }] }));
    await renderApp(PATH);
    expect(await screen.findByDisplayValue("x")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Save group rules" })).not.toBeInTheDocument();
  });

  it("says why an admin can't give a role with rights they don't hold, and keeps one a rule gives already", async () => {
    asAdmin();
    on("GET", "orgs/:org/security", security({ sso: sso() }));
    on("GET", GROUPS, groups({ rules: [{ group: "finance", role: "billing", projects: [{ project: PROJECT, role: "developer" }] }] }));
    const { user } = await renderApp(PATH);
    const role = await screen.findByRole("combobox", { name: "Role of rule 1" });
    await waitFor(() => expect(role).toHaveTextContent("Billing"));
    await user.click(role);
    const billing = await screen.findByRole("option", { name: /^Billing/ });
    expect(billing).toHaveAttribute("aria-disabled", "true");
    expect(billing).toHaveTextContent("You can't give it: you don't hold Manage billing");
  });

  it("isn't shown without a connection", async () => {
    signedIn();
    on("GET", "orgs/:org/security", security({ sso: null }));
    await renderApp(PATH);
    expect(await screen.findByText("Require single sign-on")).toBeInTheDocument();
    expect(screen.queryByRole("textbox", { name: "Groups claim" })).not.toBeInTheDocument();
    expect(requests("GET", GROUPS)).toHaveLength(0);
  });
});
