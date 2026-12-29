import { act, screen, waitFor, within } from "@testing-library/react";
import { useLocation } from "@tanstack/react-router";
import { beforeEach, describe, expect, it } from "vitest";
import { ApiError } from "~/api/errors";
import { queryClient } from "~/query";
import { signedIn, signedOut, user as account, whoAmI } from "~/test/fixtures";
import { me } from "~/test/fixtures/instance-account";
import { methods } from "~/test/fixtures/public";
import { apiError, on, requests } from "~/test/network";
import { renderApp, renderUi } from "~/test/render";
import { SignInWhenSessionEnds } from "./session-end";
import { sessionQuery } from "./session-queries";
import { notificationSettings } from "~/test/fixtures/notifications";

const PROFILE = "/settings/account/profile";
const NOTIFICATIONS = "/settings/account/notifications";
const RECENT = JSON.stringify([{ kind: "key", id: "key_web", label: "checkout-web", href: "/" }]);

async function openProfile() {
  signedIn();
  on("GET", "me", me());
  on("GET", "auth/methods", methods());
  const rendered = await renderApp(PROFILE);
  await screen.findByRole("textbox", { name: "Name" });
  await screen.findByRole("navigation", { name: "Settings" });
  return rendered;
}

const nextOf = () => new URLSearchParams(window.location.search).get("next");

describe("a session that ends while the console is open", () => {
  it("sends the person to sign in, and back to the page, when a page can't load", async () => {
    const { router } = await openProfile();
    window.localStorage.setItem("kaeso:recent", RECENT);
    on("GET", "me/notifications", () => {
      signedOut();
      return apiError(401, "authentication", "Sign in to continue.");
    });

    // Opened without pointing at its link first, so the page itself finds the session ended.
    void router.navigate({ to: NOTIFICATIONS });
    await waitFor(() => expect(window.location.pathname).toBe("/sign-in"));
    expect(nextOf()).toBe(NOTIFICATIONS);
    expect(window.localStorage.getItem("kaeso:recent")).toBeNull();
    expect(await screen.findByRole("textbox", { name: "Email" })).toBeInTheDocument();
  });

  it("sends the person to sign in also when the refusal came before what listens for it, as on a first load", async () => {
    const refused = new ApiError({ type: "authentication", status: 401, message: "Sign in to continue." });
    // The session was answered first, and then no longer held.
    queryClient.setQueryData(sessionQuery.queryKey, whoAmI(), { updatedAt: Date.now() - 50 });
    await queryClient.prefetchQuery({ queryKey: ["early"], queryFn: () => Promise.reject(refused), retry: false });
    const Where = () => <p>{useLocation().pathname}</p>;
    await renderUi(
      <>
        <SignInWhenSessionEnds />
        <Where />
      </>,
      { path: PROFILE },
    );
    expect(await screen.findByText("/sign-in")).toBeInTheDocument();
  });

  it("lets a refusal from before the last sign-in rest", async () => {
    const refused = new ApiError({ type: "authentication", status: 401, message: "Sign in to continue." });
    await queryClient.prefetchQuery({ queryKey: ["early"], queryFn: () => Promise.reject(refused), retry: false });
    queryClient.setQueryData(sessionQuery.queryKey, whoAmI(), { updatedAt: Date.now() + 1 });
    const Where = () => <p>{useLocation().pathname}</p>;
    await renderUi(
      <>
        <SignInWhenSessionEnds />
        <Where />
      </>,
      { path: PROFILE },
    );
    await new Promise((resolve) => setTimeout(resolve, 200));
    expect(screen.getByText(PROFILE)).toBeInTheDocument();
  });

  it("stays on the page for someone who signed in again in another tab and comes back to this one", async () => {
    const { router } = await openProfile();
    on("GET", "me/notifications", () => {
      signedOut();
      return apiError(401, "authentication", "Sign in to continue.");
    });
    const visits: string[] = [];
    router.subscribe("onBeforeNavigate", ({ toLocation }) => void visits.push(toLocation.pathname));
    void router.navigate({ to: NOTIFICATIONS });
    await waitFor(() => expect(window.location.pathname).toBe("/sign-in"));
    await screen.findByRole("textbox", { name: "Email" });
    // The other tab signs in; what this one was refused is still in its memory.
    signedIn();
    await new Promise((resolve) => setTimeout(resolve, 20));
    await act(() => router.navigate({ to: PROFILE }));
    expect(await screen.findByRole("textbox", { name: "Name" })).toBeInTheDocument();
    window.dispatchEvent(new Event("pointermove"));
    await new Promise((resolve) => setTimeout(resolve, 600));
    expect(window.location.pathname).toBe(PROFILE);
    expect(visits.filter((path) => path === "/sign-in")).toHaveLength(1);
  });

  it("sends the person to sign in when the session check finds it ended", async () => {
    await openProfile();
    signedOut();
    queryClient
      .getQueryCache()
      .find({ queryKey: sessionQuery.queryKey })
      ?.setState({ dataUpdatedAt: Date.now() - 60_000 });
    window.dispatchEvent(new Event("visibilitychange"));

    await waitFor(() => expect(window.location.pathname).toBe("/sign-in"));
    expect(nextOf()).toBe(PROFILE);
  });

  it("checks again before opening a page while the last session check said signed out", async () => {
    const { user } = await openProfile();
    on("GET", "me/notifications", notificationSettings());
    const ended = { status: "error" as const, error: new ApiError({ type: "authentication", status: 401, message: "Sign in to continue." }) };
    queryClient.getQueryCache().find({ queryKey: sessionQuery.queryKey })?.setState(ended);
    const checks = requests("GET", "auth/session").length;

    await user.click(within(screen.getByRole("navigation", { name: "Settings" })).getByRole("link", { name: "Notifications" }));
    expect(await screen.findByRole("combobox", { name: "Budget alerts" })).toHaveTextContent("Now");
    expect(requests("GET", "auth/session").length).toBeGreaterThan(checks);
    expect(window.location.pathname).toBe(NOTIFICATIONS);

    signedOut();
    queryClient.getQueryCache().find({ queryKey: sessionQuery.queryKey })?.setState(ended);
    await user.click(within(screen.getByRole("navigation", { name: "Settings" })).getByRole("link", { name: "Profile" }));
    await waitFor(() => expect(window.location.pathname).toBe("/sign-in"));
    expect(nextOf()).toBe(PROFILE);
  });
});

