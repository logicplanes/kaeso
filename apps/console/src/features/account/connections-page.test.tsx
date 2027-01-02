import { act, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { PersonConnectionView } from "~/api/generated/types";
import { ORG, signedIn } from "~/test/fixtures";
import { notifications } from "~/test/fixtures/org";
import { mcpConnection } from "~/test/fixtures/mcp";
import { apiError, noContent, on, page, requests } from "~/test/network";
import { atFixtureTime } from "~/test/clock";
import { renderApp } from "~/test/render";
import { inTheApp } from "~/test/shell";

const MINE = "me/mcp-connections";
const ONE = `${MINE}/:server`;
const PATH = "/settings/account/connections";

function person(o: Partial<PersonConnectionView> = {}): PersonConnectionView {
  return { server: "mcp_x", server_name: "X", server_handle: "x", org: ORG, auth_method: "oauth", connection: null, ...o };
}

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

describe("Account › Connections", () => {
  it("lists the servers that ask for your own account, with how you're connected", async () => {
    signedIn();
    on(
      "GET",
      MINE,
      page([
        person(),
        person({
          server: "mcp_github",
          server_name: "GitHub",
          auth_method: "header",
          connection: mcpConnection({ kind: "header", header_name: "X-Api-Key", account: null }),
        }),
        person({ server: "mcp_drive", server_name: "Drive", connection: mcpConnection({ signed_out: true }) }),
        person({ server: "mcp_mail", server_name: "Mail", org: "org_gone", connection: mcpConnection() }),
      ]),
    );
    await renderApp(PATH);
    expect(await screen.findByRole("heading", { name: "Connections" })).toBeInTheDocument();
    expect(screen.getByText("Not connected")).toBeInTheDocument();
    expect(screen.getByText("Connected")).toBeInTheDocument();
    expect(screen.getByText("Signed out")).toBeInTheDocument();
    expect(screen.getByText("Connected as @kaesoapp")).toBeInTheDocument();
    expect(screen.getAllByText("Northwind Labs").length).toBeGreaterThan(0);
    expect(screen.getByText("org_gone · never used")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Replace secret" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Sign in again" })).toBeInTheDocument();
    expect(screen.getAllByRole("button", { name: "Disconnect" })).toHaveLength(3);
  });

  it("connects a secret header", async () => {
    signedIn();
    on("GET", MINE, page([person({ auth_method: "header" })]));
    on("POST", ONE, { redirect_url: null, connection: person({ auth_method: "header", connection: mcpConnection({ kind: "header" }) }) });
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Connect" }));
    const dialog = await screen.findByRole("dialog", { name: "Connect to X" });
    expect(within(dialog).getByRole("textbox", { name: "Header" })).toHaveValue("Authorization");
    await user.clear(within(dialog).getByRole("textbox", { name: "Header" }));
    await user.type(within(dialog).getByRole("textbox", { name: "Header" }), "X-Api-Key");
    await user.type(within(dialog).getByLabelText("Value"), "k-1");
    await user.click(within(dialog).getByRole("button", { name: "Connect" }));
    expect(await notifications().findByText("Connected to X")).toBeInTheDocument();
    expect(requests("POST", ONE)[0]?.body).toEqual({ header: { name: "X-Api-Key", value: "k-1" } });
  });

  it("connects from the keyboard, but not before the value is there", async () => {
    signedIn();
    on("GET", MINE, page([person({ auth_method: "header" })]));
    on("POST", ONE, { redirect_url: null, connection: person({ auth_method: "header", connection: mcpConnection({ kind: "header" }) }) });
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Connect" }));
    const dialog = await screen.findByRole("dialog", { name: "Connect to X" });
    await user.click(within(dialog).getByLabelText("Value"));
    await user.keyboard("{Meta>}{Enter}{/Meta}");
    expect(requests("POST", ONE)).toEqual([]);
    await user.keyboard("k-1{Meta>}{Enter}{/Meta}");
    expect(await notifications().findByText("Connected to X")).toBeInTheDocument();
    expect(requests("POST", ONE).map((r) => r.body)).toEqual([{ header: { name: "Authorization", value: "k-1" } }]);
  });

  it("asks for the header before connecting, and closes without connecting", async () => {
    signedIn();
    on("GET", MINE, page([person({ auth_method: "header", connection: mcpConnection({ kind: "header", header_name: "X-Api-Key" }) })]));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Replace secret" }));
    const dialog = await screen.findByRole("dialog", { name: "Connect to X" });
    expect(within(dialog).getByRole("textbox", { name: "Header" })).toHaveValue("X-Api-Key");
    expect(within(dialog).getByRole("button", { name: "Connect" })).toHaveAttribute("aria-disabled", "true");
    await user.clear(within(dialog).getByRole("textbox", { name: "Header" }));
    await user.click(within(dialog).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(requests("POST", ONE)).toHaveLength(0);
  });

  it("signs in with OAuth at the server", async () => {
    signedIn();
    const assign = vi.spyOn(window.location, "assign").mockImplementation(() => undefined);
    on("GET", MINE, page([person(), person({ server: "mcp_drive", server_name: "Drive" })]));
    let answer: (v: unknown) => void = () => undefined;
    on("POST", ONE, () => new Promise((resolve) => (answer = resolve)));
    const { user } = await renderApp(PATH);
    await user.click((await screen.findAllByRole("button", { name: "Connect" }))[0] as HTMLElement);
    await waitFor(() => expect(requests("POST", ONE)).toHaveLength(1));
    answer({ redirect_url: "https://auth.x.example/authorize?state=s", connection: person() });
    await waitFor(() => expect(assign).toHaveBeenCalledWith("https://auth.x.example/authorize?state=s"));
    expect(requests("POST", ONE)[0]?.body).toEqual({ oauth: true });
    on("POST", ONE, { redirect_url: null, connection: person() });
    await user.click(screen.getAllByRole("button", { name: "Connect" })[1] as HTMLElement);
    await waitFor(() => expect(requests("POST", ONE)).toHaveLength(2));
    expect(assign).toHaveBeenCalledTimes(1);
  });

  it("signs in with OAuth in the browser from a Kaeso app and shows the connection by itself", async () => {
    const posted = inTheApp();
    signedIn();
    const assign = vi.spyOn(window.location, "assign").mockImplementation(() => undefined);
    let mine = person();
    on("GET", MINE, () => page([mine]));
    on("POST", ONE, { redirect_url: "https://auth.x.example/authorize?state=s", connection: mine });
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Connect" }));
    expect(await screen.findByText("Waiting for the sign-in in your browser…")).toBeInTheDocument();
    expect(posted.filter((m) => m["type"] === "open-link")).toEqual([{ type: "open-link", url: "https://auth.x.example/authorize?state=s" }]);
    expect(assign).not.toHaveBeenCalled();

    mine = person({ connection: mcpConnection() });
    expect(await notifications().findByText("Signed in to X", {}, { timeout: 5000 })).toBeInTheDocument();
    expect(screen.queryByText("Waiting for the sign-in in your browser…")).not.toBeInTheDocument();
    expect(screen.getByText("Connected as @kaesoapp")).toBeInTheDocument();
  });

  it("opens a sign-in of this install itself, which an app never hands to the browser", async () => {
    const posted = inTheApp();
    signedIn();
    const assign = vi.spyOn(window.location, "assign").mockImplementation(() => undefined);
    const own = `${window.location.origin}/oauth/authorize?state=s`;
    on("GET", MINE, page([person()]));
    on("POST", ONE, { redirect_url: own, connection: person() });
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Connect" }));
    await waitFor(() => expect(assign).toHaveBeenCalledWith(own));
    expect(posted.filter((m) => m["type"] === "open-link")).toEqual([]);
    expect(screen.queryByText("Waiting for the sign-in in your browser…")).not.toBeInTheDocument();
  });

  it("stops waiting for the browser when the sign-in's time is over", async () => {
    inTheApp();
    signedIn();
    on("GET", MINE, page([person()]));
    on("POST", ONE, { redirect_url: "https://auth.x.example/authorize?state=s", connection: person() });
    await renderApp(PATH);
    const connect = await screen.findByRole("button", { name: "Connect" });
    vi.useFakeTimers({ now: Date.now(), toFake: ["setTimeout", "clearTimeout", "Date"] });
    await act(async () => {
      connect.click();
      for (let i = 0; i < 10; i++) await vi.advanceTimersByTimeAsync(0);
    });
    expect(screen.getByText("Waiting for the sign-in in your browser…")).toBeInTheDocument();
    await act(() => vi.advanceTimersByTimeAsync(10 * 60_000));
    expect(notifications().getByText("The sign-in took too long; start it again.")).toBeInTheDocument();
    expect(screen.getByText("Not connected")).toBeInTheDocument();
  });

  it("signs in in its own window, as before, in an earlier Kaeso app", async () => {
    const posted = inTheApp({});
    signedIn();
    const assign = vi.spyOn(window.location, "assign").mockImplementation(() => undefined);
    on("GET", MINE, page([person()]));
    on("POST", ONE, { redirect_url: "https://auth.x.example/authorize?state=s", connection: person() });
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Connect" }));
    await waitFor(() => expect(assign).toHaveBeenCalledWith("https://auth.x.example/authorize?state=s"));
    expect(posted.filter((m) => m["type"] === "open-link")).toEqual([]);
  });

  it.each(["javascript:void(0)//", "data:text/html,Kaeso", "kaeso-app://sign-in"])("stays in the console when the sign-in address is %s", async (address) => {
    signedIn();
    const assign = vi.spyOn(window.location, "assign").mockImplementation(() => undefined);
    on("GET", MINE, page([person()]));
    on("POST", ONE, { redirect_url: address, connection: person() });
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Connect" }));
    expect(await notifications().findByText("The sign-in address can't be opened; check the server.")).toBeInTheDocument();
    expect(assign).not.toHaveBeenCalled();
  });

  it("disconnects, and closes the confirmation when that fails", async () => {
    signedIn();
    on("GET", MINE, page([person({ connection: mcpConnection() })]));
    on("DELETE", ONE, noContent);
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Disconnect" }));
    let alert = await screen.findByRole("alertdialog", { name: "Disconnect server?" });
    await user.click(within(alert).getByRole("button", { name: "Disconnect" }));
    expect(await notifications().findByText("Disconnected from X")).toBeInTheDocument();
    on("DELETE", ONE, apiError(404, "not_found", "No such connection, or you cannot see it."));
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
    await user.click(screen.getByRole("button", { name: "Disconnect" }));
    alert = await screen.findByRole("alertdialog", { name: "Disconnect server?" });
    await user.click(within(alert).getByRole("button", { name: "Disconnect" }));
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
  });

  it("says how a sign-in ended and forgets it", async () => {
    signedIn();
    on("GET", MINE, page([person({ connection: mcpConnection() })]));
    await renderApp(`${PATH}?server=mcp_x&result=connected`);
    expect(await notifications().findByText("Signed in to X")).toBeInTheDocument();
    await waitFor(() => expect(window.location.search).toBe(""));
  });

  it("explains an account no server asks for", async () => {
    signedIn();
    on("GET", MINE, page([]));
    await renderApp(PATH);
    expect(await screen.findByRole("heading", { name: "No connections yet" })).toBeInTheDocument();
    expect(screen.getByText("MCP servers where you sign in with your own account appear here.")).toBeInTheDocument();
  });

  it("says when your connections couldn't load", async () => {
    signedIn();
    on("GET", MINE, apiError(403, "permission_denied", "You can't see these connections."));
    await renderApp(PATH);
    expect(await screen.findByText("Your connections couldn't load")).toBeInTheDocument();
  });

  describe("at the fixture time", () => {
    atFixtureTime();

    it("says when each connection was last used, and shows when it was signed in and renews", async () => {
      signedIn();
      on(
        "GET",
        MINE,
        page([
          person({ connection: mcpConnection({ last_used_at: "2026-10-15T09:00:00Z" }) }),
          person({
            server: "mcp_github",
            server_name: "GitHub",
            auth_method: "header",
            connection: mcpConnection({ kind: "header", header_name: "X-Api-Key", account: null, expires_at: null }),
          }),
        ]),
      );
      const { user } = await renderApp(PATH);
      expect(await screen.findByText("Northwind Labs · last used 3 h ago")).toBeInTheDocument();
      expect(screen.getByText("Northwind Labs · never used")).toBeInTheDocument();

      const details = (i: number) => screen.getAllByRole("button", { name: "Details" })[i] as HTMLElement;
      await user.click(details(0));
      let dialog = await screen.findByRole("dialog", { name: "X" });
      expect(within(dialog).getByText("Signed in").nextSibling).toHaveTextContent("1 h ago");
      expect(within(dialog).getByText("Renews").nextSibling).toHaveTextContent("in 1 h");
      expect(within(dialog).getByText("Last used").nextSibling).toHaveTextContent("3 h ago");
      expect(within(dialog).queryByText("Header")).not.toBeInTheDocument();
      await user.click(within(dialog).getByRole("button", { name: "Close" }));
      await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());

      await user.click(details(1));
      dialog = await screen.findByRole("dialog", { name: "GitHub" });
      expect(within(dialog).getByText("Header").nextSibling).toHaveTextContent("X-Api-Key: …a1b2");
      expect(within(dialog).queryByText("Renews")).not.toBeInTheDocument();
      expect(within(dialog).getByText("Last used").nextSibling).toHaveTextContent("Never");
    });
  });

  it("offers no details for a server you haven't connected", async () => {
    signedIn();
    on("GET", MINE, page([person()]));
    await renderApp(PATH);
    expect(await screen.findByRole("button", { name: "Connect" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Details" })).not.toBeInTheDocument();
    expect(screen.queryByText(/· never used/)).not.toBeInTheDocument();
  });
});
