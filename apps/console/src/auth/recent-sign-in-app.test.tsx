import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, screen, waitFor, within } from "@testing-library/react";
import { signedIn } from "~/test/fixtures";
import { methods, signedInReply } from "~/test/fixtures/public";
import { apiError, on, requests } from "~/test/network";
import { renderApp } from "~/test/render";
import { notificationSettings } from "~/test/fixtures/notifications";

const PATH = "/settings/account/notifications";
const OTHER = "Your browser is signed in to another account; sign in there as Ada Okafor and try again.";
const ACME_ID = { org_id: "org_01hxacme", org_name: "Acme", provider_name: "Acme ID" };
const notifications = async () => within(await screen.findByRole("region", { name: "Notifications" }));
const dialog = () => screen.findByRole("dialog", { name: "Sign in again to continue" });

let posted: Record<string, unknown>[] = [];

function inTheApp() {
  posted = [];
  Object.defineProperty(window, "kaesoShell", {
    configurable: true,
    value: { platform: "macos", post: (message: Record<string, unknown>) => posted.push(message) },
  });
}

function needsRecentSignIn(ways: { password?: boolean; magic_link?: boolean; sso?: (typeof ACME_ID)[] } = {}, appHandoff = true) {
  signedIn();
  on("GET", "auth/methods", methods({ app_handoff: appHandoff }));
  on("GET", "me/sign-in-again", { password: true, magic_link: true, set_password: false, sso: [ACME_ID], ...ways });
  on("GET", "me/notifications", notificationSettings());
  let calls = 0;
  on("PUT", "me/notifications", () =>
    ++calls === 1 ? apiError(403, "recent_sign_in_required", "Sign in again to do this.") : notificationSettings({ deliveries: { weekly_summary: "now" } }),
  );
}

async function toggle(user: Awaited<ReturnType<typeof renderApp>>["user"]) {
  await user.click(await screen.findByRole("switch", { name: "Weekly summary" }));
  return dialog();
}

function handBack(detail: Record<string, unknown> = { type: "sign-in-code", code: "hnd_code", verifier: "the-verifier" }) {
  act(() => {
    window.dispatchEvent(new CustomEvent("kaeso:shell", { detail }));
  });
}

beforeEach(() => {
  inTheApp();
});

afterEach(() => {
  Reflect.deleteProperty(window, "kaesoShell");
  document.documentElement.removeAttribute("data-shell-passwords");
  vi.restoreAllMocks();
});

