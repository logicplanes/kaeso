import { describe, expect, it, vi } from "vitest";
import { screen, waitFor } from "@testing-library/react";
import { signedIn, signedOut } from "~/test/fixtures";
import { agents, grantable } from "~/test/fixtures/agents";
import { apiError, on, requests } from "~/test/network";
import { renderApp } from "~/test/render";

function request() {
  on("POST", "me/agent-requests/view", { client: "Kaeso CLI", redirect_host: null, device: true, expires_at: "2026-10-15T12:15:00Z" });
  on("GET", "me/agents/catalogue", agents);
  on("GET", "me/agents/grantable", grantable());
}

describe("signing in a device with its code", () => {
  it("sends a signed-out visitor to sign in and back, keeping the code out of every address", async () => {
    signedOut();
    await renderApp("/device#user_code=BCDF-GHJK");
    await waitFor(() => expect(window.location.pathname).toBe("/sign-in"));
    expect(window.location.search).toBe("?next=%2Fdevice");
    expect(window.location.hash).toBe("");
    expect(sessionStorage.getItem("kaeso.device.code")).toBe("BCDF-GHJK");
  });

  it("fills in the code that waited through the sign-in, once", async () => {
    signedIn();
    sessionStorage.setItem("kaeso.device.code", "BCDF-GHJK");
    await renderApp("/device");
    expect(await screen.findByLabelText("Code")).toHaveValue("BCDF-GHJK");
    expect(sessionStorage.getItem("kaeso.device.code")).toBeNull();
  });

  it("still takes a typed code in a browser that blocks storage", async () => {
    signedIn();
    const blocked = () => {
      throw new DOMException("blocked", "SecurityError");
    };
    vi.spyOn(Storage.prototype, "getItem").mockImplementation(blocked);
    vi.spyOn(Storage.prototype, "removeItem").mockImplementation(blocked);
    await renderApp("/device");
    expect(await screen.findByLabelText("Code")).toHaveValue("");
    vi.restoreAllMocks();
  });

  it("sends a signed-out visitor without a code to sign in and back", async () => {
    signedOut();
    await renderApp("/device");
    await waitFor(() => expect(window.location.pathname).toBe("/sign-in"));
    expect(new URLSearchParams(window.location.search).get("next")).toBe("/device");
  });

  it("waits for the whole code, then opens the consent page with the device's warning", async () => {
    signedIn();
    request();
    on("POST", "me/agent-requests/device", { request: "req_tok" });
    const { user } = await renderApp("/device");
    expect(await screen.findByRole("heading", { name: "Sign in a device" })).toBeInTheDocument();
    expect(screen.getByText("Enter the code your device or terminal shows.")).toBeInTheDocument();
    const next = screen.getByRole("button", { name: "Continue" });
    expect(next).toBeDisabled();
    await user.type(screen.getByLabelText("Code"), "bcdf-ghj");
    expect(next).toBeDisabled();
    await user.type(screen.getByLabelText("Code"), "k");
    await user.click(next);
    expect(await screen.findByRole("heading", { name: "Connect Kaeso CLI" })).toBeInTheDocument();
    expect(requests("POST", "me/agent-requests/device").map((r) => r.body)).toEqual([{ user_code: "bcdf-ghjk" }]);
    expect(window.location.pathname).toBe("/authorize");
    expect(screen.getByText("Continue only if you started this sign-in")).toBeInTheDocument();
    expect(screen.getByText("A code someone sent you would give their device this access to your account.")).toBeInTheDocument();
    expect(screen.getByText("Signed in as owner@example.com")).toBeInTheDocument();
  });

  it("fills in the code of a link but sends it only when the person continues", async () => {
    signedIn();
    request();
    on("POST", "me/agent-requests/device", { request: "req_tok" });
    const { user } = await renderApp("/device#user_code=BCDF-GHJK");
    expect(await screen.findByLabelText("Code")).toHaveValue("BCDF-GHJK");
    expect(window.location.hash).toBe("");
    expect(requests("POST", "me/agent-requests/device")).toEqual([]);
    await user.click(screen.getByRole("button", { name: "Continue" }));
    expect(await screen.findByRole("heading", { name: "Connect Kaeso CLI" })).toBeInTheDocument();
  });

  it("says when no sign-in waits for the code", async () => {
    signedIn();
    on("POST", "me/agent-requests/device", () =>
      apiError(400, "invalid_request", "No sign-in is waiting for this code; check it or start the sign-in again.", { param: "user_code" }),
    );
    const { user } = await renderApp("/device#user_code=BCDF-GHJK");
    await user.click(await screen.findByRole("button", { name: "Continue" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("No sign-in is waiting for this code; check it or start the sign-in again.");
  });

  it("waits for eight of the code's letters, so digits never reach the gateway", async () => {
    signedIn();
    const { user } = await renderApp("/device");
    await user.type(await screen.findByLabelText("Code"), "1111-1111");
    expect(screen.getByRole("button", { name: "Continue" })).toBeDisabled();
  });

  it("tells the person to go back to the device once it is connected", async () => {
    signedIn();
    request();
    on("POST", "me/agent-requests/approve", { redirect_to: null, agent: "agt_new" });
    const { user } = await renderApp("/authorize#request=req_tok");
    await user.click(await screen.findByRole("button", { name: "Authorize" }));
    expect(await screen.findByRole("heading", { name: "Kaeso CLI is connected" })).toBeInTheDocument();
    expect(screen.getByText("Go back to the device or terminal that showed the code; you can close this tab.")).toBeInTheDocument();
  });

  it("says the device got no access after a denial", async () => {
    signedIn();
    request();
    on("POST", "me/agent-requests/deny", { redirect_to: null, agent: null });
    const { user } = await renderApp("/authorize#request=req_tok");
    await user.click(await screen.findByRole("button", { name: "Deny" }));
    expect(await screen.findByRole("heading", { name: "Sign-in denied" })).toBeInTheDocument();
    expect(screen.getByText("Kaeso CLI got no access; you can close this tab.")).toBeInTheDocument();
  });
});
