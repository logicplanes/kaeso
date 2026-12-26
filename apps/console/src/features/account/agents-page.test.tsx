import { describe, expect, it } from "vitest";
import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { ORG, OTHER_PROJECT, PROJECT, signedIn } from "~/test/fixtures";
import { AGENT, agentView, agents, grantable } from "~/test/fixtures/agents";
import { apiError, noContent, on, page, requests } from "~/test/network";
import { renderApp } from "~/test/render";
import { hoverReason } from "~/test/fixtures/org";

function agentApi(view = agentView()) {
  on("GET", "me/agents/:agent", view);
  on("GET", "me/agents", { data: [view], has_more: false, next_cursor: null });
  on("GET", "me/agents/catalogue", agents);
  on("GET", "me/agents/grantable", grantable());
  on(
    "GET",
    "me/agents/:agent/activity",
    page([
      {
        id: "act_1",
        at: "2026-10-15T11:00:00Z",
        tool: "get_org_usage",
        org_id: ORG,
        project_id: null,
        target: null,
        status: 200,
        result: "ok",
        ip: "203.0.113.7",
      },
      {
        id: "act_2",
        at: "2026-10-15T10:00:00Z",
        tool: "post_org_projects",
        org_id: ORG,
        project_id: null,
        target: null,
        status: 403,
        result: "insufficient_rights",
        ip: null,
      },
    ]),
  );
}

