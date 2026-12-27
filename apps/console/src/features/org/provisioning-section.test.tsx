import { describe, expect, it } from "vitest";
import { screen, waitFor, within } from "@testing-library/react";
import type { ScimStatus } from "~/api/generated/types";
import { ORG, signedIn, withRights } from "~/test/fixtures";
import { hoverReason, notifications, security, sso } from "~/test/fixtures/org";
import { apiError, on, requests } from "~/test/network";
import { renderApp } from "~/test/render";

const PATH = `/settings/orgs/${ORG}/security`;
const BASE = `https://kaeso.example.com/platform/v1/orgs/${ORG}/scim/v2`;

const off: ScimStatus = { enabled: false, base_url: BASE, provisioned: 0 };
const on_: ScimStatus = {
  enabled: true,
  base_url: BASE,
  last4: "WxYz",
  created_at: "2026-11-01T00:00:00Z",
  last_used_at: "2026-11-01T00:00:00Z",
  last_error: "`active` must be true or false.",
  last_error_at: "2026-11-01T00:00:00Z",
  provisioned: 12,
};

describe("provisioning", () => {
  it("is drawn only with its status, so the base URL row has its control from the first frame", async () => {
    signedIn();
    on("GET", "orgs/:org/security", security({ sso: sso() }));
    const held: ((s: ScimStatus) => void)[] = [];
    on("GET", "orgs/:org/scim", () => new Promise((r) => held.push(r)));
    await renderApp(PATH);
    await waitFor(() => expect(requests("GET", "orgs/:org/scim")).toHaveLength(1));
    await waitFor(() => expect(requests("GET", "orgs/:org/security")).toHaveLength(1));
    expect(screen.queryByText("SCIM base URL")).not.toBeInTheDocument();
    held.splice(0).forEach((r) => r(off));
    expect(await screen.findByText("SCIM base URL")).toBeInTheDocument();
    expect(screen.getAllByText(BASE)).toHaveLength(1);
  });

  it("draws the page when the status fails, and stays drawn when the section asks for it again", async () => {
    signedIn();
    on("GET", "orgs/:org/security", security({ sso: sso() }));
    on("GET", "orgs/:org/scim", apiError(404, "not_found", "No SCIM here."));
    await renderApp(PATH);
    expect(await screen.findByRole("heading", { name: "Provisioning" })).toBeInTheDocument();
    await waitFor(() => expect(requests("GET", "orgs/:org/scim")).toHaveLength(2));
    await new Promise((r) => setTimeout(r, 300));
    expect(requests("GET", "orgs/:org/scim")).toHaveLength(2);
    expect(screen.getByRole("heading", { name: "Provisioning" })).toBeInTheDocument();
  });

  it("creates a token, shows it once, and deletes it", async () => {
    signedIn();
    on("GET", "orgs/:org/security", security({ sso: sso() }));
    let current = off;
    on("GET", "orgs/:org/scim", () => current);
    on("POST", "orgs/:org/scim/token", () => {
      current = on_;
      return { token: "sk-kso-scim-secret", scim: on_ };
    });
    on("DELETE", "orgs/:org/scim/token", () => {
      current = off;
      return null;
    });
    const { user } = await renderApp(PATH);
    expect(await screen.findByText("No token: the identity provider can't provision.")).toBeInTheDocument();
    expect(screen.getByText("Your identity provider adds and removes members here.")).toBeInTheDocument();
    expect(screen.getAllByText(BASE)).toHaveLength(1);
    await user.click(screen.getByRole("button", { name: "Create token" }));
    const dialog = await screen.findByRole("dialog", { name: "SCIM token created" });
    expect(within(dialog).getByRole("textbox", { name: "Token" })).toHaveTextContent("sk-kso-scim-secret");
    expect(within(dialog).getByText("Shown once. Store it now.")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Copy token" }));
    await user.click(within(dialog).getByRole("button", { name: "Done" }));
    expect(await screen.findByText("Ends in WxYz")).toBeInTheDocument();
    expect(screen.getByText(/12 members provisioned/)).toBeInTheDocument();
    expect(screen.getByText(/must be true or false/)).toHaveTextContent("active must be true or false.");
    expect(screen.getByText("active", { selector: "code" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Replace token" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Delete" }));
    const confirm = await screen.findByRole("alertdialog", { name: "Delete SCIM token?" });
    await user.click(within(confirm).getByRole("button", { name: "Delete" }));
    expect(await notifications().findByText("SCIM token deleted")).toBeInTheDocument();
    expect(requests("DELETE", "orgs/:org/scim/token")).toHaveLength(1);
    expect(await screen.findByRole("button", { name: "Create token" })).toBeInTheDocument();
  });

  it("shows a token the provider hasn't used yet, and keeps a token on the screen until it was copied", async () => {
    signedIn();
    on("GET", "orgs/:org/security", security({ sso: sso() }));
    on("GET", "orgs/:org/scim", { enabled: true, base_url: BASE, provisioned: 0, last_error: "Refused." });
    on("POST", "orgs/:org/scim/token", { token: "sk-kso-scim-again", scim: on_ });
    const { user } = await renderApp(PATH);
    expect(await screen.findByText("No request yet")).toBeInTheDocument();
    expect(screen.getByText("Ends in")).toBeInTheDocument();
    expect(screen.getByText("Refused.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Replace token" }));
    await screen.findByRole("dialog", { name: "SCIM token created" });
    await user.keyboard("{Escape}");
    const question = await screen.findByRole("alertdialog", { name: "Did you copy the token?" });
    expect(screen.getByText("sk-kso-scim-again")).toBeInTheDocument();
    await user.click(within(question).getByRole("button", { name: "Close without copying" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "SCIM token created" })).not.toBeInTheDocument());
  });

  it("needs single sign-on", async () => {
    signedIn();
    on("GET", "orgs/:org/security", security({ sso: null }));
    on("GET", "orgs/:org/scim", off);
    const { user } = await renderApp(PATH);
    await hoverReason(user, await screen.findByRole("button", { name: "Create token" }), "Connect an identity provider first");
  });

  it("offers no token actions without the right to manage single sign-on", async () => {
    withRights(["org.view"], { role: "admin" });
    on("GET", "orgs/:org/security", security({ sso: sso() }));
    on("GET", "orgs/:org/scim", on_);
    await renderApp(PATH);
    await screen.findByText("Ends in WxYz");
    expect(screen.queryByRole("button", { name: "Replace token" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Delete" })).not.toBeInTheDocument();
  });
});
