import { screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ORG, signedIn, signedOut, user as account, whoAmI } from "~/test/fixtures";
import { notifications } from "~/test/fixtures/org";
import { methods, signedInReply, ssoStart } from "~/test/fixtures/public";
import { apiError, on, requests } from "~/test/network";
import { renderApp } from "~/test/render";

const CHALLENGE = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
const STATE = "q8T1fJ2cW0v4yZ6nL3pR5s";
const ENDED = "This sign-in has expired or was already used; start again from the app.";
const PROVIDER = { org: ORG, org_name: "Northwind Labs", name: "Northwind ID", auto_redirect: true };

let posted: Record<string, unknown>[] = [];

function inTheApp() {
  posted = [];
  Object.defineProperty(window, "kaesoShell", {
    configurable: true,
    value: { platform: "macos", post: (message: Record<string, unknown>) => posted.push(message) },
  });
}

const KEY = { name: "Saved passwords" };
const withSavedPasswords = () => document.documentElement.setAttribute("data-shell-passwords", "");

afterEach(() => {
  Reflect.deleteProperty(window, "kaesoShell");
  document.documentElement.removeAttribute("data-shell-passwords");
  vi.restoreAllMocks();
});

describe("the sign-in page in the Kaeso app", () => {
  beforeEach(() => {
    inTheApp();
    signedOut();
  });

  it("sends the person to their browser, where passkeys and single sign-on work", async () => {
    on("GET", "auth/methods", methods({ app_handoff: true }));
    const { user } = await renderApp("/sign-in?next=%2Forgs%2Forg_northwind");
    expect(await screen.findByText("Sign in with your browser, where your passkeys, saved passwords and single sign-on work.")).toBeInTheDocument();
    expect(screen.queryByRole("textbox", { name: "Email" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Continue in browser" }));
    expect(posted).toEqual([{ type: "browser-sign-in" }]);
    expect(window.sessionStorage.getItem("kaeso:app-return")).toBe("/orgs/org_northwind");
  });

  it("keeps a password as the way in without the browser, with no SSO button and no emailed link", async () => {
    on("GET", "auth/methods", methods({ app_handoff: true }));
    on("POST", "auth/methods", methods({ app_handoff: true, provider: { ...PROVIDER, auto_redirect: false } }));
    const { user } = await renderApp("/sign-in");
    await user.click(await screen.findByRole("button", { name: "Sign in with a password instead" }));
    await user.type(await screen.findByRole("textbox", { name: "Email" }), "ada@example.com");
    expect(screen.getByRole("button", { name: "Continue in browser instead" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Continue" }));
    expect(await screen.findByLabelText("Password")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Continue with Northwind ID" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Email me a sign-in link" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Continue in browser" }));
    expect(posted).toEqual([{ type: "browser-sign-in" }]);
  });

  it("offers the browser, not the identity provider, to an address that must use SSO", async () => {
    on("GET", "auth/methods", methods({ app_handoff: true }));
    on("POST", "auth/methods", methods({ app_handoff: true, password: false, magic_link: false, sso_required: true, provider: PROVIDER }));
    const assign = vi.spyOn(window.location, "assign").mockImplementation(() => undefined);
    const { user } = await renderApp("/sign-in");
    await user.click(await screen.findByRole("button", { name: "Sign in with a password instead" }));
    await user.type(await screen.findByRole("textbox", { name: "Email" }), "ada@northwind.example");
    await user.click(screen.getByRole("button", { name: "Continue" }));
    await user.click(await screen.findByRole("button", { name: "Continue in browser" }));
    expect(posted).toEqual([{ type: "browser-sign-in" }]);
    expect(requests("POST", "auth/oidc/start")).toHaveLength(0);
    expect(assign).not.toHaveBeenCalled();
  });

  it("leaves nothing busy when the app stops a redirect to the identity provider", async () => {
    on("GET", "auth/methods", apiError(500, "internal", "Something went wrong on our side; try again."));
    on("POST", "auth/methods", methods({ app_handoff: true, password: false, magic_link: false, provider: PROVIDER }));
    on("POST", "auth/oidc/start", ssoStart());
    const assign = vi.spyOn(window.location, "assign").mockImplementation(() => undefined);
    const { user } = await renderApp("/sign-in");
    await user.type(await screen.findByRole("textbox", { name: "Email" }), "ada@northwind.example");
    await user.click(screen.getByRole("button", { name: "Continue" }));
    await waitFor(() => expect(assign).toHaveBeenCalledWith("https://idp.example.com/authorize?state=s1"));
    await waitFor(() => expect(screen.getByRole("button", { name: "Continue" })).not.toHaveAttribute("aria-busy"));
    expect(screen.getByRole("button", { name: "Continue" })).toBeEnabled();
  });

  it("goes back to the browser from the email step", async () => {
    on("GET", "auth/methods", methods({ app_handoff: true }));
    const { user } = await renderApp("/sign-in");
    await user.click(await screen.findByRole("button", { name: "Sign in with a password instead" }));
    await user.click(await screen.findByRole("button", { name: "Continue in browser instead" }));
    expect(posted).toEqual([{ type: "browser-sign-in" }]);
  });

  it("has a key in both fields for the Mac's saved passwords, which puts the cursor where the choice goes", async () => {
    withSavedPasswords();
    on("GET", "auth/methods", methods({ app_handoff: true }));
    on("POST", "auth/methods", methods({ app_handoff: true }));
    const { user } = await renderApp("/sign-in");
    await user.click(await screen.findByRole("button", { name: "Sign in with a password instead" }));
    const email = await screen.findByRole<HTMLInputElement>("textbox", { name: "Email" });
    await user.type(email, "ada@");
    screen.getByRole("button", { name: "Continue in browser instead" }).focus();
    // Drawn with its field, not after it.
    const key = screen.getByRole("button", KEY);
    expect(key).toHaveAttribute("data-shell-password-key");
    await user.click(key);
    expect(email).toHaveFocus();
    // Pasting takes the same way as what macOS types: over the selection.
    await user.paste("ada@example.com");
    expect(email).toHaveValue("ada@example.com");
    await user.click(screen.getByRole("button", { name: "Continue" }));
    const password = await screen.findByLabelText("Password");
    screen.getByRole("button", { name: "Show password" }).focus();
    await user.click(screen.getByRole("button", KEY));
    expect(password).toHaveFocus();
    expect(posted).toEqual([]);
  });

  it("has no key where the Mac offers no saved passwords", async () => {
    on("GET", "auth/methods", methods());
    on("POST", "auth/methods", methods());
    const { user } = await renderApp("/sign-in");
    await user.type(await screen.findByRole("textbox", { name: "Email" }), "ada@example.com");
    expect(screen.queryByRole("button", KEY)).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Continue" }));
    expect(await screen.findByLabelText("Password")).toBeInTheDocument();
    expect(screen.queryByRole("button", KEY)).not.toBeInTheDocument();
  });

  it("has no key on an install without passwords", async () => {
    withSavedPasswords();
    on("GET", "auth/methods", methods({ password: false }));
    await renderApp("/sign-in");
    expect(await screen.findByRole("textbox", { name: "Email" })).toBeInTheDocument();
    expect(screen.queryByRole("button", KEY)).not.toBeInTheDocument();
  });

  it("signs in inside the app on an install that can't hand a sign-in over", async () => {
    on("GET", "auth/methods", methods({ app_handoff: false }));
    await renderApp("/sign-in");
    expect(await screen.findByRole("textbox", { name: "Email" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Continue in browser" })).not.toBeInTheDocument();
  });
});

describe("the sign-in page in a browser", () => {
  it("is unchanged where the install hands sign-ins to the app", async () => {
    signedOut();
    on("GET", "auth/methods", methods({ app_handoff: true }));
    await renderApp("/sign-in");
    expect(await screen.findByRole("textbox", { name: "Email" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Continue in browser" })).not.toBeInTheDocument();
  });
});

describe("confirming the app's sign-in in the browser", () => {
  it("can't use a link without the app's request", async () => {
    signedIn();
    await renderApp(`/sign-in/app#challenge=short&state=${STATE}`);
    expect(await screen.findByRole("heading", { name: "This sign-in link can't be used" })).toBeInTheDocument();
    expect(screen.getByText("Start again from the Kaeso app; it opens this page with its request.")).toBeInTheDocument();
    expect(window.location.hash).toBe("");
  });

  it.each([
    ["without its state", `challenge=${CHALLENGE}`],
    ["with a state too short to be the app's", `challenge=${CHALLENGE}&state=short`],
  ])("can't use a link %s", async (_, fragment) => {
    signedIn();
    await renderApp(`/sign-in/app#${fragment}`);
    expect(await screen.findByRole("heading", { name: "This sign-in link can't be used" })).toBeInTheDocument();
  });

  it("can't use a kept request that isn't the app's", async () => {
    signedIn();
    window.sessionStorage.setItem("kaeso:app-sign-in", JSON.stringify({ state: STATE }));
    await renderApp("/sign-in/app");
    expect(await screen.findByRole("heading", { name: "This sign-in link can't be used" })).toBeInTheDocument();
  });

  it("keeps the request while the person signs in", async () => {
    signedOut();
    await renderApp(`/sign-in/app#challenge=${CHALLENGE}&state=${STATE}`);
    await waitFor(() => expect(window.location.pathname).toBe("/sign-in"));
    expect(new URLSearchParams(window.location.search).get("next")).toBe("/sign-in/app");
    expect(JSON.parse(window.sessionStorage.getItem("kaeso:app-sign-in") ?? "null")).toEqual({ challenge: CHALLENGE, state: STATE, recent: false });
  });

  it("asks who the app signs in as, then hands the code to the app", async () => {
    signedIn();
    on("POST", "auth/app-handoff", { code: "hnd_code", expires_at: "2026-10-15T12:01:00Z" });
    const assign = vi.spyOn(window.location, "assign").mockImplementation(() => undefined);
    const { user } = await renderApp(`/sign-in/app#challenge=${CHALLENGE}&state=${STATE}`);
    expect(await screen.findByRole("heading", { name: "Open the Kaeso app as Ada Okafor?" })).toBeInTheDocument();
    expect(screen.getByText("It signs in as owner@example.com; continue only if you started this in the app.")).toBeInTheDocument();
    expect(window.location.hash).toBe("");
    await user.click(screen.getByRole("button", { name: "Open Kaeso" }));
    await waitFor(() => expect(assign).toHaveBeenCalledWith(`kaeso://sign-in?code=hnd_code&state=${STATE}`));
    expect(requests("POST", "auth/app-handoff").map((r) => r.body)).toEqual([{ code_challenge: CHALLENGE, code_challenge_method: "S256" }]);
    expect(await screen.findByRole("heading", { name: "Back to the Kaeso app" })).toBeInTheDocument();
    expect(screen.getByText("The app finishes signing you in; you can close this tab.")).toBeInTheDocument();
    expect(window.sessionStorage.getItem("kaeso:app-sign-in")).toBeNull();
  });

  it("confirms a recent sign-in for the app, signing in again in this browser first", async () => {
    signedIn();
    on("GET", "me/sign-in-again", { password: true, magic_link: false, set_password: false, sso: [] });
    on("POST", "auth/password", signedInReply());
    let calls = 0;
    on("POST", "auth/app-handoff", () =>
      ++calls === 1
        ? apiError(403, "recent_sign_in_required", "This action needs a sign-in from the last 15 minutes; sign in again.")
        : { code: "hnd_code", expires_at: "2026-10-15T12:01:00Z" },
    );
    const assign = vi.spyOn(window.location, "assign").mockImplementation(() => undefined);
    const { user } = await renderApp(`/sign-in/app#challenge=${CHALLENGE}&state=${STATE}&recent=1`);
    expect(await screen.findByRole("heading", { name: "Confirm it's you for the Kaeso app" })).toBeInTheDocument();
    expect(screen.getByText("Continue as owner@example.com only if the Kaeso app just asked you to confirm it's you.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Confirm" }));
    const box = await screen.findByRole("dialog", { name: "Sign in again to continue" });
    await user.type(await within(box).findByLabelText("Password"), "correct horse battery");
    await user.click(within(box).getByRole("button", { name: "Sign in" }));
    await waitFor(() => expect(assign).toHaveBeenCalledWith(`kaeso://sign-in?code=hnd_code&state=${STATE}`));
    expect(requests("POST", "auth/app-handoff").map((r) => r.body)).toEqual([
      { code_challenge: CHALLENGE, code_challenge_method: "S256", recent: true },
      { code_challenge: CHALLENGE, code_challenge_method: "S256", recent: true },
    ]);
    expect(await screen.findByText("The app carries on with what you were doing; you can close this tab.")).toBeInTheDocument();
    expect(window.sessionStorage.getItem("kaeso:app-sign-in")).toBeNull();
  });

  it("picks up the request it kept once the person has signed in", async () => {
    signedIn();
    window.sessionStorage.setItem("kaeso:app-sign-in", JSON.stringify({ challenge: CHALLENGE, state: STATE }));
    await renderApp("/sign-in/app");
    expect(await screen.findByRole("heading", { name: "Open the Kaeso app as Ada Okafor?" })).toBeInTheDocument();
  });

  it("picks up a kept request to confirm it's you", async () => {
    signedIn();
    window.sessionStorage.setItem("kaeso:app-sign-in", JSON.stringify({ challenge: CHALLENGE, state: STATE, recent: true }));
    await renderApp("/sign-in/app");
    expect(await screen.findByRole("heading", { name: "Confirm it's you for the Kaeso app" })).toBeInTheDocument();
  });

  it("asks only whether the person started it when the account has no email address", async () => {
    signedIn({ session: whoAmI({ user: account({ email: null }) }) });
    await renderApp(`/sign-in/app#challenge=${CHALLENGE}&state=${STATE}`);
    expect(await screen.findByText("Continue only if you started this in the Kaeso app.")).toBeInTheDocument();
  });

  it("says the tab can close when the person cancels", async () => {
    signedIn();
    const { user } = await renderApp(`/sign-in/app#challenge=${CHALLENGE}&state=${STATE}`);
    await user.click(await screen.findByRole("button", { name: "Cancel" }));
    expect(await screen.findByRole("heading", { name: "Sign-in canceled" })).toBeInTheDocument();
    expect(screen.getByText("The Kaeso app stays signed out; you can close this tab.")).toBeInTheDocument();
    expect(requests("POST", "auth/app-handoff")).toHaveLength(0);
  });

  it("signs out and keeps the request to sign in as someone else", async () => {
    signedIn();
    on("POST", "auth/logout", () => (signedOut(), new Response(null, { status: 204 })));
    const { user } = await renderApp(`/sign-in/app#challenge=${CHALLENGE}&state=${STATE}`);
    await user.click(await screen.findByRole("button", { name: "Use another account" }));
    await waitFor(() => expect(window.location.pathname).toBe("/sign-in"));
    expect(requests("POST", "auth/logout")).toHaveLength(1);
    expect(JSON.parse(window.sessionStorage.getItem("kaeso:app-sign-in") ?? "null")).toEqual({ challenge: CHALLENGE, state: STATE, recent: false });
  });
  it("stays with the request when signing out fails", async () => {
    signedIn();
    on("POST", "auth/logout", apiError(409, "conflict", "Your session changed; reload the page."));
    const { user } = await renderApp(`/sign-in/app#challenge=${CHALLENGE}&state=${STATE}`);
    await user.click(await screen.findByRole("button", { name: "Use another account" }));
    expect((await notifications().findAllByText("Your session changed; reload the page.")).length).toBeGreaterThan(0);
    expect(screen.getByRole("heading", { name: "Open the Kaeso app as Ada Okafor?" })).toBeInTheDocument();
    expect(window.location.pathname).toBe("/sign-in/app");
  });
});

describe("the app's return from the browser", () => {
  beforeEach(() => {
    inTheApp();
  });

  it("signs the app in and returns to the page the person was on", async () => {
    signedIn();
    on("POST", "auth/app-handoff/exchange", signedInReply());
    window.sessionStorage.setItem("kaeso:app-return", "/settings/account/profile");
    await renderApp("/sign-in/app-callback#code=hnd_code&verifier=the-verifier");
    await waitFor(() => expect(window.location.pathname).toBe("/settings/account/profile"));
    expect(requests("POST", "auth/app-handoff/exchange").map((r) => r.body)).toEqual([{ code: "hnd_code", code_verifier: "the-verifier" }]);
    expect(window.location.hash).toBe("");
    expect(window.sessionStorage.getItem("kaeso:app-return")).toBeNull();
  });

  it("signs somebody else in without the notes of the person before, and still returns to the page", async () => {
    signedIn({ session: whoAmI({ user: account({ id: "usr_grace" }) }) });
    on("POST", "auth/app-handoff/exchange", signedInReply());
    window.localStorage.setItem("kaeso:owner", "usr_ada");
    window.localStorage.setItem("kaeso:playground-draft:proj_checkout", "Summarise order 4471");
    window.sessionStorage.setItem("kaeso:app-return", "/settings/account/profile");
    await renderApp("/sign-in/app-callback#code=hnd_code&verifier=the-verifier");
    await waitFor(() => expect(window.location.pathname).toBe("/settings/account/profile"));
    expect(window.localStorage.getItem("kaeso:playground-draft:proj_checkout")).toBeNull();
  });

  it("says what went wrong and starts again from the browser", async () => {
    signedOut();
    on("POST", "auth/app-handoff/exchange", apiError(400, "invalid_request", ENDED));
    const { user } = await renderApp("/sign-in/app-callback#code=hnd_used&verifier=the-verifier");
    expect(await screen.findByRole("heading", { name: "The sign-in didn't finish" })).toBeInTheDocument();
    expect(screen.getByText(ENDED)).toBeInTheDocument();
    expect(window.location.hash).toBe("");
    await user.click(screen.getByRole("button", { name: "Try again" }));
    expect(posted).toEqual([{ type: "browser-sign-in" }]);
  });

  it("opens the console's start when it kept no page to return to", async () => {
    signedIn();
    on("POST", "auth/app-handoff/exchange", signedInReply());
    await renderApp("/sign-in/app-callback#code=hnd_code&verifier=the-verifier");
    await waitFor(() => expect(window.location.pathname).toBe(`/orgs/${ORG}`));
  });

  it("says when the gateway's answer can't be read", async () => {
    signedOut();
    on("POST", "auth/app-handoff/exchange", () => new Response("{", { status: 200, headers: { "content-type": "application/json" } }));
    await renderApp("/sign-in/app-callback#code=hnd_code&verifier=the-verifier");
    expect(await screen.findByText("Can't reach the gateway; try again.")).toBeInTheDocument();
  });

  it("starts again from the sign-in page when it isn't in the app", async () => {
    Reflect.deleteProperty(window, "kaesoShell");
    signedOut();
    on("POST", "auth/app-handoff/exchange", apiError(400, "invalid_request", ENDED));
    const { user } = await renderApp("/sign-in/app-callback#code=hnd_used&verifier=the-verifier");
    await user.click(await screen.findByRole("button", { name: "Try again" }));
    await waitFor(() => expect(window.location.pathname).toBe("/sign-in"));
    expect(posted).toEqual([]);
  });

  it("asks to start again when the app opens it without a code", async () => {
    signedOut();
    await renderApp("/sign-in/app-callback");
    expect(await screen.findByText("The app didn't pass the sign-in on; start again from the app.")).toBeInTheDocument();
    expect(requests("POST", "auth/app-handoff/exchange")).toHaveLength(0);
  });
});