describe("the agents tab", () => {
  it("lists agents with their model, summary and dates", async () => {
    signedIn();
    agentApi();
    await renderApp("/settings/account/agents");
    expect(await screen.findByText("Release helper")).toBeInTheDocument();
    expect(screen.getByText("Claude", { selector: "span" })).toBeInTheDocument();
    expect(await screen.findByText(/^Manages .* in Northwind\.$/)).toBeInTheDocument();
    expect(screen.getByText(/^Added .* · used .+$/)).toBeInTheDocument();
    expect(screen.getByText(`${window.location.origin}/mcp`)).toBeInTheDocument();
  });

  it("shows a client's logo alone, named by the button that adds Kaeso to it", async () => {
    signedIn();
    agentApi();
    const { user } = await renderApp("/settings/account/agents");
    const add = await screen.findByRole("button", { name: "Add to GitHub Copilot" });
    await waitFor(() => expect(add.querySelector("img")).toHaveAttribute("src", expect.stringContaining("github-copilot")));
    expect(add).toHaveTextContent(/^$/);
    await user.hover(add);
    expect(await screen.findByRole("tooltip")).toHaveTextContent("Add to GitHub Copilot");
  });

  it("shows how to add this instance's MCP server to Claude, Grok Build and GitHub Copilot", async () => {
    signedIn();
    agentApi();
    const { user } = await renderApp("/settings/account/agents");
    const url = `${window.location.origin}/mcp`;
    await user.click(await screen.findByRole("button", { name: "Add to Claude" }));
    let dialog = await screen.findByRole("dialog", { name: "Add Kaeso to Claude" });
    const connector = new URL(within(dialog).getByRole("link", { name: "Add to Claude (opens in a new tab)" }).getAttribute("href") ?? "");
    expect(`${connector.origin}${connector.pathname}`).toBe("https://claude.ai/customize/connectors");
    expect(connector.searchParams.get("modal")).toBe("add-custom-connector");
    expect(connector.searchParams.get("connectorName")).toBe("Kaeso");
    expect(connector.searchParams.get("connectorUrl")).toBe(url);
    expect(within(dialog).getByText("In Claude Code, connect the server, then run /mcp to sign in.")).toBeInTheDocument();
    await waitFor(() => expect(dialog).toHaveTextContent(`claude mcp add --transport http --scope user kaeso ${url}`));
    expect(within(dialog).getByText("Optional: the plugin adds Kaeso's skill, which teaches your agent how to use the tools.")).toBeInTheDocument();
    await waitFor(() => expect(dialog).toHaveTextContent("/plugin install kaeso --marketplace logicplanes/kaeso"));
    expect(within(dialog).queryByRole("tab")).toBeNull();
    await user.click(within(dialog).getAllByRole("button", { name: "Close" }).at(-1) as HTMLElement);
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());

    await user.click(screen.getByRole("button", { name: "Add to Grok Build" }));
    dialog = await screen.findByRole("dialog", { name: "Add Kaeso to Grok Build" });
    const grokBuild = new URL(within(dialog).getByRole("link", { name: "Add to Grok Build" }).getAttribute("href") ?? "");
    expect(`${grokBuild.protocol}//${grokBuild.host}${grokBuild.pathname}`).toBe("cursor://anysphere.cursor-deeplink/mcp/install");
    expect(grokBuild.searchParams.get("name")).toBe("kaeso");
    expect(JSON.parse(atob(grokBuild.searchParams.get("config") ?? ""))).toEqual({ url });
    expect(within(dialog).getByText("Grok Build (formerly Cursor) adds the server and asks you to sign in in its MCP settings.")).toBeInTheDocument();
    expect(within(dialog).getByText(`Or install Kaeso from the Grok Build Marketplace and enter ${window.location.origin} as KAESO_URL.`)).toBeInTheDocument();
    await user.click(within(dialog).getAllByRole("button", { name: "Close" }).at(-1) as HTMLElement);
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());

    await user.click(screen.getByRole("button", { name: "Add to GitHub Copilot" }));
    dialog = await screen.findByRole("dialog", { name: "Add Kaeso to GitHub Copilot" });
    const vscode = within(dialog).getByRole("link", { name: "Add to VS Code" }).getAttribute("href") ?? "";
    expect(JSON.parse(decodeURIComponent(vscode.slice("vscode:mcp/install?".length)))).toEqual({ name: "kaeso", type: "http", url });
    expect(within(dialog).getByRole("link", { name: "Documentation (opens in a new tab)" })).toHaveAttribute("href", "https://docs.kaeso.app/api/mcp");
  });

  it("keeps CLI sign-ins manageable without a model badge or a stray separator", async () => {
    signedIn();
    agentApi(agentView({ name: "Kaeso CLI", client: "Kaeso CLI", model: "unknown" }));
    const { user } = await renderApp("/settings/account/agents");
    const entry = await screen.findByRole("link", { name: /Kaeso CLI/ });
    expect(entry).not.toHaveTextContent("Unknown model");
    expect(screen.getByText(`kaeso login ${window.location.origin}`)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Copy the CLI sign-in command" })).toBeInTheDocument();
    await user.click(entry);
    expect(await screen.findByRole("heading", { name: "Kaeso CLI" })).toBeInTheDocument();
    expect(screen.getByText("Added")).toBeInTheDocument();
    expect(screen.queryByText("Model family")).not.toBeInTheDocument();
    expect(screen.queryByText("App")).not.toBeInTheDocument();
    expect(screen.queryByText(/Unknown model/)).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Save" })).not.toBeInTheDocument();
    await user.clear(screen.getByLabelText("Name"));
    await hoverReason(user, screen.getByRole("button", { name: "Save" }), "Enter a name");
  });

  it("says how to connect one when there are none", async () => {
    signedIn();
    agentApi();
    on("GET", "me/agents", { data: [], has_more: false, next_cursor: null });
    await renderApp("/settings/account/agents");
    expect(await screen.findByText("None yet; agents are Kaeso CLI and MCP clients that act for you, with the rights you give them.")).toBeInTheDocument();
  });

  it("keeps the registered client visible after a CLI sign-in is renamed", async () => {
    signedIn();
    agentApi(agentView({ name: "Build machine", client: "Kaeso CLI", model: "unknown" }));
    const { user } = await renderApp("/settings/account/agents");
    const entry = await screen.findByRole("link", { name: /Build machine/ });
    expect(entry).toHaveTextContent("Kaeso CLI");
    await user.click(entry);
    expect(await screen.findByText("App")).toBeInTheDocument();
    expect(screen.getByText("Kaeso CLI")).toBeInTheDocument();
  });

  it("renames an agent and shows its tool calls", async () => {
    signedIn();
    agentApi();
    on("PATCH", "me/agents/:agent", agentView({ name: "Ops" }));
    const { user } = await renderApp(`/settings/account/agents/${AGENT}`);
    expect(await screen.findByText("get_org_usage")).toBeInTheDocument();
    expect(screen.getByText(/^Missing a right · /)).toBeInTheDocument();
    const name = screen.getByLabelText("Name");
    await user.clear(name);
    await user.type(name, "Ops");
    await user.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(requests("PATCH", "me/agents/:agent").map((r) => r.body)).toEqual([{ name: "Ops" }]));
  });

  it("keeps the name in a settings row with its Save beside it, like the profile's name", async () => {
    signedIn();
    agentApi();
    on("PATCH", "me/agents/:agent", agentView({ name: "Ops" }));
    const { user } = await renderApp(`/settings/account/agents/${AGENT}`);
    const name = await screen.findByLabelText("Name");
    await user.clear(name);
    await user.type(name, "Ops");
    expect(name.closest("[data-row-control]")).toContainElement(screen.getByRole("button", { name: "Save" }));
    fireEvent.keyDown(name, { key: "Enter", isComposing: true });
    expect(requests("PATCH", "me/agents/:agent"), "an Enter that confirms an input method's word doesn't save").toHaveLength(0);
    await user.type(name, "{Enter}");
    await waitFor(() => expect(requests("PATCH", "me/agents/:agent").map((r) => r.body)).toEqual([{ name: "Ops" }]));
  });

  it("lets go of a right the agent asked for without a question, and asks once a name was entered", async () => {
    signedIn();
    agentApi();
    const { user, router } = await renderApp(`/settings/account/agents/${AGENT}?add=limits.manage&org=${ORG}&project=${PROJECT}`);
    await user.click(within(await screen.findByRole("dialog", { name: "Customize Release helper" })).getByRole("button", { name: "Done" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    await act(() => router.navigate({ to: "/settings/account/agents" }));
    expect(router.state.location.pathname).toBe("/settings/account/agents");
    await act(() => router.navigate({ to: "/settings/account/agents/$agent", params: { agent: AGENT } }));
    await user.type(await screen.findByRole("textbox", { name: "Name" }), " 2");
    act(() => void router.navigate({ to: "/settings/account/agents" }));
    expect(await screen.findByRole("alertdialog", { name: "Close without saving?" })).toBeInTheDocument();
  });

  it("adds the right an agent asked for once the person saves", async () => {
    signedIn();
    agentApi();
    on("PUT", "me/agents/:agent/rights", agentView());
    const { user } = await renderApp(`/settings/account/agents/${AGENT}?add=limits.manage&org=${ORG}&project=${PROJECT}`);
    expect(await screen.findByText("The agent asks for Manage limits")).toBeInTheDocument();
    const dialog = await screen.findByRole("dialog", { name: "Customize Release helper" });
    expect(within(dialog).getByRole("group", { name: "Rights in Northwind" })).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Done" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    await user.click(screen.getByRole("button", { name: "Save rights" }));
    await waitFor(() => expect(requests("PUT", "me/agents/:agent/rights")).toHaveLength(1));
    const [sent] = requests("PUT", "me/agents/:agent/rights").map(
      (r) => r.body as { customized: boolean; orgs: { org: string; projects: { rights: string[] } }[] },
    );
    expect(sent?.customized).toBe(true);
    expect(sent?.orgs.find((o) => o.org === ORG)?.projects.rights).toEqual(expect.arrayContaining(["limits.manage", "limits.view"]));
  });

  it("opens the rights editor from Customize", async () => {
    signedIn();
    agentApi();
    const { user } = await renderApp(`/settings/account/agents/${AGENT}`);
    await user.click(await screen.findByRole("button", { name: "Customize" }));
    expect(await screen.findByRole("dialog", { name: "Customize Release helper" })).toBeInTheDocument();
  });

  it("revokes an agent after asking", async () => {
    signedIn();
    agentApi();
    on("DELETE", "me/agents/:agent", noContent);
    const { user } = await renderApp(`/settings/account/agents/${AGENT}`);
    await user.click(await screen.findByRole("button", { name: "Revoke" }));
    expect(await screen.findByText("Revoke access?")).toBeInTheDocument();
    await user.click(within(screen.getByRole("alertdialog")).getByRole("button", { name: "Revoke" }));
    await waitFor(() => expect(requests("DELETE", "me/agents/:agent")).toHaveLength(1));
    await waitFor(() => expect(window.location.pathname).toBe("/settings/account/agents"));
  });

  it("says when the agents couldn't load", async () => {
    signedIn();
    agentApi(agentView({ last_used_at: null }));
    on("GET", "me/agents", apiError(500, "internal", "Something went wrong in the gateway; report request req_1 to your admin."));
    await renderApp("/settings/account/agents");
    expect(await screen.findByText("Your agents couldn't load")).toBeInTheDocument();
  });

  it("says when an agent was never used", async () => {
    signedIn();
    agentApi(agentView({ last_used_at: null }));
    await renderApp(`/settings/account/agents/${AGENT}`);
    expect(await screen.findByText("Model family")).toBeInTheDocument();
    expect(screen.getByText("Claude")).toBeInTheDocument();
    expect(screen.getByText("Never")).toBeInTheDocument();
  });

  it("says when an agent is gone", async () => {
    signedIn();
    agentApi();
    on("GET", "me/agents/:agent", apiError(404, "not_found", "No such agent, or you cannot see it."));
    await renderApp(`/settings/account/agents/${AGENT}`);
    expect(await screen.findByText("This agent was revoked or doesn't exist.")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Back to agents" })).toHaveAttribute("href", "/settings/account/agents");
  });

  it("says when an agent couldn't load", async () => {
    signedIn();
    agentApi();
    on("GET", "me/agents/:agent", apiError(503, "unavailable", "Kaeso cannot reach its database right now; try again shortly."));
    await renderApp(`/settings/account/agents/${AGENT}`);
    expect(await screen.findByText("This agent couldn't load")).toBeInTheDocument();
  });

  it("asks before saving sensitive rights and can discard changes", async () => {
    signedIn();
    agentApi();
    on("PUT", "me/agents/:agent/rights", agentView());
    on("PATCH", "me/agents/:agent", agentView({ name: "Ops" }));
    const { user } = await renderApp(`/settings/account/agents/${AGENT}`);
    await user.click(await screen.findByRole("radio", { name: "Full access" }));
    await user.click(screen.getByRole("button", { name: "Discard" }));
    expect(screen.getByRole("radio", { name: "Builder" })).toBeChecked();
    await user.click(screen.getByRole("radio", { name: "Full access" }));
    await user.click(screen.getByRole("button", { name: "Save rights" }));
    const dialog = await screen.findByRole("alertdialog");
    expect(within(dialog).getByText(/^It would get .*Delete organization/)).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Cancel" }));
    expect(requests("PUT", "me/agents/:agent/rights")).toHaveLength(0);
    await user.click(screen.getByRole("button", { name: "Save rights" }));
    await user.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Save rights" }));
    await waitFor(() => expect(requests("PUT", "me/agents/:agent/rights")).toHaveLength(1));
    const name = screen.getByLabelText("Name");
    await user.clear(name);
    await user.type(name, "Ops");
    await user.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(requests("PATCH", "me/agents/:agent").map((r) => r.body)).toEqual([{ name: "Ops" }]));
  });

  it("says when the person lacks the right an agent asked for", async () => {
    signedIn();
    agentApi();
    const { user } = await renderApp(`/settings/account/agents/${AGENT}?add=limits.manage&org=${ORG}&project=${OTHER_PROJECT}`);
    expect(await screen.findByText("The agent asks for Manage limits, which you don't hold")).toBeInTheDocument();
    expect(screen.getByText("Ask an admin for it first; an agent never gets more than you hold.")).toBeInTheDocument();
    await user.click(within(await screen.findByRole("dialog")).getByRole("button", { name: "Done" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    const save = screen.getByRole("button", { name: "Save rights" });
    expect(save).toHaveAttribute("aria-disabled", "true");
    await hoverReason(user, save, "No change to save");
    await hoverReason(user, screen.getByRole("button", { name: "Discard" }), "No change to discard");
  });

  it("pages through the activity", async () => {
    signedIn();
    agentApi();
    on("GET", "me/agents/:agent/activity", ({ query }: { query: URLSearchParams }) =>
      query.get("after")
        ? page([
            {
              id: "act_9",
              at: "2026-10-01T11:00:00Z",
              tool: "get_me",
              org_id: null,
              project_id: null,
              target: "usr_ada",
              status: 404,
              result: "not_found",
              ip: null,
            },
          ])
        : page(
            [
              {
                id: "act_1",
                at: "2026-10-15T11:00:00Z",
                tool: "get_org_usage",
                org_id: ORG,
                project_id: null,
                target: null,
                status: 200,
                result: "ok",
                ip: "203.0.113.7",
              },
            ],
            "act_1",
          ),
    );
    const { user } = await renderApp(`/settings/account/agents/${AGENT}`);
    await user.click(await screen.findByRole("button", { name: "Load more" }));
    expect(await screen.findByText(/^not_found · /)).toBeInTheDocument();
  });

  it("names the organization and project each call acted in", async () => {
    signedIn();
    agentApi();
    on(
      "GET",
      "me/agents/:agent/activity",
      page([
        {
          id: "act_p",
          at: "2026-10-15T11:00:00Z",
          tool: "get_project_usage",
          org_id: ORG,
          project_id: PROJECT,
          target: null,
          status: 200,
          result: "ok",
          ip: null,
        },
        {
          id: "act_o",
          at: "2026-10-15T11:00:00Z",
          tool: "get_org_usage",
          org_id: ORG,
          project_id: null,
          target: null,
          status: 200,
          result: "ok",
          ip: null,
        },
        {
          id: "act_g",
          at: "2026-10-15T11:00:00Z",
          tool: "delete_org_credential",
          org_id: "org_gone",
          project_id: "prj_gone",
          target: null,
          status: 200,
          result: "ok",
          ip: null,
        },
        { id: "act_m", at: "2026-10-15T11:00:00Z", tool: "get_me", org_id: null, project_id: null, target: null, status: 200, result: "ok", ip: null },
      ]),
    );
    await renderApp(`/settings/account/agents/${AGENT}`);
    const title = async (tool: string) => (await screen.findByText(tool)).parentElement;
    expect(await title("get_project_usage")).toHaveTextContent(/^get_project_usageNorthwind › Checkout$/);
    expect(await title("get_org_usage")).toHaveTextContent(/^get_org_usageNorthwind$/);
    expect(await title("delete_org_credential")).toHaveTextContent(/^delete_org_credentialorg_gone › prj_gone$/);
    expect(await title("get_me")).toHaveTextContent(/^get_me$/);
  });

  it("names an organization the user can no longer open to an agent from their memberships", async () => {
    signedIn();
    agentApi();
    on("GET", "me/agents/grantable", { ...grantable(), orgs: grantable().orgs.filter((o) => o.id !== ORG) });
    on(
      "GET",
      "me/agents/:agent/activity",
      page([
        {
          id: "act_l",
          at: "2026-10-15T11:00:00Z",
          tool: "get_project_usage",
          org_id: ORG,
          project_id: PROJECT,
          target: null,
          status: 200,
          result: "ok",
          ip: null,
        },
      ]),
    );
    await renderApp(`/settings/account/agents/${AGENT}`);
    expect((await screen.findByText("get_project_usage")).parentElement).toHaveTextContent(/Northwind Labs › proj_\w+$/);
  });

  it("says when there are no tool calls yet, in one line where they would be", async () => {
    signedIn();
    agentApi();
    on("GET", "me/agents/:agent/activity", page([]));
    await renderApp(`/settings/account/agents/${AGENT}`);
    expect(await screen.findByText("No tool calls yet")).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "No tool calls yet" })).not.toBeInTheDocument();
  });

  it("says when the activity couldn't load", async () => {
    signedIn();
    agentApi();
    on("GET", "me/agents/:agent/activity", apiError(503, "unavailable", "Kaeso cannot reach its database right now; try again shortly."));
    await renderApp(`/settings/account/agents/${AGENT}`);
    expect(await screen.findByText("The activity couldn't load")).toBeInTheDocument();
  });
});
