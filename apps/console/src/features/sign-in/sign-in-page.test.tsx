import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ORG, signedIn, signedOut } from "~/test/fixtures";
import { emailSent, methods, signedInReply, ssoStart, totpRequired } from "~/test/fixtures/public";
import { apiError, json, on, requests } from "~/test/network";
import { renderApp } from "~/test/render";
import { queryClient } from "~/query";
import { expectDisabledBecause } from "~/test/disabled";

const UNNAMED_PROVIDER = { org: ORG, org_name: "Northwind Labs", name: null, auto_redirect: false };

const notifications = async () => within(await screen.findByRole("region", { name: "Notifications" }));

async function atMethods(path: string, offered = methods()) {
  signedOut();
  on("GET", "auth/methods", methods({ sign_up: offered.sign_up }));
  on("POST", "auth/methods", offered);
  const view = await renderApp(path);
  await view.user.type(await screen.findByRole("textbox", { name: "Email" }), "  ada@example.com ");
  await view.user.click(screen.getByRole("button", { name: "Continue" }));
  await screen.findByRole("button", { name: "Use another email" });
  return view;
}

afterEach(() => {
  vi.restoreAllMocks();
});

describe("an install without a user", () => {
  it("leads to setting it up instead of asking for an account nobody has", async () => {
    signedOut();
    on("GET", "auth/methods", methods({ set_up: false }));
    const { router } = await renderApp("/");
    expect(await screen.findByText("This page needs the setup link")).toBeInTheDocument();
    expect(router.state.location.pathname).toBe("/setup");
    expect(screen.queryByRole("textbox", { name: "Email" })).not.toBeInTheDocument();
  });
});

