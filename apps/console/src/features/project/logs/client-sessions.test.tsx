import { Waterfall } from "@logicplanes/kaeso-ui";
import { setFormatTimeZone } from "@logicplanes/kaeso-ui/format";
import { render, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { signedIn } from "~/test/fixtures";
import { projectData, projectPath } from "~/test/fixtures/project";
import { SESSION, clientGroup, logEntry, logRow, logsData } from "~/test/fixtures/project-logs";
import { apiError, on, requests } from "~/test/network";
import { renderApp } from "~/test/render";
import { agentLabel, requestClassLabel, shortId } from "./client-sessions";
import { agentRows, promptRows, workspaceLabel } from "./session-summary";
import { startedText } from "./columns";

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
    expect(shortId("ac7d8409609d74763")).toBe("ac7d8409");
    expect(shortId("team:reviewer@alpha")).toBe("team:reviewer@alpha");
    expect(shortId("x".repeat(40))).toBe(`${"x".repeat(23)}…`);
    expect(agentLabel(null, null)).toBe("Main agent");
    expect(agentLabel(AGENT, "Explore")).toBe("Explore · agent-7c2e");
    expect(agentLabel(AGENT, null)).toBe("agent-7c2e");
    expect(requestClassLabel("compaction")).toBe("Compaction");
    expect(requestClassLabel("auxiliary")).toBe("Side request");
    expect(requestClassLabel("planning")).toBe("planning");
  });

  it("sums up a session in numbers and lays its prompts, then its agents, on one time axis, each a click from its requests", async () => {
    signedIn();
    projectData();
    logsData({
      rows: [logRow({ client_session: session }), logRow({ id: "req_0002", client_session: subagent })],
      sessions: {
        session: [clientGroup({ failed: 0 })],
        prompt: [
          clientGroup({ id: PROMPT, requests: 9, cost: "1.2", converted_cost: "1.2", request_classes: ["zeta", "subagent", "alpha", "main"] }),
          clientGroup({
            id: null,
            requests: 3,
            failed: 1,
            cost: "0.084",
            converted_cost: "0.084",
            first_at: "2026-10-15T11:40:00Z",
            ended_at: "2026-10-15T11:40:04Z",
            request_classes: ["compaction", "auxiliary"],
          }),
        ],
        agent: [
          clientGroup({ id: null, requests: 8, cost: "0.9", converted_cost: "0.9" }),
          clientGroup({
            id: AGENT,
            agent_type: "Explore",
            requests: 4,
            cost: "0.384",
            converted_cost: "0.384",
            cost_unknown: 1,
            first_at: "2026-10-15T11:21:00Z",
            ended_at: "2026-10-15T11:30:00Z",
            models: ["claude-haiku-4-5"],
          }),
          clientGroup({ id: "agent-41b9", agent_type: "general-purpose", parent_agent_id: AGENT, requests: 2, request_classes: ["subagent"] }),
        ],
      },
    });
    const { user, router } = await renderApp(projectPath(`logs?client_session=${SESSION}`));

    await waitFor(() => expect(lastQuery(LOGS)).toMatchObject({ client_session: SESSION }));
    expect(await screen.findByText("Claude Code session 1f0c6a44")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Claude Code session 1f0c6a44.*\$1\.28/ })).toBeInTheDocument();
    const stats = await screen.findByRole("group", { name: "The session in numbers" });
    await waitFor(() => expect(stats).toHaveTextContent(/Cost\$1\.28/));
    await waitFor(() => expect(stats).toHaveTextContent(/Requests12.*1 prompt · 3 agents/));
    expect(stats).toHaveTextContent(/Tokens272\.6K.*93% of input read from the cache/);
    expect(stats).toHaveTextContent(/Time38 min 42 s.*Started 15 Oct 2026/);
    expect(sessionQueries()).toContainEqual(expect.objectContaining({ client_session: SESSION, by: "prompt", sort: "started" }));
    expect(sessionQueries()).toContainEqual(expect.objectContaining({ client_session: SESSION, by: "agent", sort: "started" }));

    const prompts = await screen.findByRole("group", { name: "By prompt" });
    await waitFor(() => expect(within(prompts).getAllByRole("listitem")).toHaveLength(2));
    const [first, untied] = within(prompts)
      .getAllByRole("listitem")
      .map((row) => within(row).queryByRole("button") ?? row) as [HTMLElement, HTMLElement];
    expect(first).toHaveTextContent(/Prompt 1.*9 requests.*Started after 0 s.*93%.*\$1\.20/);
    expect(untied).toHaveTextContent(/Without a prompt.*1 failed.*3 requests · 272\.6K tokens · Compaction, Side request.*Started after 20 min.*took 4 s.*7%/);
    // Requests of no prompt have no filter of their own, so their row opens nothing.
    expect(within(prompts).getAllByRole("button")).toEqual([first]);
    expect(first).toHaveAttribute("aria-pressed", "false");
    await user.click(first);
    await waitFor(() => expect(router.state.location.search).toEqual({ client_session: SESSION, client_prompt: PROMPT }));
    await waitFor(() => expect(lastQuery(LOGS)).toMatchObject({ client_session: SESSION, client_prompt: PROMPT }));
    expect(sessionQueries().every((q) => q.client_prompt === undefined)).toBe(true);
    await waitFor(() => expect(within(screen.getByRole("group", { name: "By prompt" })).getAllByRole("button")[0]).toHaveAttribute("aria-pressed", "true"));
    await user.click(within(screen.getByRole("group", { name: "By prompt" })).getAllByRole("button")[0] as HTMLElement);
    await waitFor(() => expect(router.state.location.search).toEqual({ client_session: SESSION }));

    await user.click(screen.getByRole("radio", { name: "By agent" }));
    const agents = await screen.findByRole("group", { name: "By agent" });
    await waitFor(() => expect(within(agents).getAllByRole("listitem")).toHaveLength(3));
    const [main] = within(agents).getAllByRole("listitem") as [HTMLElement];
    const [explore, nested] = within(agents).getAllByRole("button") as [HTMLElement, HTMLElement];
    expect(within(main).queryByRole("button")).toBeNull();
    expect(main).toHaveTextContent(/Main agent.*8 requests.*claude-opus-4-1/);
    // The title names the one tool of the session.
    expect(agents).not.toHaveTextContent("Claude Code");
    expect(explore).toHaveTextContent(
      /Explore.*4 requests · 272\.6K tokens · claude-haiku-4-5 · agent-7c2e.*Started after 1 min.*took 9 min.*At least \$0\.384/,
    );
    expect(nested).toHaveTextContent(/general-purpose.*2 requests · 272\.6K tokens · claude-opus-4-1 · agent-41b9/);
    await user.click(explore);
    await waitFor(() => expect(router.state.location.search).toEqual({ client_session: SESSION, client_agent: AGENT }));
    await user.click(within(screen.getByRole("group", { name: "By agent" })).getAllByRole("button")[0] as HTMLElement);
    await waitFor(() => expect(router.state.location.search).toEqual({ client_session: SESSION }));

    await user.click(screen.getByRole("radio", { name: "By prompt" }));
    expect(await screen.findByRole("group", { name: "By prompt" })).toBeInTheDocument();
  });

  it("opens on the agents when the address names one", async () => {
    signedIn();
    projectData();
    logsData({
      rows: [logRow({ client_session: subagent })],
      sessions: { session: [clientGroup()], agent: [clientGroup({ id: AGENT, agent_type: "Explore" })] },
    });
    await renderApp(projectPath(`logs?client_session=${SESSION}&client_agent=${AGENT}`));
    const agents = await screen.findByRole("group", { name: "By agent" });
    await waitFor(() => expect(within(agents).getByRole("button")).toHaveAttribute("aria-pressed", "true"));
    expect(screen.getByRole("radio", { name: "By agent" })).toBeChecked();
  });

  it("names where a session worked under its summary, a branch alone too", async () => {
    signedIn();
    projectData();
    logsData({ rows: [logRow({ client_session: subagent })], sessions: { session: [clientGroup({ branches: ["main"] })] } });
    await renderApp(projectPath(`logs?client_session=${SESSION}`));
    expect(await screen.findByText("main")).toBeInTheDocument();
  });

  it("nests every agent under the one that started it, the main agent first, and keeps one whose parent is gone", () => {
    const rows = agentRows(
      [
        clientGroup({ id: "b", agent_type: "Plan", first_at: "2026-10-15T11:30:00Z" }),
        clientGroup({ id: null }),
        clientGroup({ id: "a", agent_type: "Explore" }),
        clientGroup({ id: "c", parent_agent_id: "a" }),
        clientGroup({ id: "d", parent_agent_id: "gone" }),
        clientGroup({ id: "e", parent_agent_id: "e" }),
      ],
      2.568,
    );
    expect(rows.map((r) => [r.id, r.label, r.depth])).toEqual([
      ["", "Main agent", 0],
      ["b", "Plan", 1],
      ["a", "Explore", 1],
      ["c", "c", 2],
      ["d", "d", 1],
      ["e", "e", 1],
    ]);
    expect(rows[0]?.share).toBe(0.5);
    expect(agentRows([clientGroup({ id: "a" }), clientGroup({ id: "c", parent_agent_id: "a" })], 0).map((r) => [r.id, r.depth, r.share])).toEqual([
      ["a", 0, undefined],
      ["c", 1, undefined],
    ]);
  });

  it("keeps a second group without an agent beside the main one", () => {
    expect(agentRows([clientGroup({ id: null }), clientGroup({ id: null })], 0).map((r) => [r.label, r.depth])).toEqual([
      ["Main agent", 0],
      ["Main agent", 0],
    ]);
  });

  it("leaves the models out of an agent whose requests reached none", () => {
    expect(agentRows([clientGroup({ id: null, models: [] })], 0)[0]?.detail).not.toContain("claude-opus-4-1");
  });

  it("numbers prompts in the order they were typed and puts the requests of no prompt last, unnumbered, as a thin line that opens nothing", () => {
    const rows = promptRows([clientGroup({ id: "p1" }), clientGroup({ id: null, request_classes: [] }), clientGroup({ id: "p2" })], 1.284);
    expect(rows.map((r) => [r.id, r.label, r.detail, r.quiet, r.opens])).toEqual([
      ["p1", "Prompt 1", "12 requests · 272.6K tokens", false, true],
      ["p2", "Prompt 2", "12 requests · 272.6K tokens", false, true],
      ["", "Without a prompt", "12 requests · 272.6K tokens", true, false],
    ]);
    expect(rows[0]?.start).toBe(Date.parse("2026-10-15T11:20:00Z"));
    expect(rows[0]?.end).toBe(Date.parse("2026-10-15T11:58:42Z"));
  });

  it("draws a prompt at the hour the list of requests gives it, also where the clock stands half an hour off", () => {
    setFormatTimeZone("Asia/Kolkata");
    try {
      // 01:50 on the 28th in Kolkata, in a session that began at 23:10 the day before.
      const [from, first, last] = ["2026-12-27T17:40:00Z", "2026-12-27T20:20:00Z", "2026-12-28T01:40:00Z"] as const;
      const rows = promptRows([clientGroup({ id: PROMPT, first_at: first, ended_at: "2026-12-27T21:20:00Z" })], 1);
      const { container } = render(<Waterfall aria-label="By prompt" scale="clock" rows={rows} from={Date.parse(from)} to={Date.parse(last)} />);
      const place = (el: HTMLElement) => Number(/[\d.]+(?=%)/.exec(el.style.insetInlineStart)?.[0]);
      const hours = [...container.querySelectorAll<HTMLElement>("span.absolute.inset-y-0")].map((tick) => ({ at: place(tick), says: tick.textContent }));
      expect(hours.map((hour) => hour.says)).toEqual(["28 Dec", "02:00", "04:00", "06:00"]);
      const [, two, four] = hours.map((hour) => hour.at) as [number, number, number];
      const minutes = 120 + ((place(container.querySelector(".rounded-bar") as HTMLElement) - two) / (four - two)) * 120;
      expect(Math.round(minutes)).toBe(110);
      expect(startedText(first, false)).toBe("01:50:00");
    } finally {
      setFormatTimeZone(undefined);
    }
  });

  it("marks a prompt or an agent as failed only where every request of it failed", () => {
    const groups = [clientGroup({ id: "a", failed: 12 }), clientGroup({ id: "b", failed: 11 }), clientGroup({ id: "c" })];
    expect(promptRows(groups, 0).map((r) => r.failed)).toEqual([true, false, false]);
    expect(agentRows(groups, 0).map((r) => r.failed)).toEqual([true, false, false]);
  });

  it("names where a session worked: its repositories and branches", () => {
    expect(workspaceLabel({ repositories: ["git.example.com/acme/shop"], branches: ["feat/totals"] })).toBe("git.example.com/acme/shop on feat/totals");
    expect(workspaceLabel({ repositories: [], branches: ["main"] })).toBe("main");
    expect(workspaceLabel({ repositories: ["git.example.com/acme/shop", "git.example.com/acme/site"], branches: [] })).toBe(
      "git.example.com/acme/shop and git.example.com/acme/site",
    );
  });

  it("names the coding tool of a session's agents, such as OpenCode or Codex", () => {
    const rows = agentRows(
      [clientGroup({ id: null, clients: ["opencode"] }), clientGroup({ id: "thread-2", agent_type: "explorer", clients: ["codex"] })],
      1.284,
    );
    expect(rows.map((r) => r.detail)).toEqual([
      "12 requests · 272.6K tokens · claude-opus-4-1 · OpenCode",
      "12 requests · 272.6K tokens · claude-opus-4-1 · thread-2 · Codex",
    ]);
    const two = agentRows([clientGroup({ id: null, clients: ["claude-code", "codex"] })], 1.284);
    expect(two[0]?.detail).toBe("12 requests · 272.6K tokens · claude-opus-4-1 · Claude Code and Codex");
    const own = agentRows([clientGroup({ id: null, clients: ["codex"], other_clients: ["Studio Desktop"] })], 1.284);
    expect(own[0]?.detail).toBe("12 requests · 272.6K tokens · claude-opus-4-1 · Codex and Studio Desktop");
    const unknown = agentRows([clientGroup({ id: null, clients: [] })], 1.284);
    expect(unknown[0]?.detail).toBe("12 requests · 272.6K tokens · claude-opus-4-1");
  });

  it("counts a session's failed and unpriced requests, and names the hours of one that ran for days", async () => {
    signedIn();
    projectData();
    const days = { first_at: "2026-10-12T09:00:00Z", last_at: "2026-10-15T11:30:00Z" };
    logsData({
      rows: [logRow({ client_session: session })],
      sessions: { session: [clientGroup({ ...days, failed: 3, cost_unknown: 2 })], prompt: [clientGroup({ ...days, id: PROMPT })] },
    });
    await renderApp(projectPath(`logs?client_session=${SESSION}`));
    const facts = await screen.findByLabelText("The session in numbers");
    await waitFor(() => expect(facts).toHaveTextContent(/2 requests have no price/));
    expect(facts).toHaveTextContent(/3 failed/);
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
    expect(screen.queryByRole("option", { name: "Agent" })).not.toBeInTheDocument();
    await user.click(await screen.findByRole("option", { name: "Session" }));
    await user.click(await screen.findByRole("option", { name: "1f0c6a44" }));
    await waitFor(() => expect(router.state.location.search).toEqual({ client_session: SESSION }));

    await user.click(screen.getByRole("button", { name: "Add filter" }));
    await user.click(await screen.findByRole("option", { name: "User prompt" }));
    const prompts = await screen.findAllByRole("menuitemradio");
    expect(prompts).toHaveLength(1);
    expect(prompts[0]).toHaveTextContent("0d6a9f6e");
    await user.keyboard("{Escape}{Escape}");

    await user.click(screen.getByRole("button", { name: "Add filter" }));
    await user.click(await screen.findByRole("option", { name: "Agent" }));
    await user.click(await screen.findByRole("menuitemradio", { name: "Explore · agent-7c2e" }));
    await waitFor(() => expect(router.state.location.search).toEqual({ client_session: SESSION, client_agent: AGENT }));

    await user.click(screen.getByRole("button", { name: "Add filter" }));
    await user.click(await screen.findByRole("option", { name: "Request kind" }));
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

  it("goes back to the whole session when the filter for one of its prompts is removed", async () => {
    signedIn();
    projectData();
    logsData({ rows: [logRow({ client_session: subagent })] });
    const { user, router } = await renderApp(projectPath(`logs?client_session=${SESSION}&client_prompt=${PROMPT}`));
    await user.click(await screen.findByRole("button", { name: "Remove the User prompt filter" }));
    await waitFor(() => expect(router.state.location.search).toEqual({ client_session: SESSION }));
    await waitFor(() => expect(lastQuery(LOGS)).not.toHaveProperty("client_prompt"));
  });
});
