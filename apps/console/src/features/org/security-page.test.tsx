import { describe, expect, it, vi } from "vitest";
import { act, screen, waitFor, within } from "@testing-library/react";
import type { MemberWithout2fa, SecurityView } from "~/api/generated/types";
import { ORG, USER, signedIn, whoAmI, withRights } from "~/test/fixtures";
import { OWN_REDIRECT, SHARED_REDIRECT, hoverReason, notifications, saml, samlCertificate, samlSso, security, sso, ssoDomain, fill } from "~/test/fixtures/org";
import { apiError, on, requests } from "~/test/network";
import { queryClient } from "~/query";
import { renderApp } from "~/test/render";
import { showTooltipsAtOnce } from "~/test/tooltip-delay";

const PATH = `/settings/orgs/${ORG}/security`;
const WITHOUT_2FA = "orgs/:org/security/members-without-2fa";

function without2fa(members: MemberWithout2fa[]) {
  on("GET", WITHOUT_2FA, { data: members, has_more: false, next_cursor: null });
}
const MEMBER_ROLE = { id: "member", kind: "builtin", name: "Member" };

type SsoBody = {
  protocol: "oidc" | "saml";
  issuer?: string;
  client_id?: string;
  client_secret?: string;
  domains: string[];
  default_role: string | null;
  saml?: { metadata_url?: string };
};

function serveSecurity(initial: SecurityView) {
  let current = initial;
  on("GET", "orgs/:org/security", () => current);
  on("PUT", "orgs/:org/security/sso", ({ body }: { body: SsoBody }) => {
    const domains = body.domains.map((d) => ssoDomain(d, false));
    current = {
      ...current,
      sso:
        body.protocol === "saml"
          ? samlSso({ domains, saml: saml({ metadata_url: body.saml?.metadata_url ?? null }) })
          : sso({ issuer: body.issuer ?? "", client_id: body.client_id ?? "", domains }),
      sso_default_role: body.default_role ? MEMBER_ROLE : null,
    };
    return current;
  });
}