describe("the email step", () => {
  it("shows the wordmark in the page's corner", async () => {
    await atMethods("/sign-in");
    expect(screen.getByRole("img", { name: "Kaeso" })).toBeInTheDocument();
  });

  it("labels every field with visible text, not a placeholder", async () => {
    const { user } = await atMethods("/sign-in");
    const password = screen.getByLabelText("Password");
    expect(password).not.toHaveAttribute("placeholder");
    expect(screen.getByText("Password", { selector: "label" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Use another email" }));
    const email = await screen.findByRole("textbox", { name: "Email" });
    expect(email).not.toHaveAttribute("placeholder");
    expect(screen.getByText("Email", { selector: "label" })).toBeInTheDocument();
  });

  it("offers no link by email where the install sends none, and says who has one instead", async () => {
    const quiet = methods({ magic_link: false, sends_email: false });
    const { user } = await atMethods("/sign-in", quiet);
    expect(screen.queryByRole("button", { name: "Email me a sign-in link" })).not.toBeInTheDocument();
    on("GET", "auth/methods", quiet);
    queryClient.clear();
    await user.click(screen.getByRole("link", { name: "Forgot your password?" }));
    expect(await screen.findByText("This install sends no email. Ask its operator for a link to set a new password.")).toBeInTheDocument();
    expect(screen.getByText((_, el) => el?.tagName === "CODE" && el.textContent === "kaeso-instance user password-link")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Email me a link" })).not.toBeInTheDocument();
  });

  it("asks the gateway which methods the address has", async () => {
    await atMethods("/sign-in");
    expectDisabledBecause(screen.getByRole("button", { name: "Sign in" }), "Enter your password");
    fireEvent.submit(screen.getByLabelText("Password").closest("form") as HTMLFormElement);
    expect(requests("POST", "auth/password")).toHaveLength(0);
    expect(requests("POST", "auth/methods").map((r) => r.body)).toEqual([{ email: "ada@example.com" }]);
    expect(screen.getByLabelText("Password")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Email me a sign-in link" })).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Forgot your password?" })).toHaveAttribute("href", "/auth/password-reset");
    expect(screen.queryByRole("button", { name: "Continue with SSO" })).not.toBeInTheDocument();
  });

  it("gives the links under the form a hit area a finger can reach on a phone", async () => {
    await atMethods("/sign-in");
    expect(screen.getByRole("link", { name: "Forgot your password?" })).toHaveClass("tap-target");
    expect(screen.getByRole("button", { name: "Use another email" })).toHaveClass("tap-target");
  });

  it("offers to create an account when the install allows it", async () => {
    signedOut();
    on("GET", "auth/methods", methods({ sign_up: true }));
    await renderApp("/sign-in");
    expect(await screen.findByRole("link", { name: "Create an account" })).toHaveAttribute("href", "/sign-up");
    expect(screen.getByRole("link", { name: "Create an account" })).toHaveClass("tap-target");
  });

  it("draws the title, the form and the sign-up line in one frame, however late the install's methods arrive", async () => {
    signedOut();
    let answer: (value: unknown) => void = () => undefined;
    const late = new Promise((resolve) => (answer = resolve));
    on("GET", "auth/methods", () => late);
    const drawn = renderApp("/sign-in");
    await waitFor(() => expect(requests("GET", "auth/methods")).toHaveLength(1));
    expect(screen.queryByRole("heading", { name: "Sign in" })).not.toBeInTheDocument();
    answer(methods({ sign_up: true }));
    await drawn;
    await screen.findByRole("heading", { name: "Sign in" });
    expect(screen.getByRole("textbox", { name: "Email" })).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Create an account" })).toBeInTheDocument();
  });

  it("keeps account creation out of sight on an install by invitation", async () => {
    signedOut();
    on("GET", "auth/methods", methods({ sign_up: false }));
    const { user } = await renderApp("/sign-in");
    await screen.findByRole("textbox", { name: "Email" });
    await waitFor(() => expect(requests("GET", "auth/methods")).toHaveLength(1));
    expect(screen.queryByRole("link", { name: "Create an account" })).not.toBeInTheDocument();
    expectDisabledBecause(screen.getByRole("button", { name: "Continue" }), "Enter your email address");
    await user.type(screen.getByRole("textbox", { name: "Email" }), "{Enter}");
    expect(requests("POST", "auth/methods")).toHaveLength(0);
  });

  it("says when the gateway can't be reached", async () => {
    signedOut();
    on("GET", "auth/methods", methods());
    on("POST", "auth/methods", () => {
      throw new TypeError("Failed to fetch");
    });
    const { user } = await renderApp("/sign-in");
    await user.type(await screen.findByRole("textbox", { name: "Email" }), "ada@example.com");
    await user.click(screen.getByRole("button", { name: "Continue" }));
    expect(await (await notifications()).findByText("Can't reach the gateway; try again.")).toBeInTheDocument();
    expect(screen.getByRole("textbox", { name: "Email" })).toHaveValue("ada@example.com");
  });

  it("still asks for the address when the install's methods can't load", async () => {
    signedOut();
    on("GET", "auth/methods", () => {
      throw new TypeError("Failed to fetch");
    });
    await renderApp("/sign-in");
    expect(await screen.findByRole("textbox", { name: "Email" })).toBeInTheDocument();
  });

  it("asks to try again when the gateway's answer can't be read", async () => {
    signedOut();
    on("GET", "auth/methods", methods());
    on("POST", "auth/methods", () => new Response("{", { status: 200, headers: { "content-type": "application/json" } }));
    const { user } = await renderApp("/sign-in");
    await user.type(await screen.findByRole("textbox", { name: "Email" }), "ada@example.com{Enter}");
    expect(await (await notifications()).findByText("Can't reach the gateway; try again.")).toBeInTheDocument();
    expect(screen.getByRole("textbox", { name: "Email" })).toHaveValue("ada@example.com");
  });

  it("goes back to the email field with the address it used", async () => {
    const { user } = await atMethods("/sign-in");
    expect(screen.getByText("ada@example.com")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Use another email" }));
    expect(await screen.findByRole("textbox", { name: "Email" })).toHaveValue("ada@example.com");
  });
});

describe("a read-only demo", () => {
  const demoMethods = () => methods({ demo: true, password: false, magic_link: false });

  it("signs a visitor straight in and opens the page they came for", async () => {
    signedOut();
    on("GET", "auth/methods", demoMethods());
    on("POST", "auth/demo", () => {
      signedIn();
      return signedInReply();
    });
    await renderApp(`/sign-in?next=/orgs/${ORG}`);
    await waitFor(() => expect(window.location.pathname).toMatch(new RegExp(`^/orgs/${ORG}`)));
    expect(await screen.findByRole("heading", { name: "Overview", level: 1 })).toBeInTheDocument();
    expect(requests("POST", "auth/demo")).toHaveLength(1);
    expect(screen.queryByRole("textbox", { name: "Email" })).toBeNull();
  });

  it("leaves someone who just signed out on the demo's page until they enter again", async () => {
    signedOut();
    on("GET", "auth/methods", demoMethods());
    on("POST", "auth/demo", () => {
      signedIn();
      return signedInReply();
    });
    const { user } = await renderApp("/sign-in?done=signed-out");
    expect(await screen.findByRole("heading", { name: "Kaeso demo" })).toBeInTheDocument();
    expect(screen.getByText("A read-only console with sample data; install Kaeso to connect your own providers.")).toBeInTheDocument();
    expect(await (await notifications()).findByText("You're signed out")).toBeInTheDocument();
    expect(requests("POST", "auth/demo")).toHaveLength(0);
    await user.click(screen.getByRole("button", { name: "Explore the demo" }));
    await waitFor(() => expect(window.location.pathname).toMatch(new RegExp(`^/orgs/${ORG}`)));
    expect(requests("POST", "auth/demo")).toHaveLength(1);
  });

  it("offers the button again when entering fails", async () => {
    signedOut();
    on("GET", "auth/methods", demoMethods());
    on("POST", "auth/demo", apiError(429, "rate_limited", "Too many sign-ins from this address; try again in a minute."));
    await renderApp("/sign-in");
    expect(await (await notifications()).findByText("Too many sign-ins from this address; try again in a minute.")).toBeInTheDocument();
    expect(await screen.findByRole("button", { name: "Explore the demo" })).toBeEnabled();
    expect(window.location.pathname).toBe("/sign-in");
  });
});

describe("the operator's legal pages", () => {
  const legal = { imprint_url: "https://example.com/imprint", privacy_url: "https://example.com/privacy" };

  it("are linked at the foot of the demo's sign-in page when the install sets them", async () => {
    signedOut();
    on("GET", "auth/methods", methods({ demo: true, password: false, magic_link: false, legal }));
    await renderApp("/sign-in?done=signed-out");
    expect(await screen.findByRole("heading", { name: "Kaeso demo" })).toBeInTheDocument();
    const links = await screen.findByRole("navigation", { name: "Legal" });
    expect(within(links).getByRole("link", { name: /^Legal notice/ })).toHaveAttribute("href", legal.imprint_url);
    expect(within(links).getByRole("link", { name: /^Privacy/ })).toHaveAttribute("href", legal.privacy_url);
  });

  it("link only the page that is set", async () => {
    signedOut();
    on("GET", "auth/methods", methods({ legal: { imprint_url: null, privacy_url: legal.privacy_url } }));
    await renderApp("/sign-in");
    const links = await screen.findByRole("navigation", { name: "Legal" });
    expect(
      within(links)
        .getAllByRole("link")
        .map((l) => l.getAttribute("href")),
    ).toEqual([legal.privacy_url]);
  });

  it("are linked in the page's language", async () => {
    signedOut();
    on("GET", "auth/methods", methods({ legal }));
    await renderApp("/sign-in", { locale: "de" });
    const links = await screen.findByRole("navigation", { name: "Rechtliches" });
    expect(within(links).getByRole("link", { name: /^Impressum/ })).toHaveAttribute("href", legal.imprint_url);
    expect(within(links).getByRole("link", { name: /^Datenschutz/ })).toHaveAttribute("href", legal.privacy_url);
  });

  it.each([
    ["Sign in", false],
    ["Kaeso demo", true],
  ])("are not linked on %s when the install sets none", async (heading, demo) => {
    signedOut();
    on("GET", "auth/methods", methods({ demo }));
    await renderApp("/sign-in");
    expect(await screen.findByRole("heading", { name: heading })).toBeInTheDocument();
    expect(screen.queryByRole("navigation", { name: "Legal" })).toBeNull();
    expect(screen.queryByRole("link", { name: /Legal notice|Privacy/ })).toBeNull();
  });
});

describe("signing in with a password", () => {
  it("signs in and opens the page the person came for", async () => {
    const { user } = await atMethods(`/sign-in?next=/orgs/${ORG}`);
    on("POST", "auth/password", () => {
      signedIn();
      return signedInReply();
    });
    await user.type(screen.getByLabelText("Password"), "correct horse battery");
    await user.click(screen.getByRole("button", { name: "Sign in" }));
    await waitFor(() => expect(window.location.pathname).toMatch(new RegExp(`^/orgs/${ORG}`)));
    expect(requests("POST", "auth/password").map((r) => r.body)).toEqual([{ email: "ada@example.com", password: "correct horse battery" }]);
  });

  it("ignores a next address on another site", async () => {
    const { user } = await atMethods("/sign-in?next=//elsewhere.test/steal");
    on("POST", "auth/password", () => {
      signedIn();
      return signedInReply();
    });
    await user.type(screen.getByLabelText("Password"), "correct horse battery");
    await user.click(screen.getByRole("button", { name: "Sign in" }));
    await waitFor(() => expect(window.location.pathname).toMatch(new RegExp(`^/orgs/${ORG}`)));
    expect(window.location.host).toBe("localhost:3000");
  });

  it("shows the gateway's refusal under the password and selects it to retype", async () => {
    const { user } = await atMethods("/sign-in");
    on("POST", "auth/password", apiError(401, "authentication", "That email and password don't match."));
    const field = screen.getByLabelText("Password");
    await user.type(field, "wrong one");
    await user.keyboard("{Enter}");
    await waitFor(() => expect(field).toHaveAttribute("aria-invalid", "true"));
    expect(field).toHaveAccessibleDescription("That email and password don't match.");
    expect(screen.getByText("That email and password don't match.")).toBeVisible();
    expect(within(await screen.findByRole("region", { name: "Notifications" })).queryByText("That email and password don't match.")).not.toBeInTheDocument();
    await waitFor(() => expect(field).toHaveFocus());
    expect(window.location.pathname).toBe("/sign-in");
    await user.type(field, "x");
    expect(field).not.toHaveAttribute("aria-invalid");
    expect(screen.queryByText("That email and password don't match.")).not.toBeInTheDocument();
  });

  it("keeps a failure that isn't about the password in a notification", async () => {
    const { user } = await atMethods("/sign-in");
    on("POST", "auth/password", apiError(503, "unavailable", "The gateway is starting; try again in a moment."));
    const field = screen.getByLabelText("Password");
    await user.type(field, "correct horse battery{Enter}");
    expect(await (await notifications()).findByText("The gateway is starting; try again in a moment.")).toBeInTheDocument();
    expect(field).not.toHaveAttribute("aria-invalid");
  });

  it("carries the address into the password reset", async () => {
    const { user } = await atMethods("/sign-in");
    await user.click(screen.getByRole("link", { name: "Forgot your password?" }));
    expect(await screen.findByRole("heading", { name: "Reset your password", level: 1 })).toBeInTheDocument();
    expect(screen.getByRole("textbox", { name: "Email" })).toHaveValue("ada@example.com");
  });

  it("draws what leads away and what happens here alike, in the sentence's own letters", async () => {
    await atMethods("/sign-in", methods({ sign_up: true }));
    const alike = [
      screen.getByRole("link", { name: "Forgot your password?" }),
      screen.getByRole("button", { name: "Use another email" }),
      screen.getByRole("button", { name: "Create an account" }),
    ];
    for (const words of alike) {
      expect(words).toHaveClass("underline", "text-inherit");
      expect(words).not.toHaveClass("font-medium");
    }
  });
});

describe("a signed-in visit", () => {
  it("opens the page it was asked for instead of the form", async () => {
    signedIn();
    await renderApp("/sign-in?next=/settings/account/appearance");
    await waitFor(() => expect(window.location.pathname).toBe("/settings/account/appearance"));
    expect(screen.queryByRole("textbox", { name: "Email" })).not.toBeInTheDocument();
  });

  it("asks the gateway again rather than trusting a session it read moments ago", async () => {
    signedIn();
    const { router } = await renderApp(`/orgs/${ORG}/projects`);
    await screen.findByRole("navigation", { name: "Console" });
    signedOut();
    on("GET", "auth/methods", methods());
    await router.navigate({ to: "/sign-in" });
    expect(await screen.findByRole("textbox", { name: "Email" })).toBeInTheDocument();
    expect(window.location.pathname).toBe("/sign-in");
  });

  it("opens the console without a next page, and never another site", async () => {
    signedIn();
    await renderApp("/sign-in?next=//elsewhere.test/steal");
    await waitFor(() => expect(window.location.pathname).toMatch(new RegExp(`^/orgs/${ORG}`)));
    expect(window.location.host).toBe("localhost:3000");
  });

  it("opens the page it was asked for, never a provider, from a link that names an organization", async () => {
    signedIn();
    on("GET", "auth/methods", methods());
    await renderApp(`/sign-in?org=${ORG}&next=/settings/account/appearance&start=sso`);
    await waitFor(() => expect(window.location.pathname).toBe("/settings/account/appearance"));
    expect(requests("POST", "auth/oidc/start")).toHaveLength(0);
  });

  it("says the session stayed when single sign-on came back as another account", async () => {
    signedIn();
    on("GET", "auth/methods", methods());
    await renderApp("/sign-in?next=/settings/account/profile#sso_error=signed_in_as_other");
    await waitFor(() => expect(window.location.pathname).toBe("/settings/account/profile"));
    expect(
      await (await notifications()).findByText("This browser is signed in to another account, which stays signed in; sign out first to switch."),
    ).toBeInTheDocument();
    expect(requests("POST", "auth/oidc/start")).toHaveLength(0);
  });
});

describe("two-step verification", () => {
  async function atCode(challenge = totpRequired()) {
    const view = await atMethods("/sign-in");
    on("POST", "auth/password", json(challenge, { status: 202 }));
    await view.user.type(screen.getByLabelText("Password"), "correct horse battery");
    await view.user.click(screen.getByRole("button", { name: "Sign in" }));
    await screen.findByText("Two-step verification");
    return view;
  }

  it("verifies the six digits as soon as they're typed", async () => {
    const { user } = await atCode();
    expect(screen.getByText(/The challenge expires in 5 min\./)).toBeInTheDocument();
    on("POST", "auth/totp", () => {
      signedIn();
      return signedInReply();
    });
    await user.type(screen.getByLabelText("Code from your authenticator app"), "123456");
    await waitFor(() => expect(window.location.pathname).toMatch(new RegExp(`^/orgs/${ORG}`)));
    expect(requests("POST", "auth/totp").map((r) => r.body)).toEqual([{ challenge: "chl_42", code: "123456" }]);
  });

  it("clears a wrong code for another try", async () => {
    const { user } = await atCode();
    on("POST", "auth/totp", apiError(401, "authentication", "That code didn't work."));
    const field = screen.getByLabelText("Code from your authenticator app");
    await user.type(field, "000000");
    await waitFor(() => expect(field).toHaveAccessibleDescription("That code didn't work."));
    expect(field).toHaveValue("");
    expect(field).toHaveFocus();
    expectDisabledBecause(screen.getByRole("button", { name: "Verify" }), "Enter the 6-digit code");
    fireEvent.submit(field.closest("form") as HTMLFormElement);
    expect(requests("POST", "auth/totp")).toHaveLength(1);
    await user.type(field, "1");
    expect(field).toBeValid();
    expect(screen.queryByText("That code didn't work.")).toBeNull();
  });

  it("doesn't blame the code when the gateway couldn't check it, and sends one code at a time", async () => {
    const { user } = await atCode();
    let respond: (reply: unknown) => void = () => undefined;
    on("POST", "auth/totp", () => new Promise((resolve) => (respond = resolve)));
    const field = screen.getByLabelText("Code from your authenticator app");
    await user.type(field, "0000001");
    await waitFor(() => expect(field).toHaveAttribute("aria-busy", "true"));
    await user.type(field, "{Backspace}2");
    expect(requests("POST", "auth/totp")).toHaveLength(1);
    respond(apiError(500, "internal", "Something went wrong."));
    expect(await (await notifications()).findByText("Something went wrong.")).toBeInTheDocument();
    expect(field).toBeValid();
  });

  it("takes a recovery code instead, and can switch back", async () => {
    const { user } = await atCode();
    expect(screen.getByRole("button", { name: "Use a recovery code" })).toHaveClass("tap-target");
    await user.click(screen.getByRole("button", { name: "Use a recovery code" }));
    expect(screen.getByText("Enter one of your recovery codes; each works once.")).toBeInTheDocument();
    on("POST", "auth/totp", () => {
      signedIn();
      return signedInReply();
    });
    const verify = screen.getByRole("button", { name: "Verify" });
    expectDisabledBecause(verify, "Enter a recovery code");
    await user.type(screen.getByRole("textbox", { name: "Recovery code" }), " abcd-efgh ");
    await user.click(verify);
    await waitFor(() => expect(requests("POST", "auth/totp").map((r) => r.body)).toEqual([{ challenge: "chl_42", recovery_code: "abcd-efgh" }]));
    await waitFor(() => expect(window.location.pathname).toMatch(new RegExp(`^/orgs/${ORG}`)));
  });

  it("goes back to the authenticator app", async () => {
    const { user } = await atCode();
    await user.click(screen.getByRole("button", { name: "Use a recovery code" }));
    await user.click(screen.getByRole("button", { name: "Use the authenticator app" }));
    expect(screen.getByLabelText("Code from your authenticator app")).toBeInTheDocument();
  });

  it("starts the sign-in again once the challenge has taken its last code", async () => {
    const { user } = await atCode();
    const field = screen.getByLabelText("Code from your authenticator app");
    on("POST", "auth/totp", apiError(401, "authentication", "That code isn't valid or was already used."));
    await user.type(field, "000000");
    await waitFor(() => expect(field).toHaveValue(""));
    await user.type(field, "111111");
    await waitFor(() => expect(requests("POST", "auth/totp")).toHaveLength(2));
    await waitFor(() => expect(field).toHaveValue(""));
    on("POST", "auth/totp", apiError(401, "authentication", "Too many wrong codes for this sign-in; start signing in again."));
    await user.type(field, "222222");
    expect(await (await notifications()).findByText("Too many wrong codes for this sign-in; start signing in again.")).toBeInTheDocument();
    expect(await screen.findByRole("textbox", { name: "Email" })).toHaveValue("ada@example.com");
    expect(screen.queryByText("Two-step verification")).not.toBeInTheDocument();
  });

  it("asks for a recovery code when wrong codes locked the authenticator app", async () => {
    const { user } = await atCode();
    on("POST", "auth/totp", apiError(403, "permission_denied", "Too many wrong codes in a row; sign in with a recovery code or reset your password."));
    await user.type(screen.getByLabelText("Code from your authenticator app"), "000000");
    expect(await (await notifications()).findByText("Too many wrong codes in a row; sign in with a recovery code or reset your password.")).toBeInTheDocument();
    expect(await screen.findByText("Too many wrong codes locked your authenticator app; enter a recovery code.")).toBeInTheDocument();
    expect(screen.getByRole("textbox", { name: "Recovery code" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Use the authenticator app" })).not.toBeInTheDocument();
    expect(screen.getByText("The challenge expires in 5 min.")).toBeInTheDocument();
  });

  it("opens on the recovery code while the authenticator app is locked", async () => {
    const { user } = await atCode(totpRequired({ codes_locked: true }));
    expect(screen.getByText("Too many wrong codes locked your authenticator app; enter a recovery code.")).toBeInTheDocument();
    on("POST", "auth/totp", () => {
      signedIn();
      return signedInReply();
    });
    await user.type(screen.getByRole("textbox", { name: "Recovery code" }), "abcd-efgh");
    await user.click(screen.getByRole("button", { name: "Verify" }));
    await waitFor(() => expect(requests("POST", "auth/totp").map((r) => r.body)).toEqual([{ challenge: "chl_42", recovery_code: "abcd-efgh" }]));
  });
});

describe("other ways in", () => {
  it("emails a sign-in link", async () => {
    const { user } = await atMethods("/sign-in");
    on("POST", "auth/magic-link", emailSent("Sent."));
    await user.click(screen.getByRole("button", { name: "Email me a sign-in link" }));
    expect(await screen.findByText("Check your email")).toBeInTheDocument();
    expect(screen.getByText("If an account exists for ada@example.com, a sign-in link is on its way.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Back to sign in" })).toHaveFocus();
    expect(screen.queryByRole("button", { name: "Continue" })).not.toBeInTheDocument();
    expect(requests("POST", "auth/magic-link").map((r) => r.body)).toEqual([{ email: "ada@example.com" }]);
    await user.click(screen.getByRole("button", { name: "Back to sign in" }));
    expect(await screen.findByRole("textbox", { name: "Email" })).toBeInTheDocument();
  });

  it("goes on in this tab after the emailed link when an MCP server's sign-in waits here", async () => {
    const { user } = await atMethods("/sign-in?next=/sign-in/server");
    window.sessionStorage.setItem("kaeso:server-sign-in", "code=c&state=st");
    const replace = vi.spyOn(window.location, "replace").mockImplementation(() => undefined);
    on("POST", "auth/magic-link", emailSent("Sent."));
    await user.click(screen.getByRole("button", { name: "Email me a sign-in link" }));
    expect(
      await screen.findByText("If an account exists for ada@example.com, a sign-in link is on its way. Open it in this browser, then continue here."),
    ).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Continue" }));
    expect(await (await notifications()).findByText("Sign in to continue.")).toBeInTheDocument();
    expect(screen.getByText("Check your email")).toBeInTheDocument();
    expect(replace).not.toHaveBeenCalled();
    signedIn();
    await user.click(screen.getByRole("button", { name: "Continue" }));
    await waitFor(() => expect(replace).toHaveBeenCalledWith("/oauth/upstream/callback?code=c&state=st"));
  });

  it("sends the person to their identity provider", async () => {
    const assign = vi.spyOn(window.location, "assign").mockImplementation(() => undefined);
    const { user } = await atMethods("/sign-in", methods({ password: false, magic_link: false, provider: UNNAMED_PROVIDER }));
    expect(screen.getByRole("button", { name: "Continue with SSO" })).toHaveFocus();
    on("POST", "auth/oidc/start", ssoStart("https://idp.example.com/authorize?state=s1"));
    await user.click(screen.getByRole("button", { name: "Continue with SSO" }));
    await waitFor(() => expect(assign).toHaveBeenCalledWith("https://idp.example.com/authorize?state=s1"));
    expect(requests("POST", "auth/oidc/start").map((r) => r.body)).toEqual([{ email: "ada@example.com" }]);
    expect(screen.queryByLabelText("Password")).not.toBeInTheDocument();
  });

  it("puts the focus on the sign-in link when it's the only way in", async () => {
    await atMethods("/sign-in", methods({ password: false, magic_link: true }));
    expect(screen.getByRole("button", { name: "Email me a sign-in link" })).toHaveFocus();
  });

  it("offers single sign-on next to the password", async () => {
    await atMethods("/sign-in", methods({ password: true, magic_link: false, provider: UNNAMED_PROVIDER }));
    expect(screen.getByRole("button", { name: "Continue with SSO" })).toBeInTheDocument();
    expect(screen.getByLabelText("Password")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Sign in" })).toBeInTheDocument();
  });

  it("asks for an account once while the request is on its way", async () => {
    const { user } = await atMethods("/sign-in", methods({ password: false, magic_link: false, sign_up: true }));
    let release: () => void = () => undefined;
    const held = new Promise<void>((resolve) => (release = resolve));
    on("POST", "auth/signup", async () => {
      await held;
      return emailSent("We sent a link to ada@example.com to finish your account.");
    });
    const create = screen.getByRole("button", { name: "Create an account" });
    await user.click(create);
    await waitFor(() => expect(create).toHaveAttribute("aria-disabled", "true"));
    await user.click(create);
    release();
    expect(await screen.findByText("We sent a link to ada@example.com to finish your account.")).toBeInTheDocument();
    expect(requests("POST", "auth/signup")).toHaveLength(1);
  });

  it("creates an account for a new address", async () => {
    const { user } = await atMethods("/sign-in", methods({ password: false, magic_link: false, sign_up: true }));
    on("POST", "auth/signup", emailSent("We sent a link to ada@example.com to finish your account."));
    await user.click(screen.getByRole("button", { name: "Create an account" }));
    expect(await screen.findByText("We sent a link to ada@example.com to finish your account.")).toBeInTheDocument();
    expect(requests("POST", "auth/signup").map((r) => r.body)).toEqual([{ email: "ada@example.com" }]);
  });

  it("says when there's no way in for the address", async () => {
    await atMethods("/sign-in", methods({ password: false, magic_link: false, sign_up: false }));
    expect(screen.getByText("There's no way to sign in with ada@example.com on this install. Ask an administrator.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Sign in" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^Continue with/ })).not.toBeInTheDocument();
  });
});

describe("arriving at sign-in", () => {
  it("shows why single sign-on failed and drops it from the address", async () => {
    signedOut();
    on("GET", "auth/methods", methods());
    await renderApp("/sign-in#sso_error=provider_refused");
    expect(await (await notifications()).findByText("The identity provider refused the sign-in.")).toBeInTheDocument();
    expect(window.location.hash).toBe("");
  });

  it("confirms a changed password and keeps where the person was going", async () => {
    signedOut();
    on("GET", "auth/methods", methods());
    await renderApp(`/sign-in?done=password-changed&next=/orgs/${ORG}`);
    expect(await (await notifications()).findByText("Password changed; sign in with the new one")).toBeInTheDocument();
    await waitFor(() => expect(window.location.search).toBe(`?next=${encodeURIComponent(`/orgs/${ORG}`)}`));
  });

  it("drops an unknown notice", async () => {
    signedOut();
    on("GET", "auth/methods", methods());
    await renderApp("/sign-in?done=hacked");
    await screen.findByRole("textbox", { name: "Email" });
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
    expect(within(await screen.findByRole("region", { name: "Notifications" })).queryByText(/./)).not.toBeInTheDocument();
  });
});

describe("single sign-on after the address", () => {
  const NORTHWIND_ID = { org: ORG, org_name: "Northwind Labs", name: "Northwind ID", auto_redirect: false };
  const ssoOnly = (provider: typeof NORTHWIND_ID | null = NORTHWIND_ID) => methods({ password: false, magic_link: false, provider });

  it("asks for the address on a link that names an organization, and offers its provider only after it", async () => {
    signedOut();
    on("GET", "auth/methods", methods());
    on("POST", "auth/methods", methods({ provider: NORTHWIND_ID }));
    on("POST", "auth/oidc/start", ssoStart("https://id.northwind.test/authorize?state=s1"));
    const assign = vi.spyOn(window.location, "assign").mockImplementation(() => undefined);
    const { user } = await renderApp(`/sign-in?org=${ORG}&start=sso&next=/orgs/${ORG}/projects`);
    await user.type(await screen.findByRole("textbox", { name: "Email" }), "ada@northwind.test");
    expect(screen.queryByRole("button", { name: "Continue with Northwind ID" })).not.toBeInTheDocument();
    expect(requests("GET", "auth/methods").map((r) => r.query.get("org"))).toEqual([null]);
    expect(requests("POST", "auth/oidc/start")).toHaveLength(0);
    await user.click(screen.getByRole("button", { name: "Continue" }));
    await user.click(await screen.findByRole("button", { name: "Continue with Northwind ID" }));
    await waitFor(() => expect(assign).toHaveBeenCalledWith("https://id.northwind.test/authorize?state=s1"));
    expect(requests("POST", "auth/oidc/start").map((r) => r.body)).toEqual([{ email: "ada@northwind.test", next: `/orgs/${ORG}/projects` }]);
  });

  it("says why the provider couldn't start after the address, and lets the person try again", async () => {
    signedOut();
    on("GET", "auth/methods", methods());
    on("POST", "auth/methods", ssoOnly({ ...NORTHWIND_ID, auto_redirect: true }));
    on("POST", "auth/oidc/start", apiError(503, "unavailable", "The identity provider could not be reached."));
    const { user } = await renderApp("/sign-in");
    await user.type(await screen.findByRole("textbox", { name: "Email" }), "ada@northwind.test{Enter}");
    expect(await (await notifications()).findByText("The identity provider could not be reached.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Continue" }));
    await waitFor(() => expect(requests("POST", "auth/oidc/start")).toHaveLength(2));
    expect(screen.getByRole("button", { name: "Continue" })).toBeEnabled();
  });

  it("asks for the address first where only single sign-on works, then goes straight to a provider that starts without a click", async () => {
    signedOut();
    on("GET", "auth/methods", ssoOnly(null));
    on("POST", "auth/methods", ssoOnly({ ...NORTHWIND_ID, auto_redirect: true }));
    on("POST", "auth/oidc/start", ssoStart("https://id.northwind.test/authorize?state=s3"));
    const assign = vi.spyOn(window.location, "assign").mockImplementation(() => undefined);
    const { user } = await renderApp(`/sign-in?next=/orgs/${ORG}`);
    await user.type(await screen.findByRole("textbox", { name: "Email" }), "ada@northwind.test");
    expect(screen.queryByRole("button", { name: "Continue with Northwind ID" })).not.toBeInTheDocument();
    expect(requests("POST", "auth/oidc/start")).toHaveLength(0);
    await user.keyboard("{Enter}");
    await waitFor(() => expect(assign).toHaveBeenCalledWith("https://id.northwind.test/authorize?state=s3"));
    expect(requests("POST", "auth/oidc/start").map((r) => r.body)).toEqual([{ email: "ada@northwind.test", next: `/orgs/${ORG}` }]);
  });

  it("offers the address's provider by name where only single sign-on works", async () => {
    const assign = vi.spyOn(window.location, "assign").mockImplementation(() => undefined);
    const { user } = await atMethods("/sign-in", ssoOnly());
    on("POST", "auth/oidc/start", ssoStart("https://id.northwind.test/authorize?state=s7"));
    expect(screen.getByRole("button", { name: "Continue with Northwind ID" })).toHaveFocus();
    expect(requests("POST", "auth/oidc/start")).toHaveLength(0);
    await user.click(screen.getByRole("button", { name: "Continue with Northwind ID" }));
    await waitFor(() => expect(assign).toHaveBeenCalledWith("https://id.northwind.test/authorize?state=s7"));
    expect(requests("POST", "auth/oidc/start").map((r) => r.body)).toEqual([{ email: "ada@example.com" }]);
  });

  it("asks for the address after signing out", async () => {
    signedOut();
    on("GET", "auth/methods", ssoOnly(null));
    await renderApp("/sign-in?done=signed-out");
    expect(await (await notifications()).findByText("You're signed out")).toBeInTheDocument();
    expect(screen.getByRole("textbox", { name: "Email" })).toBeInTheDocument();
    await waitFor(() => expect(window.location.search).toBe(""));
    expect(requests("POST", "auth/oidc/start")).toHaveLength(0);
  });
});