describe("a session that ended, found by pointing at a link", () => {
  it("sends the person to sign in and back to the page they are on", async () => {
    const { user } = await openProfile();
    on("GET", "me/notifications", () => {
      signedOut();
      return apiError(401, "authentication", "Sign in to continue.");
    });
    await user.hover(within(screen.getByRole("navigation", { name: "Settings" })).getByRole("link", { name: "Notifications" }));
    await waitFor(() => expect(window.location.pathname).toBe("/sign-in"));
    expect(nextOf()).toBe(PROFILE);
  });
});

describe("a session that ended while no tab was open", () => {
  const DRAFT = "kaeso:playground-draft:proj_checkout";
  beforeEach(() => {
    window.localStorage.setItem("kaeso:owner", whoAmI().user.id);
    window.localStorage.setItem(DRAFT, "Summarise order 4471");
    on("GET", "auth/methods", methods());
  });

  it.each(["/orgs/org_northwind", "/sign-in", "/device"])("leaves no notes to whoever opens %s next", async (path) => {
    signedOut();
    await renderApp(path);
    await waitFor(() => expect(window.location.pathname).toBe("/sign-in"));
    expect(window.localStorage.getItem(DRAFT)).toBeNull();
    expect(window.localStorage.getItem("kaeso:owner")).toBe("");
  });

  it("keeps what a sign-in under way needs", async () => {
    signedOut();
    window.sessionStorage.setItem("kaeso:invite", "inv_token");
    window.sessionStorage.setItem("kaeso:app-return", "/orgs/org_northwind");
    await renderApp("/sign-in?next=%2Finvite");
    await screen.findByRole("textbox", { name: "Email" });
    expect(window.localStorage.getItem(DRAFT)).toBeNull();
    expect(window.sessionStorage.getItem("kaeso:invite")).toBe("inv_token");
    expect(window.sessionStorage.getItem("kaeso:app-return")).toBe("/orgs/org_northwind");
  });

  it("leaves none to somebody whose own session came without the sign-in page, as an emailed link's does", async () => {
    signedIn({ session: whoAmI({ user: account({ id: "usr_grace" }) }) });
    on("GET", "me", me());
    await renderApp(PROFILE);
    await screen.findByRole("textbox", { name: "Name" });
    expect(window.localStorage.getItem(DRAFT)).toBeNull();
    expect(window.localStorage.getItem("kaeso:owner")).toBe("usr_grace");
  });

  it("keeps them while the gateway only can't be reached", async () => {
    on("GET", "auth/session", () => apiError(503, "unavailable", "Kaeso can't reach its database right now; try again shortly."));
    await renderApp("/sign-in");
    await screen.findByRole("textbox", { name: "Email" });
    expect(window.localStorage.getItem(DRAFT)).toBe("Summarise order 4471");
  });
});
