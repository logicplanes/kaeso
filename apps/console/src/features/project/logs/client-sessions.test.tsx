import { screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { signedIn } from "~/test/fixtures";
import { projectData, projectPath } from "~/test/fixtures/project";
import { SESSION, clientGroup, logEntry, logRow, logsData } from "~/test/fixtures/project-logs";
import { apiError, on, requests } from "~/test/network";
import { renderApp } from "~/test/render";
import { agentLabel, requestClassLabel, shortId } from "./client-sessions";

const PROMPT = "0d6a9f6e-5b7f-4a0e-9a3c-6f1e2b8d4c21";
const AGENT = "agent-7c2e";
const LOGS = "orgs/:org/projects/:project/logs";
const SESSIONS = "orgs/:org/projects/:project/logs/sessions";
const lastQuery = (path: string) => Object.fromEntries(requests("GET", path).at(-1)?.query ?? []);
const sessionQueries = () => requests("GET", SESSIONS).map((r) => Object.fromEntries(r.query));

const session = { id: SESSION, prompt_id: PROMPT, agent_id: null, parent_agent_id: null, agent_type: null, request_class: "main" };
const subagent = { ...session, agent_id: AGENT, agent_type: "Explore", request_class: "subagent" };

describe("client sessions", () => {
  it("names ids, agents and request kinds as people read them", () => {
    expect(shortId(SESSION)).toBe("1f0c6a44");
    expect(shortId("team:reviewer@alpha")).toBe("team:reviewer@alpha");
    expect(shortId("x".repeat(40))).toBe(`${"x".repeat(23)}…`);
    expect(agentLabel(null, null)).toBe("Main agent");
    expect(agentLabel(AGENT, "Explore")).toBe("Explore · agent-7c2e");
    expect(agentLabel(AGENT, null)).toBe("agent-7c2e");
    expect(requestClassLabel("compaction")).toBe("Compaction");
    expect(requestClassLabel("auxiliary")).toBe("Side request");
    expect(requestClassLabel("planning")).toBe("planning");
  });

  it("sums up a session and lists its prompts, then its agents, each a click from its requests", async () => {
    signedIn();
    projectData();
    logsData({
      rows: [logRow({ client_session: session }), logRow({ id: "req_0002", client_session: subagent })],
      sessions: {
        session: [clientGroup()],
        prompt: [
          clientGroup({ id: PROMPT, requests: 9, cost: "1.2", converted_cost: "1.2", request_classes: ["zeta", "subagent", "alpha", "main"] }),
          clientGroup({ id: null, requests: 3, cost: "0.084", converted_cost: "0.084", first_at: "2026-10-15T11:40:00Z", request_classes: ["auxiliary"] }),
        ],
        agent: [
          clientGroup({ id: null, requests: 8, cost: "0.9", converted_cost: "0.9" }),
          clientGroup({ id: AGENT, agent_type: "Explore", requests: 4, cost: "0.384", converted_cost: "0.384", cost_unknown: 1 }),
          clientGroup({ id: "agent-41b9", agent_type: "general-purpose", parent_agent_id: AGENT, requests: 2, request_classes: ["subagent"] }),
        ],
      },
    });
    const { user, router } = await renderApp(projectPath(`logs?client_session=${SESSION}`));

    await waitFor(() => expect(lastQuery(LOGS)).toMatchObject({ client_session: SESSION }));
    expect(await screen.findByText("Session 1f0c6a44")).toBeInTheDocument();
    expect(await screen.findByText("12 requests · 272.6K tokens over 38 min 30 s")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Session 1f0c6a44.*\$1\.28/ })).toBeInTheDocument();
    expect(sessionQueries()).toContainEqual(expect.objectContaining({ client_session: SESSION, by: "prompt", sort: "started" }));

    const prompts = await screen.findByRole("grid", { name: "By prompt" });
    await waitFor(() => expect(within(prompts).getAllByRole("row")).toHaveLength(2));
    const [first, untied] = within(prompts).getAllByRole("row") as [HTMLElement, HTMLElement];
    expect(first).toHaveTextContent(/Prompt 1.*9 requests.*Main conversation · Subagent · alpha · zeta.*\$1\.20/);
    expect(untied).toHaveTextContent(/Without a prompt.*Side request/);
    await user.click(within(first).getAllByRole("gridcell")[0] as HTMLElement);
    await waitFor(() => expect(router.state.location.search).toEqual({ client_session: SESSION, client_prompt: PROMPT }));
    await waitFor(() => expect(lastQuery(LOGS)).toMatchObject({ client_session: SESSION, client_prompt: PROMPT }));
    expect(sessionQueries().every((q) => q.client_prompt === undefined)).toBe(true);
    expect(await within(prompts).findByText("Shown")).toBeInTheDocument();
    await user.click(within(first).getAllByRole("gridcell")[0] as HTMLElement);
    await waitFor(() => expect(router.state.location.search).toEqual({ client_session: SESSION }));

    await user.click(screen.getByRole("radio", { name: "By agent" }));
    const agents = await screen.findByRole("grid", { name: "By agent" });
    await waitFor(() => expect(within(agents).getAllByRole("row")).toHaveLength(3));
    const [main, explore, nested] = within(agents).getAllByRole("row") as [HTMLElement, HTMLElement, HTMLElement];
    expect(main).toHaveTextContent(/Main agent.*8 requests.*Main conversation · Subagent · Side request/);
    expect(explore).toHaveTextContent(/Explore · agent-7c2e.*4 requests.*At least \$0\.384/);
    expect(nested).toHaveTextContent(/general-purpose · agent-41b9.*Started by Explore · agent-7c2e · Subagent/);
    await user.click(within(explore).getAllByRole("gridcell")[0] as HTMLElement);
    await waitFor(() => expect(router.state.location.search).toEqual({ client_session: SESSION, client_agent: AGENT }));
    await user.click(within(explore).getAllByRole("gridcell")[0] as HTMLElement);
    await waitFor(() => expect(router.state.location.search).toEqual({ client_session: SESSION }));

    await user.click(screen.getByRole("radio", { name: "By prompt" }));
    expect(await screen.findByRole("grid", { name: "By prompt" })).toBeInTheDocument();
  });

  it("says when a session's breakdown couldn't load, and keeps the list of its requests", async () => {
    signedIn();
    projectData();
    logsData({ rows: [logRow({ client_session: session })] });
    on("GET", SESSIONS, () => apiError(500, "internal_error", "The gateway hit an error."));
    await renderApp(projectPath(`logs?client_session=${SESSION}`));
    expect(await screen.findByText("The session's breakdown couldn't load.")).toBeInTheDocument();
    expect(screen.getByText("Session 1f0c6a44")).toBeInTheDocument();
    expect(await screen.findAllByRole("row", { name: /200 OK/ })).not.toHaveLength(0);
  });

  it("filters by session from the requests shown, and offers its prompts and agents once one is chosen", async () => {
    signedIn();
    projectData();
    const compaction = { ...session, prompt_id: null, request_class: "compaction" };
    logsData({
      rows: [logRow({ client_session: session }), logRow({ id: "req_0002", client_session: subagent }), logRow({ id: "req_0003", client_session: compaction })],
    });
    const { user, router } = await renderApp(projectPath("logs"));
    await screen.findAllByRole("row", { name: /200 OK/ });
    await user.click(screen.getByRole("button", { name: "Add filter" }));
    expect(screen.queryByRole("menuitem", { name: "Agent" })).not.toBeInTheDocument();
    await user.click(await screen.findByRole("menuitem", { name: "Session" }));
    await user.click(await screen.findByRole("menuitemradio", { name: "1f0c6a44" }));
    await waitFor(() => expect(router.state.location.search).toEqual({ client_session: SESSION }));

    await user.click(screen.getByRole("button", { name: "Add filter" }));
    await user.click(await screen.findByRole("menuitem", { name: "User prompt" }));
    const prompts = await screen.findAllByRole("menuitemradio");
    expect(prompts).toHaveLength(1);
    expect(prompts[0]).toHaveTextContent("0d6a9f6e");
    await user.keyboard("{Escape}{Escape}");

    await user.click(screen.getByRole("button", { name: "Add filter" }));
    await user.click(await screen.findByRole("menuitem", { name: "Agent" }));
    await user.click(await screen.findByRole("menuitemradio", { name: "Explore · agent-7c2e" }));
    await waitFor(() => expect(router.state.location.search).toEqual({ client_session: SESSION, client_agent: AGENT }));

    await user.click(screen.getByRole("button", { name: "Add filter" }));
    await user.click(await screen.findByRole("menuitem", { name: "Request kind" }));
    await user.click(await screen.findByRole("menuitemradio", { name: "Compaction" }));
    await waitFor(() => expect(lastQuery(LOGS)).toMatchObject({ client_session: SESSION, client_agent: AGENT, client_request_class: "compaction" }));

    const toolbar = screen.getByRole("toolbar", { name: "Filter requests" });
    await user.click(within(toolbar).getByRole("button", { name: "Remove the Session filter" }));
    await waitFor(() => expect(router.state.location.search).toEqual({ client_request_class: "compaction" }));
  });

  it("keeps a request kind from the address that Claude Code doesn't name, as it came", async () => {
    signedIn();
    projectData();
    logsData({ rows: [logRow({ client_session: { ...session, request_class: "planning" } })] });
    await renderApp(projectPath("logs?client_request_class=planning"));
    await waitFor(() => expect(lastQuery(LOGS)).toMatchObject({ client_request_class: "planning" }));
    const toolbar = screen.getByRole("toolbar", { name: "Filter requests" });
    expect(within(toolbar).getByRole("group", { name: "Filter: Request kind" })).toHaveTextContent("planning");
  });

  it("names the main agent of a request that names only its session, and an agent without a type by its id", async () => {
    signedIn();
    projectData();
    const bare = { id: SESSION, prompt_id: null, agent_id: null, parent_agent_id: null, agent_type: null, request_class: null };
    const untyped = { ...bare, agent_id: AGENT };
    logsData({
      rows: [logRow({ client_session: bare }), logRow({ id: "req_0002", client_session: untyped })],
      entries: [logEntry({ client_session: bare }), logEntry({ id: "req_0002", client_session: untyped })],
    });
    const { user } = await renderApp(projectPath("logs?log=req_0001"));
    const sheet = await screen.findByRole("dialog");
    expect(await within(sheet).findByText(SESSION)).toBeInTheDocument();
    expect(within(sheet).getByText("Main agent")).toBeInTheDocument();
    for (const label of ["User prompt", "Request kind", "Started by"]) expect(within(sheet).queryByText(label)).not.toBeInTheDocument();
    await user.keyboard("j");
    const next = await screen.findByRole("dialog");
    expect(await within(next).findByRole("button", { name: "Show only this agent's requests" })).toBeInTheDocument();
    expect(within(next).getAllByText(AGENT).length).toBeGreaterThan(0);
    expect(within(next).queryByText("Main agent")).not.toBeInTheDocument();
  });

  it("shows a request's session, prompt and agent, each narrowing the list to the requests it shares", async () => {
    signedIn();
    projectData();
    const nested = { ...subagent, parent_agent_id: "agent-41b9" };
    logsData({ rows: [logRow({ client_session: nested })], entries: [logEntry({ client_session: nested })] });
    const { user, router } = await renderApp(projectPath("logs?log=req_0001"));
    const sheet = await screen.findByRole("dialog");
    expect(await within(sheet).findByText(SESSION)).toBeInTheDocument();
    expect(within(sheet).getByText(PROMPT)).toBeInTheDocument();
    expect(within(sheet).getByText("Explore")).toBeInTheDocument();
    expect(within(sheet).getByText("Subagent")).toBeInTheDocument();
    expect(within(sheet).getByText("agent-41b9")).toBeInTheDocument();
    await user.click(within(sheet).getByRole("button", { name: "Show only this agent's requests" }));
    await waitFor(() => expect(router.state.location.search).toMatchObject({ client_session: SESSION, client_agent: AGENT }));
    await user.click(within(sheet).getByRole("button", { name: "Show only the requests of this user prompt" }));
    await waitFor(() => expect(router.state.location.search).toMatchObject({ client_session: SESSION, client_prompt: PROMPT }));
    expect(router.state.location.search).not.toHaveProperty("client_agent");
  });
});
