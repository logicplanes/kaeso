import { configure, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { signedIn, signedOut, user as account, whoAmI } from "~/test/fixtures";
import { notifications } from "~/test/fixtures/org";
import { methods } from "~/test/fixtures/public";
import { apiError, on, requests } from "~/test/network";
import { renderApp } from "~/test/render";

const PATH = "/sign-in/server";
const ANSWER = "code=c-1%2F2&state=st_2&iss=https%3A%2F%2Fauth.example.com";
const KEPT = "kaeso:server-sign-in";
const kept = () => new URLSearchParams(window.sessionStorage.getItem(KEPT) ?? "");

afterEach(() => {
  configure({ reactStrictMode: false });
  vi.restoreAllMocks();
});

describe("an MCP server's sign-in that arrives in another browser", () => {
  it("asks for the sign-in to Kaeso first and keeps the answer out of the address", async () => {
    signedOut();
    on("GET", "auth/methods", methods());
    await renderApp(`${PATH}#${ANSWER}`);
    await waitFor(() => expect(window.location.pathname).toBe("/sign-in"));
    expect(new URLSearchParams(window.location.search).get("next")).toBe(PATH);
    expect(window.location.hash).toBe("");
    expect(Object.fromEntries(kept())).toEqual({ code: "c-1/2", state: "st_2", iss: "https://auth.example.com" });
  });

  it("keeps the answer of a server that names no issuer as it came", async () => {
    signedOut();
    on("GET", "auth/methods", methods());
    await renderApp(`${PATH}#code=c&state=st`);
    await waitFor(() => expect(window.location.pathname).toBe("/sign-in"));
    expect(Object.fromEntries(kept())).toEqual({ code: "c", state: "st" });
  });

  it("spends the answer once, also where React runs each effect twice", async () => {
    configure({ reactStrictMode: true });
    signedIn();
    window.sessionStorage.setItem(KEPT, ANSWER);
    const replace = vi.spyOn(window.location, "replace").mockImplementation(() => undefined);
    await renderApp(PATH);
    await waitFor(() => expect(replace).toHaveBeenCalled());
    expect(replace.mock.calls).toEqual([[`/oauth/upstream/callback?${ANSWER}`]]);
  });

  it("goes back to the gateway with the answer once the person has signed in, and only once", async () => {
    signedIn();
    window.sessionStorage.setItem(KEPT, ANSWER);
    const replace = vi.spyOn(window.location, "replace").mockImplementation(() => undefined);
    await renderApp(PATH);
    await waitFor(() => expect(replace).toHaveBeenCalledWith(`/oauth/upstream/callback?${ANSWER}`));
    expect(replace).toHaveBeenCalledTimes(1);
    expect(window.sessionStorage.getItem(KEPT)).toBeNull();
  });

  it("never finishes it as somebody else, and lets the person change the account", async () => {
    signedIn();
    on("GET", "auth/methods", methods());
    const replace = vi.spyOn(window.location, "replace").mockImplementation(() => undefined);
    on("POST", "auth/logout", () => (signedOut(), new Response(null, { status: 204 })));
    const { user } = await renderApp(`${PATH}#${ANSWER}`);
    expect(await screen.findByRole("heading", { name: "Another account started this sign-in" })).toBeInTheDocument();
    expect(screen.getByText("This browser is signed in as owner@example.com. If you started it, sign in with the account you used.")).toBeInTheDocument();
    // Reloading the page tries again.
    expect(kept().get("state")).toBe("st_2");

    await user.click(screen.getByRole("button", { name: "Use another account" }));
    await waitFor(() => expect(window.location.pathname).toBe("/sign-in"));
    expect(requests("POST", "auth/logout")).toHaveLength(1);
    expect(kept().get("state")).toBe("st_2");
    expect(replace).not.toHaveBeenCalled();
  });

  it("asks for the other account without an address when this one has none", async () => {
    signedIn({ session: whoAmI({ user: account({ email: null }) }) });
    await renderApp(`${PATH}#${ANSWER}`);
    expect(await screen.findByText("If you started it, sign in with the account you used.")).toBeInTheDocument();
    expect(screen.queryByText(/This browser is signed in as/)).not.toBeInTheDocument();
  });

  it("forgets the answer when the person cancels", async () => {
    signedIn();
    const { user } = await renderApp(`${PATH}#${ANSWER}`);
    await user.click(await screen.findByRole("link", { name: "Cancel" }));
    await waitFor(() => expect(window.location.pathname).not.toBe(PATH));
    expect(window.sessionStorage.getItem(KEPT)).toBeNull();
  });

  it("stays when signing out fails", async () => {
    signedIn();
    on("POST", "auth/logout", apiError(409, "conflict", "Your session changed; reload the page."));
    const { user } = await renderApp(`${PATH}#${ANSWER}`);
    await user.click(await screen.findByRole("button", { name: "Use another account" }));
    expect((await notifications().findAllByText("Your session changed; reload the page.")).length).toBeGreaterThan(0);
    expect(window.location.pathname).toBe(PATH);
  });

  it("says that a sign-in without an answer has ended", async () => {
    signedOut();
    await renderApp(PATH);
    expect(await screen.findByRole("heading", { name: "This sign-in has ended" })).toBeInTheDocument();
    expect(screen.getByText("Start it again from the MCP server in Kaeso.")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Open Kaeso" })).toHaveAttribute("href", "/");
  });
});