describe("signing in again in the Kaeso app", () => {
  it("sends the person to the browser, with no single sign-on and no emailed link in the app", async () => {
    needsRecentSignIn();
    const { user } = await renderApp(PATH);
    const box = await toggle(user);
    expect(
      await within(box).findByText("Confirm it's you in your browser, where your passkeys and single sign-on work; this page stays as it is."),
    ).toBeInTheDocument();
    expect(within(box).queryByRole("button", { name: "Continue with Acme ID" })).not.toBeInTheDocument();
    expect(within(box).queryByRole("button", { name: "Email me a sign-in link instead" })).not.toBeInTheDocument();
    expect(within(box).queryByLabelText("Password")).not.toBeInTheDocument();
    await user.click(within(box).getByRole("button", { name: "Continue in browser" }));
    expect(posted).toEqual([{ type: "browser-sign-in", recent: true }]);
    expect(await within(box).findByText("Confirm it's you in your browser; the action continues by itself.")).toBeInTheDocument();
    expect(requests("POST", "me/sign-in-again/sso")).toHaveLength(0);
  });

  it("trades the code the app hands back, refreshes the session and repeats the change on the same page", async () => {
    needsRecentSignIn();
    on("POST", "auth/app-handoff/exchange", signedInReply());
    const { user } = await renderApp(PATH);
    const box = await toggle(user);
    await user.click(await within(box).findByRole("button", { name: "Continue in browser" }));
    const sessionReads = requests("GET", "auth/session").length;
    handBack();
    expect(await (await notifications()).findByText("Notifications saved")).toBeInTheDocument();
    expect(requests("POST", "auth/app-handoff/exchange").map((r) => r.body)).toEqual([{ code: "hnd_code", code_verifier: "the-verifier" }]);
    expect(requests("GET", "auth/session").length).toBeGreaterThan(sessionReads);
    expect(requests("PUT", "me/notifications")).toHaveLength(2);
    expect(window.location.pathname).toBe(PATH);
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Sign in again to continue" })).not.toBeInTheDocument());
  });

  it("says why the code was refused and starts the browser again", async () => {
    needsRecentSignIn();
    on("POST", "auth/app-handoff/exchange", apiError(400, "invalid_request", OTHER));
    const { user } = await renderApp(PATH);
    const box = await toggle(user);
    await user.click(await within(box).findByRole("button", { name: "Continue in browser" }));
    handBack();
    expect(await within(box).findByText(OTHER)).toBeInTheDocument();
    await user.click(within(box).getByRole("button", { name: "Try again" }));
    expect(posted).toEqual([
      { type: "browser-sign-in", recent: true },
      { type: "browser-sign-in", recent: true },
    ]);
    expect(await within(box).findByText("Confirm it's you in your browser; the action continues by itself.")).toBeInTheDocument();
    expect(requests("PUT", "me/notifications")).toHaveLength(1);
  });

  it("trades one code at a time and leaves events that aren't the app's alone", async () => {
    needsRecentSignIn();
    let answer!: () => void;
    on("POST", "auth/app-handoff/exchange", () => new Promise((resolve) => (answer = () => resolve(signedInReply()))));
    const { user } = await renderApp(PATH);
    const box = await toggle(user);
    await user.click(await within(box).findByRole("button", { name: "Continue in browser" }));
    act(() => {
      window.dispatchEvent(new Event("kaeso:shell"));
      window.dispatchEvent(new CustomEvent("kaeso:shell"));
    });
    handBack();
    handBack();
    await waitFor(() => expect(requests("POST", "auth/app-handoff/exchange")).toHaveLength(1));
    answer();
    expect(await (await notifications()).findByText("Notifications saved")).toBeInTheDocument();
    expect(requests("POST", "auth/app-handoff/exchange")).toHaveLength(1);
  });

  it("says when the gateway's answer to the code can't be read", async () => {
    needsRecentSignIn();
    on("POST", "auth/app-handoff/exchange", () => new Response("{", { status: 200, headers: { "content-type": "application/json" } }));
    const { user } = await renderApp(PATH);
    const box = await toggle(user);
    await user.click(await within(box).findByRole("button", { name: "Continue in browser" }));
    handBack();
    expect(await within(box).findByText("Can't reach the gateway; try again.")).toBeInTheDocument();
  });

  it("ignores a code while no dialog waits for one", async () => {
    needsRecentSignIn();
    const { user } = await renderApp(PATH);
    await notifications();
    handBack();
    const box = await toggle(user);
    await within(box).findByRole("button", { name: "Continue in browser" });
    handBack();
    handBack({ type: "sign-in-code", code: "hnd_code" });
    handBack({ type: "appearance", sidebar: "solid" });
    await user.click(within(box).getByRole("button", { name: "Continue in browser" }));
    handBack({ type: "sign-in-code", code: "", verifier: "the-verifier" });
    expect(requests("POST", "auth/app-handoff/exchange")).toHaveLength(0);
  });

  it("keeps a password as the way in without the browser", async () => {
    needsRecentSignIn();
    on("POST", "auth/password", signedInReply());
    const { user } = await renderApp(PATH);
    const box = await toggle(user);
    await user.click(await within(box).findByRole("button", { name: "Use your password instead" }));
    expect(within(box).getByRole("button", { name: "Continue in browser instead" })).toBeInTheDocument();
    expect(within(box).queryByRole("button", { name: "Email me a sign-in link instead" })).not.toBeInTheDocument();
    await user.type(within(box).getByLabelText("Password"), "correct horse battery");
    await user.click(within(box).getByRole("button", { name: "Sign in" }));
    expect(await (await notifications()).findByText("Notifications saved")).toBeInTheDocument();
    expect(posted).toEqual([]);
  });

  it("has the key for the Mac's saved passwords in the password field", async () => {
    document.documentElement.setAttribute("data-shell-passwords", "");
    needsRecentSignIn();
    const { user } = await renderApp(PATH);
    const box = await toggle(user);
    await user.click(await within(box).findByRole("button", { name: "Use your password instead" }));
    within(box).getByRole("button", { name: "Show password" }).focus();
    await user.click(await within(box).findByRole("button", { name: "Saved passwords" }));
    expect(within(box).getByLabelText("Password")).toHaveFocus();
    expect(posted).toEqual([]);
  });

  it("offers no password to an account without one", async () => {
    needsRecentSignIn({ password: false });
    const { user } = await renderApp(PATH);
    const box = await toggle(user);
    await within(box).findByRole("button", { name: "Continue in browser" });
    expect(within(box).queryByRole("button", { name: "Use your password instead" })).not.toBeInTheDocument();
  });

  it("stays as it was on an install that can't hand a sign-in over", async () => {
    needsRecentSignIn({ password: false }, false);
    const { user } = await renderApp(PATH);
    const box = await toggle(user);
    expect(await within(box).findByRole("button", { name: "Continue with Acme ID" })).toBeInTheDocument();
    expect(within(box).queryByRole("button", { name: "Continue in browser" })).not.toBeInTheDocument();
  });
});