describe("email domain verification", () => {
  it("shows each domain's TXT record and verifies them", async () => {
    signedIn();
    let verified = false;
    on("GET", "orgs/:org/security", () => security({ sso: sso({ domains: [ssoDomain("northwind.test", verified)] }) }));
    on("POST", "orgs/:org/security/sso/verify", () => {
      verified = true;
      return security({ sso: sso({ domains: [ssoDomain("northwind.test", true)] }) });
    });
    const { user } = await renderApp(PATH);
    const record = await screen.findByText("_kaeso-verify.northwind.test");
    // Longer than a phone has room for beside Verify: it breaks at its separators instead of running under the button.
    expect(record.querySelector("wbr")).not.toBeNull();
    expect(record.parentElement).toHaveTextContent("Add this TXT record at _kaeso-verify.northwind.test, then verify.");
    expect(screen.getByText("Unverified")).toBeInTheDocument();
    expect(screen.getByText("kaeso-verify=northwind-token")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Verify" }));
    expect(await notifications().findByText("Domains verified")).toBeInTheDocument();
    expect(await screen.findByText("Its addresses sign in through the provider.")).toBeInTheDocument();
    expect(screen.getByText("Verified")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Verify" })).not.toBeInTheDocument();
  });

  it("says when the TXT record isn't found yet", async () => {
    signedIn();
    const unverified = security({ sso: sso({ domains: [ssoDomain("northwind.test", false)] }) });
    on("GET", "orgs/:org/security", unverified);
    on("POST", "orgs/:org/security/sso/verify", unverified);
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Verify" }));
    expect(await notifications().findByText("No TXT record found yet; DNS changes can take a while")).toBeInTheDocument();
    expect(requests("POST", "orgs/:org/security/sso/verify")).toHaveLength(1);
  });
});

describe("organization security", () => {
  it("shows that no identity provider is connected and keys may live forever", async () => {
    signedIn();
    serveSecurity(security());
    await renderApp(PATH);
    expect(await screen.findByRole("heading", { name: "Security", level: 1 })).toBeInTheDocument();
    expect(await screen.findByText("Not connected; OpenID Connect and SAML work.")).toBeInTheDocument();
    expect(screen.getByRole("switch", { name: "Require single sign-on" })).not.toBeChecked();
    expect(screen.getByRole("switch", { name: "Require two-factor authentication" })).not.toBeChecked();
    expect(screen.getByRole("switch", { name: "Unlimited key lifetime" })).toBeChecked();
    expect(screen.getByText("Keys may never expire.")).toBeInTheDocument();
    expect(screen.queryByRole("spinbutton", { name: "Maximum key lifetime" })).not.toBeInTheDocument();
  });

  it("shows the connected identity provider", async () => {
    signedIn();
    serveSecurity(security({ sso: sso({ domains: [ssoDomain("northwind.test"), ssoDomain("northwind.example", false)] }), sso_default_role: MEMBER_ROLE }));
    await renderApp(PATH);
    expect(await screen.findByText("https://login.northwind.test")).toBeInTheDocument();
    expect(screen.getByText("client-123")).toBeInTheDocument();
    expect(screen.getByText("northwind.test")).toBeInTheDocument();
    expect(screen.getByText("northwind.example")).toBeInTheDocument();
    expect(screen.getByText("People without an invitation join as Member.")).toBeInTheDocument();
    expect(screen.getByText("Register it at the provider as the sign-in callback.")).toBeInTheDocument();
    expect(screen.getByText("Verified")).toBeInTheDocument();
    expect(screen.getByText("Unverified")).toBeInTheDocument();
    expect(screen.getByText("mk_sso")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Edit" })).toBeInTheDocument();
    expect(screen.getByText("Says Continue with SSO.")).toBeInTheDocument();
    expect(screen.getByText("Only addresses the provider marks verified sign in.")).toBeInTheDocument();
    expect(screen.queryByText("Sign-in link")).not.toBeInTheDocument();
  });

  it("shows the name on the sign-in button and whether it starts on its own", async () => {
    signedIn();
    serveSecurity(security({ sso: sso({ name: "Northwind ID", auto_redirect: true }) }));
    await renderApp(PATH);
    expect(await screen.findByText("Says Continue with Northwind ID and starts on its own.")).toBeInTheDocument();
  });

  it("says when the provider's unverified addresses sign in too", async () => {
    signedIn();
    serveSecurity(security({ sso: sso({ require_email_verified: false }) }));
    await renderApp(PATH);
    expect(await screen.findByText("The provider's unverified addresses sign in too.")).toBeInTheDocument();
  });

  it("says when the provider can't confirm a recent sign-in", async () => {
    signedIn();
    serveSecurity(security({ sso: sso({ confirms_sign_in: false }) }));
    await renderApp(PATH);
    expect(await screen.findByText("SSO can't confirm one; members use a password or a link.")).toBeInTheDocument();
    expect(screen.getByText("Recent sign-in")).toBeInTheDocument();
  });

  it("says members can't confirm a recent sign-in while the provider can't and SSO is required", async () => {
    signedIn();
    serveSecurity(security({ require_sso: true, sso: sso({ confirms_sign_in: false }) }));
    await renderApp(PATH);
    expect(await screen.findByText("SSO can't confirm one and is required, so members can't.")).toBeInTheDocument();
  });

  it.each([true, null])("says nothing about recent sign-ins while whether the provider confirms one is %s", async (confirms) => {
    signedIn();
    serveSecurity(security({ sso: sso({ confirms_sign_in: confirms }) }));
    await renderApp(PATH);
    expect(await screen.findByText("Only addresses the provider marks verified sign in.")).toBeInTheDocument();
    expect(screen.queryByText("Recent sign-in")).not.toBeInTheDocument();
  });

  it("says when a named button waits for a click", async () => {
    signedIn();
    serveSecurity(security({ sso: sso({ name: "Northwind ID" }) }));
    await renderApp(PATH);
    expect(await screen.findByText("Says Continue with Northwind ID.")).toBeInTheDocument();
  });

  it("says when an unnamed button starts on its own", async () => {
    signedIn();
    serveSecurity(security({ sso: sso({ auto_redirect: true }) }));
    await renderApp(PATH);
    expect(await screen.findByText("Says Continue with SSO and starts on its own.")).toBeInTheDocument();
  });

  it("says only invited people join when no role is set for new members", async () => {
    signedIn();
    serveSecurity(security({ sso: sso() }));
    await renderApp(PATH);
    expect(await screen.findByText("Only invited people can join through the provider.")).toBeInTheDocument();
  });

  it("says when the security settings couldn't load", async () => {
    signedIn();
    on("GET", "orgs/:org/security", apiError(403, "forbidden", "The gateway failed."));
    await renderApp(PATH);
    expect(await screen.findByText("The security settings couldn't load")).toBeInTheDocument();
  });

  it("hides the page from people who can't view the organization", async () => {
    withRights([], { role: "admin" });
    serveSecurity(security());
    await renderApp(PATH);
    expect(await screen.findByText("You can't see the security settings here")).toBeInTheDocument();
  });

  it("locks every setting for people without the rights", async () => {
    withRights(["org.view"], { role: "admin" });
    serveSecurity(security({ max_key_lifetime_days: 30 }));
    const { user } = await renderApp(PATH);
    const requireSso = await screen.findByRole("switch", { name: "Require single sign-on" });
    expect(screen.queryByRole("button", { name: "Connect an identity provider" })).not.toBeInTheDocument();
    await hoverReason(user, requireSso, "You need Require SSO; ask an owner or admin for it.");
    await hoverReason(user, screen.getByRole("switch", { name: "Require single sign-on" }), "You need Require SSO; ask an owner or admin for it.");
    await hoverReason(
      user,
      screen.getByRole("switch", { name: "Require two-factor authentication" }),
      "You need Require two-factor; ask an owner or admin for it.",
    );
    await hoverReason(user, screen.getByRole("switch", { name: "Unlimited key lifetime" }), "You need Set key lifetime; ask an owner or admin for it.");
    const lifetime = screen.getByRole("spinbutton", { name: "Maximum key lifetime" });
    expect(lifetime).toBeDisabled();
    expect(lifetime).toHaveAccessibleDescription(/You need Set key lifetime; ask an owner or admin for it\.$/);
  });

  it("shows the provider without its actions to people who can't manage it", async () => {
    withRights(["org.view"], { role: "admin" });
    serveSecurity(security({ sso: sso() }));
    await renderApp(PATH);
    expect(await screen.findByText("https://login.northwind.test")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Edit" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Disconnect" })).not.toBeInTheDocument();
  });
});

describe("connecting an identity provider", () => {
  it("walks through the issuer, the app, the domains and who may join", async () => {
    signedIn();
    serveSecurity(security());
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Connect an identity provider" }));
    const dialog = await screen.findByRole("dialog", { name: "Connect an identity provider" });
    const next = () => within(dialog).getByRole("button", { name: "Continue" });
    expect(within(dialog).queryByText(/^Step \d of/), "how many there are goes by the protocol").not.toBeInTheDocument();
    expect(within(dialog).getByText("Create an OpenID Connect app at your provider with this redirect URL, then enter its issuer URL.")).toBeInTheDocument();
    expect(within(dialog).getByText("https://console.northwind.test/platform/v1/auth/oidc/org_northwind/callback")).toBeInTheDocument();
    await hoverReason(user, next(), "Enter the issuer URL");
    const issuer = within(dialog).getByRole("textbox", { name: "Issuer URL" });
    await fill(user, issuer, "login.example.com");
    await hoverReason(user, next(), "The issuer is a URL, like https://login.example.com");
    await user.clear(issuer);
    await fill(user, issuer, " https://login.example.com ");
    await user.click(next());
    expect(await within(dialog).findByText("The app's client id and secret.")).toBeInTheDocument();
    expect(within(dialog).getByText(/^Step 2 of \d$/)).toBeInTheDocument();
    await hoverReason(user, next(), "Enter the client id");
    await fill(user, within(dialog).getByRole("textbox", { name: "Client id" }), " app-1 ");
    await hoverReason(user, next(), "Enter the client secret");
    await fill(user, within(dialog).getByLabelText("Client secret"), "s3cret");
    await user.click(next());
    await hoverReason(user, await within(dialog).findByRole("button", { name: "Continue" }), "Add at least one email domain");
    const domains = within(dialog).getByRole("textbox", { name: "Email domains" });
    await fill(user, domains, "Example.com nope");
    await user.keyboard("{Enter}");
    await waitFor(() => expect(domains).toHaveAccessibleDescription(/^nope isn't a domain, like example\.com/));
    expect(domains).toHaveAttribute("aria-invalid", "true");
    await hoverReason(user, next(), "nope isn't a domain, like example.com");
    await user.click(within(dialog).getByRole("button", { name: "Remove nope" }));
    expect(within(dialog).getByText("example.com")).toBeInTheDocument();
    await user.click(next());
    expect(await within(dialog).findByText("Can people join without an invitation?")).toBeInTheDocument();
    expect(within(dialog).getByText("Only invited people can join through the provider.")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("combobox", { name: "People without an invitation" }));
    expect(screen.queryByRole("option", { name: /Join as Owner/ })).not.toBeInTheDocument();
    await user.click(await screen.findByRole("option", { name: /Join as Member/ }));
    expect(within(dialog).getByText(/Sees the organization and its members/)).toBeInTheDocument();
    await user.click(next());
    expect(await within(dialog).findByText("How does the sign-in page offer it?")).toBeInTheDocument();
    await fill(user, within(dialog).getByRole("textbox", { name: "Name on the button" }), " Example ID ");
    expect(within(dialog).getByText("Leave it empty to say SSO.")).toBeInTheDocument();
    const auto = within(dialog).getByRole("switch", { name: "Start without a click" });
    expect(auto).not.toBeChecked();
    expect(within(dialog).getByText("After the email, sign-in goes straight to the provider when it's the only way in.")).toBeInTheDocument();
    await user.click(auto);
    await user.click(within(dialog).getByRole("button", { name: "Connect" }));
    expect(await notifications().findByText("Identity provider connected")).toBeInTheDocument();
    expect(requests("PUT", "orgs/:org/security/sso").map((r) => r.body)).toEqual([
      {
        protocol: "oidc",
        issuer: "https://login.example.com",
        client_id: "app-1",
        domains: ["example.com"],
        default_role: "member",
        name: "Example ID",
        auto_redirect: true,
        require_email_verified: true,
        client_secret: "s3cret",
      },
    ]);
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Connect an identity provider" })).not.toBeInTheDocument());
    expect(await screen.findByText("Register it at the provider as the sign-in callback.")).toBeInTheDocument();
    expect(screen.getByText("People without an invitation join as Member.")).toBeInTheDocument();
  });

  it("refuses text that isn't a domain", async () => {
    signedIn();
    serveSecurity(security());
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Connect an identity provider" }));
    const dialog = await screen.findByRole("dialog", { name: "Connect an identity provider" });
    await fill(user, within(dialog).getByRole("textbox", { name: "Issuer URL" }), "https://login.example.com");
    await user.keyboard("{Enter}");
    await fill(user, await within(dialog).findByRole("textbox", { name: "Client id" }), "app-1");
    await fill(user, within(dialog).getByLabelText("Client secret"), "s3cret");
    await user.keyboard("{Enter}");
    await fill(user, await within(dialog).findByRole("textbox", { name: "Email domains" }), "bad,worse");
    await user.keyboard("{Enter}");
    expect(await within(dialog).findByText("bad isn't a domain, like example.com")).toBeInTheDocument();
    await hoverReason(user, within(dialog).getByRole("button", { name: "Continue" }), "bad, worse aren't domains, like example.com");
    await user.click(within(dialog).getByRole("button", { name: "Change bad" }));
    await user.keyboard(".example{Enter}");
    expect(within(dialog).getByText("bad.example")).toBeInTheDocument();
    expect(await within(dialog).findByText("worse isn't a domain, like example.com")).toBeInTheDocument();
  });

  it("edits the provider and keeps the stored secret", async () => {
    signedIn();
    serveSecurity(security({ sso: sso({ name: "Northwind ID", auto_redirect: true }), sso_default_role: MEMBER_ROLE }));
    on("PUT", "orgs/:org/security/sso", security({ sso: null }));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Edit" }));
    const dialog = await screen.findByRole("dialog", { name: "Edit single sign-on" });
    expect(within(dialog).getByRole("textbox", { name: "Issuer URL" })).toHaveValue("https://login.northwind.test");
    await user.click(within(dialog).getByRole("button", { name: "Continue" }));
    expect(await within(dialog).findByText("The app's client id; an empty secret keeps the stored one for the same issuer and app.")).toBeInTheDocument();
    expect(within(dialog).getByRole("textbox", { name: "Client id" })).toHaveValue("client-123");
    await user.click(within(dialog).getByRole("button", { name: "Continue" }));
    await fill(user, await within(dialog).findByRole("textbox", { name: "Email domains" }), "Northwind.Example");
    await user.keyboard("{Enter}");
    expect(await within(dialog).findByText("northwind.example")).toBeInTheDocument();
    expect(notifications().queryByText(/isn't a domain/)).not.toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Continue" }));
    await user.click(await within(dialog).findByRole("combobox", { name: "People without an invitation" }));
    await user.click(await screen.findByRole("option", { name: /Invite only/ }));
    await user.click(within(dialog).getByRole("button", { name: "Continue" }));
    expect(await within(dialog).findByRole("textbox", { name: "Name on the button" })).toHaveValue("Northwind ID");
    const auto = within(dialog).getByRole("switch", { name: "Start without a click" });
    expect(auto).toBeChecked();
    await user.click(auto);
    await user.clear(within(dialog).getByRole("textbox", { name: "Name on the button" }));
    const verified = within(dialog).getByRole("switch", { name: "Require verified addresses" });
    expect(verified).toBeChecked();
    await user.click(verified);
    await user.click(within(dialog).getByRole("button", { name: "Save" }));
    expect(await notifications().findByText("Single sign-on saved")).toBeInTheDocument();
    expect(requests("PUT", "orgs/:org/security/sso").map((r) => r.body)).toEqual([
      {
        protocol: "oidc",
        issuer: "https://login.northwind.test",
        client_id: "client-123",
        domains: ["northwind.test", "northwind.example"],
        default_role: null,
        name: "",
        auto_redirect: false,
        require_email_verified: false,
      },
    ]);
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Edit single sign-on" })).not.toBeInTheDocument());
  });

  it("asks for the secret again when the app changes", async () => {
    signedIn();
    serveSecurity(security({ sso: sso() }));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Edit" }));
    const dialog = await screen.findByRole("dialog", { name: "Edit single sign-on" });
    await user.click(within(dialog).getByRole("button", { name: "Continue" }));
    const clientId = await within(dialog).findByRole("textbox", { name: "Client id" });
    await user.clear(clientId);
    await user.type(clientId, "client-456");
    expect(within(dialog).getByRole("button", { name: "Continue" })).toHaveAttribute("aria-disabled", "true");
    await user.type(within(dialog).getByLabelText("Client secret"), "new-secret");
    expect(within(dialog).getByRole("button", { name: "Continue" })).not.toHaveAttribute("aria-disabled", "true");
  });

  it("closes without saving when cancelled", async () => {
    signedIn();
    serveSecurity(security());
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Connect an identity provider" }));
    const dialog = await screen.findByRole("dialog", { name: "Connect an identity provider" });
    await user.click(within(dialog).getByRole("button", { name: "Close" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Connect an identity provider" })).not.toBeInTheDocument());
    expect(requests("PUT", "orgs/:org/security/sso")).toHaveLength(0);
  });

  it("disconnects the identity provider once confirmed", async () => {
    signedIn();
    serveSecurity(security({ sso: sso() }));
    on("DELETE", "orgs/:org/security/sso", undefined);
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Disconnect" }));
    const confirm = await screen.findByRole("alertdialog", { name: "Disconnect identity provider?" });
    expect(within(confirm).getByText("Members sign in with a password or a sign-in link again.")).toBeInTheDocument();
    await user.click(within(confirm).getByRole("button", { name: "Disconnect" }));
    expect(await notifications().findByText("Identity provider disconnected")).toBeInTheDocument();
    expect(requests("DELETE", "orgs/:org/security/sso")).toHaveLength(1);
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
  });

  it("keeps Disconnect blocked while single sign-on is required, with the reason, until that is turned off", async () => {
    signedIn();
    serveSecurity(security({ sso: sso(), require_sso: true }));
    on("PUT", "orgs/:org/security/require-sso", () => {
      serveSecurity(security({ sso: sso() }));
      return security({ sso: sso() });
    });
    const { user } = await renderApp(PATH);
    const disconnect = await screen.findByRole("button", { name: "Disconnect" });
    expect(disconnect).toHaveAttribute("aria-disabled", "true");
    await hoverReason(user, disconnect, "Single sign-on is required; turn that off first");
    await user.click(disconnect);
    expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument();
    await user.click(screen.getByRole("switch", { name: "Require single sign-on" }));
    await waitFor(() => expect(disconnect).not.toHaveAttribute("aria-disabled", "true"));
    await user.click(disconnect);
    expect(await screen.findByRole("alertdialog", { name: "Disconnect identity provider?" })).toBeInTheDocument();
  });

  it("says why disconnecting failed when single sign-on became required meanwhile", async () => {
    signedIn();
    serveSecurity(security({ sso: sso() }));
    on("DELETE", "orgs/:org/security/sso", apiError(409, "conflict", "SSO is required in this organization; stop requiring it first."));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Disconnect" }));
    const confirm = await screen.findByRole("alertdialog", { name: "Disconnect identity provider?" });
    await user.click(within(confirm).getByRole("button", { name: "Disconnect" }));
    expect((await notifications().findAllByText("SSO is required in this organization; stop requiring it first.")).length).toBeGreaterThan(0);
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
  });
});

describe("security requirements", () => {
  it("needs a connected provider before single sign-on can be required", async () => {
    signedIn();
    serveSecurity(security());
    const { user } = await renderApp(PATH);
    const toggle = await screen.findByRole("switch", { name: "Require single sign-on" });
    expect(screen.getByText("Connect an identity provider first.")).toBeInTheDocument();
    expect(toggle).toHaveAttribute("aria-disabled", "true");
    act(() => showTooltipsAtOnce(true));
    try {
      await user.hover(toggle);
      expect(await screen.findByText("Connect an identity provider first")).toBeInTheDocument();
    } finally {
      act(() => showTooltipsAtOnce(false));
    }
  });

  it("asks before requiring single sign-on", async () => {
    signedIn();
    serveSecurity(security({ sso: sso() }));
    on("PUT", "orgs/:org/security/require-sso", security({ sso: sso(), require_sso: true }));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("switch", { name: "Require single sign-on" }));
    const confirm = await screen.findByRole("alertdialog", { name: "Require single sign-on?" });
    await user.click(within(confirm).getByRole("button", { name: "Require single sign-on" }));
    expect(await notifications().findByText("Single sign-on is required")).toBeInTheDocument();
    expect(requests("PUT", "orgs/:org/security/require-sso").map((r) => r.body)).toEqual([{ enabled: true }]);
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
  });

  it("says which sessions end before requiring single sign-on, also to someone who signed in through it", async () => {
    const session = whoAmI();
    signedIn({ session: { ...session, session: { ...session.session, method: "oidc" } } });
    serveSecurity(security({ sso: sso() }));
    on("PUT", "orgs/:org/security/require-sso", apiError(409, "conflict", "Members are still signed in with passwords."));
    const { user } = await renderApp(PATH);
    expect(await screen.findByText("Accounts at its domains use only SSO; guests keep their own.")).toBeInTheDocument();
    await user.click(await screen.findByRole("switch", { name: "Require single sign-on" }));
    const confirm = await screen.findByRole("alertdialog", { name: "Require single sign-on?" });
    expect(within(confirm).getByText("Accounts at its verified domains then sign in only through SSO, and their other sessions end.")).toBeInTheDocument();
    await user.click(within(confirm).getByRole("button", { name: "Require single sign-on" }));
    expect((await notifications().findAllByText("Members are still signed in with passwords.")).length).toBeGreaterThan(0);
    expect(requests("PUT", "orgs/:org/security/require-sso").map((r) => r.body)).toEqual([{ enabled: true }]);
  });

  it("stops requiring single sign-on", async () => {
    signedIn();
    serveSecurity(security({ sso: sso(), require_sso: true }));
    on("PUT", "orgs/:org/security/require-sso", security({ sso: sso(), require_sso: false }));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("switch", { name: "Require single sign-on" }));
    expect(await notifications().findByText("Single sign-on is no longer required")).toBeInTheDocument();
    expect(requests("PUT", "orgs/:org/security/require-sso").map((r) => r.body)).toEqual([{ enabled: false }]);
  });

  it("asks before requiring two-factor, naming the members it would lock out with the admin among them", async () => {
    signedIn();
    serveSecurity(security());
    without2fa([
      { id: USER, name: "Ada Okafor", email: "owner@example.com" },
      { id: "usr_grace", name: "Grace Hopper", email: "grace@example.com" },
    ]);
    on("PUT", "orgs/:org/security/require-2fa", security({ require_2fa: true }));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("switch", { name: "Require two-factor authentication" }));
    const confirm = await screen.findByRole("alertdialog", { name: "Require two-factor authentication?" });
    expect(await within(confirm).findByText("You and 1 member can't open the organization until you set it up: Grace Hopper.")).toBeInTheDocument();
    await user.click(within(confirm).getByRole("button", { name: "Require it" }));
    expect(await notifications().findByText("Two-factor authentication is required")).toBeInTheDocument();
    expect(requests("PUT", "orgs/:org/security/require-2fa").map((r) => r.body)).toEqual([{ enabled: true }]);
  });

  it("says that requiring two-factor closes the organization to the admin alone when nobody else is without it", async () => {
    signedIn();
    serveSecurity(security());
    without2fa([{ id: USER, name: "Ada Okafor", email: "owner@example.com" }]);
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("switch", { name: "Require two-factor authentication" }));
    const confirm = await screen.findByRole("alertdialog", { name: "Require two-factor authentication?" });
    expect(await within(confirm).findByText("Only you don't use it yet: the organization closes to you until you set it up.")).toBeInTheDocument();
  });

  it("closes the two-factor confirmation when it's dismissed or refused", async () => {
    signedIn();
    serveSecurity(security());
    without2fa([]);
    on("PUT", "orgs/:org/security/require-2fa", apiError(409, "conflict", "Members without two-factor are signed in."));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("switch", { name: "Require two-factor authentication" }));
    let confirm = await screen.findByRole("alertdialog", { name: "Require two-factor authentication?" });
    await user.click(within(confirm).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
    await user.click(screen.getByRole("switch", { name: "Require two-factor authentication" }));
    confirm = await screen.findByRole("alertdialog", { name: "Require two-factor authentication?" });
    await user.click(within(confirm).getByRole("button", { name: "Require it" }));
    expect((await notifications().findAllByText("Members without two-factor are signed in.")).length).toBeGreaterThan(0);
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
  });

  it("names the first three members it would lock out and counts the rest", async () => {
    signedIn({ session: whoAmI({ totp_enabled: true }) });
    serveSecurity(security());
    without2fa(["Grace Hopper", "Lin Park", "Mia Chen", "Sam Ortiz", "Zoe Ng"].map((name, i) => ({ id: `usr_${i}`, name, email: `${i}@example.com` })));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("switch", { name: "Require two-factor authentication" }));
    const confirm = await screen.findByRole("alertdialog", { name: "Require two-factor authentication?" });
    expect(
      await within(confirm).findByText("5 members can't open the organization until they set it up: Grace Hopper, Lin Park, Mia Chen, and 2 more."),
    ).toBeInTheDocument();
  });

  it("says when requiring two-factor locks nobody out, and when that couldn't be checked", async () => {
    signedIn({ session: whoAmI({ totp_enabled: true }) });
    serveSecurity(security());
    without2fa([]);
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("switch", { name: "Require two-factor authentication" }));
    let confirm = await screen.findByRole("alertdialog", { name: "Require two-factor authentication?" });
    expect(await within(confirm).findByText("Every active member has it or signs in through single sign-on.")).toBeInTheDocument();
    await user.click(within(confirm).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
    queryClient.removeQueries({ queryKey: ["orgs", ORG, "security", "members-without-2fa"] });
    on("GET", WITHOUT_2FA, apiError(503, "unavailable", "Kaeso cannot reach its database right now; try again shortly."));
    await user.click(screen.getByRole("switch", { name: "Require two-factor authentication" }));
    confirm = await screen.findByRole("alertdialog", { name: "Require two-factor authentication?" });
    expect(
      await within(confirm).findByText("Kaeso couldn't check who would be locked out; members without it can't open the organization."),
    ).toBeInTheDocument();
  });

  it("stops requiring two-factor straight away", async () => {
    signedIn({ session: whoAmI({ totp_enabled: true }) });
    serveSecurity(security({ require_2fa: true }));
    on("PUT", "orgs/:org/security/require-2fa", security({ require_2fa: false }));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("switch", { name: "Require two-factor authentication" }));
    expect(await notifications().findByText("Two-factor authentication is no longer required")).toBeInTheDocument();
    expect(requests("PUT", "orgs/:org/security/require-2fa").map((r) => r.body)).toEqual([{ enabled: false }]);
  });

  it("asks before requiring single sign-on and closes when dismissed", async () => {
    signedIn();
    serveSecurity(security({ sso: sso() }));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("switch", { name: "Require single sign-on" }));
    const confirm = await screen.findByRole("alertdialog", { name: "Require single sign-on?" });
    await user.click(within(confirm).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
    expect(requests("PUT", "orgs/:org/security/require-sso")).toHaveLength(0);
  });
});

describe("maximum key lifetime", () => {
  it("sets a limit of 90 days when No limit is turned off", async () => {
    signedIn();
    serveSecurity(security());
    on("PUT", "orgs/:org/security/key-policy", security({ max_key_lifetime_days: 90 }));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("switch", { name: "Unlimited key lifetime" }));
    expect(await notifications().findByText("Key lifetime saved")).toBeInTheDocument();
    expect(requests("PUT", "orgs/:org/security/key-policy").map((r) => r.body)).toEqual([{ max_key_lifetime_days: 90 }]);
  });

  it("changes the limit in whole days", async () => {
    signedIn();
    serveSecurity(security({ max_key_lifetime_days: 30 }));
    on("PUT", "orgs/:org/security/key-policy", security({ max_key_lifetime_days: 60 }));
    const { user } = await renderApp(PATH);
    expect(await screen.findByText("New keys expire within 30 days; projects can set less.")).toBeInTheDocument();
    const days = screen.getByRole("spinbutton", { name: "Maximum key lifetime" });
    expect(days).toHaveValue("30");
    expect(screen.getByText("New keys only; existing keys keep their expiry.")).toBeInTheDocument();
    const save = () => screen.getByRole("button", { name: "Save" });
    expect(screen.queryByRole("button", { name: "Save" })).not.toBeInTheDocument();
    await user.clear(days);
    await hoverReason(user, save(), "Enter a number of days");
    await user.type(days, "0");
    await hoverReason(user, save(), "Enter whole days, at least 1");
    await user.clear(days);
    await user.type(days, "60");
    await user.click(save());
    expect(await notifications().findByText("Key lifetime saved")).toBeInTheDocument();
    expect(requests("PUT", "orgs/:org/security/key-policy").map((r) => r.body)).toEqual([{ max_key_lifetime_days: 60 }]);
  });

  it("forgets a number that wasn't saved when the limit is turned off and on again", async () => {
    signedIn();
    let current = security({ max_key_lifetime_days: 30 });
    on("GET", "orgs/:org/security", () => current);
    on("PUT", "orgs/:org/security/key-policy", ({ body }: { body: { max_key_lifetime_days: number | null } }) => (current = security(body)));
    const { user } = await renderApp(PATH);
    const field = () => screen.queryByRole("spinbutton", { name: "Maximum key lifetime" });
    await waitFor(() => expect(field()).toHaveValue("30"));
    await user.clear(field() as HTMLElement);
    await user.type(field() as HTMLElement, "45");
    await user.click(screen.getByRole("switch", { name: "Unlimited key lifetime" }));
    await waitFor(() => expect(field()).not.toBeInTheDocument());
    await user.click(screen.getByRole("switch", { name: "Unlimited key lifetime" }));
    await waitFor(() => expect(field()).toHaveValue("90"));
    expect(screen.queryByRole("button", { name: "Save" })).not.toBeInTheDocument();
  });

  it("removes the limit", async () => {
    signedIn();
    serveSecurity(security({ max_key_lifetime_days: 1 }));
    on("PUT", "orgs/:org/security/key-policy", security({ max_key_lifetime_days: null }));
    const { user } = await renderApp(PATH);
    expect(await screen.findByText("New keys expire within 1 day; projects can set less.")).toBeInTheDocument();
    await user.click(screen.getByRole("switch", { name: "Unlimited key lifetime" }));
    expect(await notifications().findByText("Key lifetime saved")).toBeInTheDocument();
    expect(requests("PUT", "orgs/:org/security/key-policy").map((r) => r.body)).toEqual([{ max_key_lifetime_days: null }]);
  });
});

describe("allowed networks", () => {
  const PUT = "orgs/:org/security/allowed-networks";
  const networksField = () => screen.getByRole("textbox", { name: "Networks" });

  it("says keys work from everywhere until a list is saved", async () => {
    signedIn();
    serveSecurity(security());
    on("GET", "me/address", { address: "203.0.113.7" });
    on("PUT", PUT, security({ allowed_networks: ["203.0.113.0/24", "2001:db8::/32"] }));
    const { user } = await renderApp(PATH);
    expect(await screen.findByText("API keys work from every address; sign-ins aren't checked.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Edit allowed networks" }));
    await user.type(networksField(), "203.0.113.0/24\n2001:db8::/32");
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(await notifications().findByText("Allowed networks saved")).toBeInTheDocument();
    expect(requests("PUT", PUT).map((r) => r.body)).toEqual([{ allowed_networks: ["203.0.113.0/24", "2001:db8::/32"] }]);
  });

  it("refuses an entry that isn't a network", async () => {
    signedIn();
    serveSecurity(security());
    on("GET", "me/address", { address: "203.0.113.7" });
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Edit allowed networks" }));
    await user.type(networksField(), "office");
    await waitFor(() =>
      expect(networksField()).toHaveAccessibleDescription(expect.stringMatching(/office\s+is not a network; write one such as\s+203\.0\.113\.0\/24\s*\./)),
    );
    expect(screen.getByText("office", { selector: "code" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Save" })).toBeDisabled();
  });

  it("warns before saving a list that leaves the person's own address out", async () => {
    signedIn();
    serveSecurity(security({ allowed_networks: ["203.0.113.0/24"] }));
    on("GET", "me/address", { address: "::ffff:203.0.113.7" });
    on("PUT", PUT, security({ allowed_networks: ["198.51.100.0/24"] }));
    const { user } = await renderApp(PATH);
    expect(await screen.findByText("203.0.113.0/24")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Edit allowed networks" }));
    await user.clear(networksField());
    await user.type(networksField(), "198.51.100.0/24");
    await waitFor(() => expect(requests("GET", "me/address")).toHaveLength(1));
    await user.click(screen.getByRole("button", { name: "Save" }));
    const dialog = await screen.findByRole("alertdialog", { name: "Save a list without your address?" });
    expect(dialog).toHaveTextContent("Your address ::ffff:203.0.113.7 isn't in this list, so API keys you use from here stop working.");
    expect(requests("PUT", PUT)).toHaveLength(0);
    await user.click(within(dialog).getByRole("button", { name: "Save anyway" }));
    expect(await notifications().findByText("Allowed networks saved")).toBeInTheDocument();
    expect(requests("PUT", PUT).map((r) => r.body)).toEqual([{ allowed_networks: ["198.51.100.0/24"] }]);
  });

  it("only shows the list to someone who can't set it", async () => {
    withRights(["org.view"], { role: "admin" });
    serveSecurity(security({ allowed_networks: ["203.0.113.0/24"] }));
    await renderApp(PATH);
    expect(await screen.findByText("203.0.113.0/24")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Edit allowed networks" })).not.toBeInTheDocument();
  });
});

describe("SAML single sign-on", () => {
  const DAY = 86_400_000;
  const inDays = (days: number) => new Date(Date.now() + days * DAY).toISOString();

  it("shows a SAML connection with its metadata, certificates, attributes and addresses", async () => {
    signedIn();
    serveSecurity(
      security({
        sso: samlSso({
          saml: saml({ email_attribute: "mail", groups_attribute: "memberOf", idp_initiated: true, name_id_format: "persistent" }),
        }),
      }),
    );
    await renderApp(PATH);
    expect(await screen.findByText("https://sts.northwind.test/tenant")).toBeInTheDocument();
    expect(screen.getByText("SAML 2.0")).toBeInTheDocument();
    expect(screen.getByText("https://login.northwind.test/saml/metadata")).toBeInTheDocument();
    expect(screen.getByText("https://login.northwind.test/saml/sso")).toBeInTheDocument();
    expect(screen.getByText(/^Last read .+; read again every six hours\.$/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Copy metadata URL" })).toBeInTheDocument();
    expect(screen.getByText("3F:A2:C4:E1:B7:D9:A0:F5:8C:6E:2D:1B:4A:7F:9C:03:E5:D8:B2:A6:F1:C4:E7:D0:A3:B9:C5:F8:E2:D1:A4:B7")).toBeInTheDocument();
    expect(screen.getByText(/^Expires on /)).toBeInTheDocument();
    expect(screen.getByText("Asks for a persistent id that never changes.")).toBeInTheDocument();
    expect(screen.getByText("From the attribute mail.")).toBeInTheDocument();
    expect(screen.getByText("From the attribute displayName.")).toBeInTheDocument();
    expect(screen.getByText("From the attribute memberOf.")).toBeInTheDocument();
    expect(screen.getByText("Allowed from its app launcher.")).toBeInTheDocument();
    expect(screen.getByText("https://console.northwind.test/platform/v1/auth/saml/org_northwind/acs")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Copy ACS URL" })).toBeInTheDocument();
    expect(screen.getByText("https://console.northwind.test/platform/v1/auth/saml/org_northwind/metadata")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Copy entity id" })).toBeInTheDocument();
    expect(screen.queryByText("Client id")).not.toBeInTheDocument();
    expect(screen.queryByText("Key id")).not.toBeInTheDocument();
    expect(screen.queryByText("Email addresses")).not.toBeInTheDocument();
    expect(screen.queryByText("Redirect URL")).not.toBeInTheDocument();
  });

  it("says what a pasted connection without attributes reads, and which certificates need a look", async () => {
    signedIn();
    serveSecurity(
      security({
        sso: samlSso({
          saml: saml({
            metadata_url: null,
            metadata_read_at: null,
            name_attribute: null,
            name_id_format: "unspecified",
            certificates: [
              samlCertificate({ sha256: "aa".repeat(32), not_after: inDays(-2) }),
              samlCertificate({ sha256: "bb".repeat(32), not_after: inDays(10) }),
              samlCertificate({ sha256: "cc".repeat(32), not_after: null }),
            ],
          }),
        }),
      }),
    );
    await renderApp(PATH);
    expect(await screen.findByText("Pasted; paste it again when the certificate changes.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /\/saml\/metadata$/ })).toBeNull();
    expect(screen.getByText("Takes the format the provider sends.")).toBeInTheDocument();
    expect(screen.getByText("The name id is the address.")).toBeInTheDocument();
    expect(screen.getByText("Not read; people set their own name.")).toBeInTheDocument();
    expect(screen.getByText("From the attribute the groups claim names.")).toBeInTheDocument();
    expect(screen.getByText("Off; sign-in starts on Kaeso's sign-in page.")).toBeInTheDocument();
    expect(screen.getByText(/^Expired on /)).toBeInTheDocument();
    expect(screen.getByText("No expiry date given.")).toBeInTheDocument();
    const expired = screen.getByText("Expired");
    const soon = screen.getByText("Expires soon");
    expect(expired).toHaveClass("bg-fill-over-2");
    expect(soon).toHaveClass("bg-fill-over-2");
  });

  it("flags a certificate about to expire when no other one outlives it", async () => {
    signedIn();
    serveSecurity(
      security({
        sso: samlSso({ saml: saml({ name_id_format: "email", metadata_read_at: null, certificates: [samlCertificate({ not_after: inDays(5) })] }) }),
      }),
    );
    await renderApp(PATH);
    expect(await screen.findByText("Expires soon")).toHaveClass("bg-warning-tint");
    expect(screen.getByText("Asks for the email address.")).toBeInTheDocument();
    expect(screen.getByText("Read from its address every six hours.")).toBeInTheDocument();
  });

  it("flags an expired certificate when it is the only one", async () => {
    signedIn();
    serveSecurity(security({ sso: samlSso({ saml: saml({ certificates: [samlCertificate({ not_after: inDays(-1) })] }) }) }));
    await renderApp(PATH);
    expect(await screen.findByText("Expired")).toHaveClass("bg-danger-tint");
  });

  it("connects over SAML from a metadata address", async () => {
    signedIn();
    serveSecurity(security());
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Connect an identity provider" }));
    const dialog = await screen.findByRole("dialog", { name: "Connect an identity provider" });
    const next = () => within(dialog).getByRole("button", { name: "Continue" });
    await user.click(within(dialog).getByRole("radio", { name: "SAML 2.0" }));
    expect(within(dialog).getByText("Create a SAML app at your provider with these two addresses, then copy its metadata.")).toBeInTheDocument();
    expect(within(dialog).getByText("https://console.northwind.test/platform/v1/auth/saml/org_northwind/acs")).toBeInTheDocument();
    expect(within(dialog).getByText("https://console.northwind.test/platform/v1/auth/saml/org_northwind/metadata")).toBeInTheDocument();
    expect(within(dialog).queryByRole("textbox", { name: "Issuer URL" })).not.toBeInTheDocument();
    await user.click(next());
    expect(await within(dialog).findByText("From an address, Kaeso follows certificate changes; pasted XML stays as it is.")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("radio", { name: "Pasted XML" }));
    await hoverReason(user, next(), "Paste the provider's metadata XML");
    await user.click(within(dialog).getByRole("radio", { name: "An address" }));
    await hoverReason(user, next(), "Enter the metadata URL");
    const address = within(dialog).getByRole("textbox", { name: "Metadata URL" });
    await fill(user, address, "idp.example.com/metadata");
    await hoverReason(user, next(), "The metadata URL is a URL, like https://idp.example.com/metadata");
    await user.clear(address);
    await fill(user, address, " https://idp.example.com/saml/metadata ");
    await user.click(next());
    expect(await within(dialog).findByText("Which values name the person?")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("combobox", { name: "Name id format" }));
    await user.click(await screen.findByRole("option", { name: /Persistent id/ }));
    await hoverReason(user, next(), "A persistent id isn't an address; name the email attribute");
    await fill(user, within(dialog).getByRole("textbox", { name: "Email attribute" }), " email ");
    await fill(user, within(dialog).getByRole("textbox", { name: "Name attribute" }), "displayName");
    await fill(user, within(dialog).getByRole("textbox", { name: "Groups attribute" }), "groups");
    await user.click(next());
    await fill(user, await within(dialog).findByRole("textbox", { name: "Email domains" }), "example.com");
    await user.click(next());
    await user.click(await within(dialog).findByRole("button", { name: "Continue" }));
    expect(await within(dialog).findByText("How does the sign-in page offer it?")).toBeInTheDocument();
    expect(within(dialog).queryByRole("switch", { name: "Require verified addresses" })).not.toBeInTheDocument();
    const launcher = within(dialog).getByRole("switch", { name: "Allow sign-in from the provider's app launcher" });
    expect(launcher).not.toBeChecked();
    await user.click(launcher);
    await user.click(within(dialog).getByRole("button", { name: "Connect" }));
    expect(await notifications().findByText("Identity provider connected")).toBeInTheDocument();
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Connect an identity provider" })).not.toBeInTheDocument());
    expect(requests("PUT", "orgs/:org/security/sso").map((r) => r.body)).toEqual([
      {
        protocol: "saml",
        domains: ["example.com"],
        default_role: null,
        name: "",
        auto_redirect: false,
        saml: {
          metadata_url: "https://idp.example.com/saml/metadata",
          name_id_format: "persistent",
          email_attribute: "email",
          name_attribute: "displayName",
          groups_attribute: "groups",
          idp_initiated: true,
        },
      },
    ]);
    expect(await screen.findByText("SAML 2.0")).toBeInTheDocument();
  });

  it("keeps the stored metadata when editing, or takes pasted XML", async () => {
    signedIn();
    serveSecurity(security({ sso: samlSso() }));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Edit" }));
    const dialog = await screen.findByRole("dialog", { name: "Edit single sign-on" });
    const next = () => within(dialog).getByRole("button", { name: "Continue" });
    expect(within(dialog).getByRole("radio", { name: "SAML 2.0" })).toBeChecked();
    await user.click(next());
    expect(await within(dialog).findByText("Leave it empty to keep the stored metadata; an address is read again on save.")).toBeInTheDocument();
    const address = within(dialog).getByRole("textbox", { name: "Metadata URL" });
    expect(address).toHaveValue("https://login.northwind.test/saml/metadata");
    await user.clear(address);
    expect(next()).not.toHaveAttribute("aria-disabled", "true");
    await user.click(within(dialog).getByRole("radio", { name: "Pasted XML" }));
    await fill(user, within(dialog).getByRole("textbox", { name: "Metadata XML" }), "<md:EntityDescriptor/>");
    await user.click(next());
    expect(await within(dialog).findByRole("textbox", { name: "Name attribute" })).toHaveValue("displayName");
    await user.click(next());
    await user.click(await within(dialog).findByRole("button", { name: "Continue" }));
    await user.click(await within(dialog).findByRole("button", { name: "Continue" }));
    await user.click(await within(dialog).findByRole("button", { name: "Save" }));
    expect(await notifications().findByText("Single sign-on saved")).toBeInTheDocument();
    expect(requests("PUT", "orgs/:org/security/sso").map((r) => (r.body as SsoBody).saml)).toEqual([
      {
        metadata_xml: "<md:EntityDescriptor/>",
        name_id_format: "email",
        email_attribute: "",
        name_attribute: "displayName",
        groups_attribute: "",
        idp_initiated: false,
      },
    ]);
  });

  it("opens a pasted connection on pasted XML, which may stay empty to keep it", async () => {
    signedIn();
    serveSecurity(security({ sso: samlSso({ saml: saml({ metadata_url: null, metadata_read_at: null }) }) }));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Edit" }));
    const dialog = await screen.findByRole("dialog", { name: "Edit single sign-on" });
    await user.click(within(dialog).getByRole("button", { name: "Continue" }));
    expect(await within(dialog).findByRole("radio", { name: "Pasted XML" })).toBeChecked();
    expect(within(dialog).getByRole("textbox", { name: "Metadata XML" })).toHaveValue("");
    expect(within(dialog).getByRole("button", { name: "Continue" })).not.toHaveAttribute("aria-disabled", "true");
  });

  it("says that switching the protocol replaces the connection", async () => {
    signedIn();
    serveSecurity(security({ sso: samlSso() }));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Edit" }));
    const dialog = await screen.findByRole("dialog", { name: "Edit single sign-on" });
    await user.click(within(dialog).getByRole("radio", { name: "OpenID Connect" }));
    expect(within(dialog).getByText("Saving replaces the connection and ends the sessions it signed in.")).toBeInTheDocument();
    expect(within(dialog).getByRole("textbox", { name: "Issuer URL" })).toHaveValue("");
    await fill(user, within(dialog).getByRole("textbox", { name: "Issuer URL" }), "https://login.example.com");
    await user.click(within(dialog).getByRole("button", { name: "Continue" }));
    await fill(user, await within(dialog).findByRole("textbox", { name: "Client id" }), "app-1");
    await hoverReason(user, within(dialog).getByRole("button", { name: "Continue" }), "Enter the client secret");
  });
});

describe("the redirect URL of an OpenID Connect connection", () => {
  const shared = () => security({ sso: sso({ own_redirect: false, redirect_url: SHARED_REDIRECT }) });

  it("moves a connection from the shared address to the organization's own through the provider", async () => {
    signedIn();
    const assign = vi.spyOn(window.location, "assign").mockImplementation(() => undefined);
    serveSecurity(shared());
    on("POST", "orgs/:org/security/sso/own-redirect", { authorization_url: "https://login.northwind.test/authorize?state=s" });
    const { user } = await renderApp(PATH);
    expect(await screen.findByText("Every organization shares it; switch to your own.")).toBeInTheDocument();
    expect(screen.getByText(SHARED_REDIRECT)).toBeInTheDocument();
    expect(screen.getByText("Your own redirect URL")).toBeInTheDocument();
    expect(screen.getByText("Add it at the provider, then switch to it.")).toBeInTheDocument();
    expect(screen.getByText(OWN_REDIRECT)).toBeInTheDocument();
    const writeText = vi.spyOn(navigator.clipboard, "writeText");
    await user.click(screen.getByRole("button", { name: "Copy redirect URL" }));
    await user.click(screen.getByRole("button", { name: "Copy your own redirect URL" }));
    expect(writeText.mock.calls.map(([text]) => text)).toEqual([SHARED_REDIRECT, OWN_REDIRECT]);
    await user.click(screen.getByRole("button", { name: "Switch" }));
    await waitFor(() => expect(assign).toHaveBeenCalledWith("https://login.northwind.test/authorize?state=s"));
    expect(requests("POST", "orgs/:org/security/sso/own-redirect")[0]?.body).toEqual({ next: PATH });
  });

  it("keeps the shared address for the same app and shows the own one for another", async () => {
    signedIn();
    serveSecurity(shared());
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Edit" }));
    const dialog = await screen.findByRole("dialog");
    const moved = "Another issuer or client id uses your own redirect URL; register this one.";
    expect(within(dialog).getByText(SHARED_REDIRECT)).toBeInTheDocument();
    expect(within(dialog).queryByText(OWN_REDIRECT)).not.toBeInTheDocument();
    const issuer = within(dialog).getByRole("textbox", { name: "Issuer URL" });
    await user.clear(issuer);
    await fill(user, issuer, "https://login.other.test");
    expect(within(dialog).getAllByText(OWN_REDIRECT).length).toBeGreaterThan(0);
    expect(within(dialog).getAllByText(moved).length).toBeGreaterThan(0);
    await user.clear(issuer);
    await fill(user, issuer, "https://login.northwind.test/");
    expect(within(dialog).getByText(SHARED_REDIRECT)).toBeInTheDocument();
    expect(within(dialog).queryByText(moved)).not.toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Continue" }));
    const client = await within(dialog).findByRole("textbox", { name: "Client id" });
    expect(within(dialog).queryByText(OWN_REDIRECT)).not.toBeInTheDocument();
    await user.clear(client);
    await fill(user, client, "client-456");
    expect(within(dialog).getAllByText(OWN_REDIRECT).length).toBeGreaterThan(0);
    expect(within(dialog).getAllByText(moved).length).toBeGreaterThan(0);
  });

  it("shows the own address without the switch to people who can't manage single sign-on", async () => {
    withRights(["org.view"], { role: "admin" });
    serveSecurity(shared());
    await renderApp(PATH);
    expect(await screen.findByText(OWN_REDIRECT)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Switch" })).not.toBeInTheDocument();
  });

  it("has nothing to switch once the connection uses its own address", async () => {
    signedIn();
    serveSecurity(security({ sso: sso() }));
    await renderApp(PATH);
    expect(await screen.findByText("Register it at the provider as the sign-in callback.")).toBeInTheDocument();
    expect(screen.getByText(OWN_REDIRECT)).toBeInTheDocument();
    expect(screen.queryByText("Your own redirect URL")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Switch" })).not.toBeInTheDocument();
  });

  it("says so when the provider brought the browser back to the new address", async () => {
    signedIn();
    serveSecurity(security({ sso: sso() }));
    await renderApp(`${PATH}#sso_redirect=own`);
    expect(await notifications().findByText("Single sign-on now uses your own redirect URL")).toBeInTheDocument();
    expect(window.location.hash).toBe("");
  });
});
