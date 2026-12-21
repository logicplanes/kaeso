import { screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { HeldSessionView } from "~/api/generated/types";
import { signedIn, without } from "~/test/fixtures";
import { projectData, projectPath } from "~/test/fixtures/project";
import { SESSION, clientGroup, logRow, logsData } from "~/test/fixtures/project-logs";
import { apiError, on, page, requests } from "~/test/network";
import { renderApp } from "~/test/render";
import { heldLabel } from "./session-stop";

const HELD = "orgs/:org/projects/:project/sessions/held";
const STOP = "orgs/:org/projects/:project/sessions/:session/stop";
const RESUME = "orgs/:org/projects/:project/sessions/:session/resume";

const held = (overrides: Partial<HeldSessionView> = {}): HeldSessionView => ({
  session_id: SESSION,
  action: "stop",
  by: "person",
  stopped_by: "Ada Lovelace",
  rule: null,
  count: null,
  delay_seconds: null,
  at: "2026-10-15T12:00:00Z",
  until: null,
  timed: false,
  ...overrides,
});

const session = { id: SESSION, prompt_id: null, agent_id: null, parent_agent_id: null, agent_type: null, request_class: "main" };

function aSession(): void {
  signedIn();
  projectData();
  logsData({ rows: [logRow({ client_session: session })], sessions: { session: [clientGroup()] } });
}

describe("stopping a session", () => {
  it("says who or what holds a session and until when", () => {
    expect(heldLabel(held())).toBe("Ada Lovelace stopped it");
    expect(heldLabel(held({ stopped_by: null }))).toBe("Someone stopped it");
    expect(heldLabel(held({ by: "rule", stopped_by: null, rule: "repeats", count: 8 }))).toBe("Repeated steps tripped");
    expect(heldLabel(held({ by: "rule", stopped_by: null, rule: "errors", count: 6 }))).toBe("Repeated errors tripped");
    expect(heldLabel(held({ by: "rule", stopped_by: null, rule: "stalls", count: 8 }))).toBe("Replies that add nothing tripped");
    expect(heldLabel(held({ by: "rule", stopped_by: null, rule: "loops", count: 1 }))).toBe("loops tripped");
    expect(heldLabel(held({ by: "rule", stopped_by: null, rule: null, count: 1 }))).toBe(" tripped");
    expect(heldLabel(held({ until: "2026-10-15T13:00:00Z", timed: true }))).toMatch(/^Ada Lovelace stopped it, until 15 Oct 2026/);
    // A stop until someone resumes it has only a latest end, which it doesn't show.
    expect(heldLabel(held({ until: "2026-10-22T12:00:00Z" }))).toBe("Ada Lovelace stopped it");
  });

  it("stops the session it shows for the time chosen, then lets it go on", async () => {
    aSession();
    let holds: HeldSessionView[] = [];
    on("GET", HELD, () => page(holds));
    on("POST", STOP, () => {
      holds = [held({ until: "2026-10-15T13:00:00Z", timed: true })];
      return holds[0];
    });
    on("POST", RESUME, () => {
      holds = [];
      return { session_id: SESSION, resumed: true };
    });
    const { user } = await renderApp(projectPath(`logs?client_session=${SESSION}`));

    await user.click(await screen.findByRole("button", { name: "Stop session" }));
    const dialog = await screen.findByRole("dialog", { name: "Stop this session?" });
    expect(dialog).toHaveTextContent("Other sessions go on.");
    await user.click(within(dialog).getByRole("combobox", { name: "How long" }));
    await user.click(await screen.findByRole("option", { name: "For 1 hour" }));
    await user.click(within(dialog).getByRole("button", { name: "Stop session" }));
    await waitFor(() => expect(requests("POST", STOP)).toHaveLength(1));
    const [sent] = requests("POST", STOP);
    expect(sent?.params.session).toBe(SESSION);
    expect(sent?.body).toEqual({ minutes: 60 });
    expect(await screen.findByText("Stopped")).toBeInTheDocument();
    expect(screen.getByText(/Ada Lovelace stopped it, until/)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Resume" }));
    await waitFor(() => expect(requests("POST", RESUME)).toHaveLength(1));
    expect(await screen.findByRole("button", { name: "Stop session" })).toBeInTheDocument();
  });

  it("stops a session until someone resumes it when no time is chosen", async () => {
    aSession();
    on("POST", STOP, held());
    const { user } = await renderApp(projectPath(`logs?client_session=${SESSION}`));
    await user.click(await screen.findByRole("button", { name: "Stop session" }));
    const dialog = await screen.findByRole("dialog", { name: "Stop this session?" });
    expect(within(dialog).getByRole("combobox", { name: "How long" })).toHaveTextContent("Until someone resumes it, at most 7 days");
    await user.click(within(dialog).getByRole("button", { name: "Stop session" }));
    await waitFor(() => expect(requests("POST", STOP)).toHaveLength(1));
    expect(requests("POST", STOP)[0]?.body).toEqual({});
  });

  it("closes the dialog without stopping, and submits it as its button does", async () => {
    aSession();
    on("POST", STOP, held());
    const { user } = await renderApp(projectPath(`logs?client_session=${SESSION}`));
    await user.click(await screen.findByRole("button", { name: "Stop session" }));
    await screen.findByRole("dialog", { name: "Stop this session?" });
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Stop this session?" })).not.toBeInTheDocument());
    expect(requests("POST", STOP)).toHaveLength(0);
    await user.click(screen.getByRole("button", { name: "Stop session" }));
    await screen.findByRole("dialog", { name: "Stop this session?" });
    await user.keyboard("{Meta>}{Enter}{/Meta}");
    await waitFor(() => expect(requests("POST", STOP)).toHaveLength(1));
  });

  it("shows what holds a session now when resuming it fails", async () => {
    aSession();
    let calls = 0;
    on("GET", HELD, () => {
      calls += 1;
      return page(calls === 1 ? [held()] : []);
    });
    on("POST", RESUME, apiError(404, "not_found", "This session isn't stopped or slowed down."));
    const { user } = await renderApp(projectPath(`logs?client_session=${SESSION}`));
    await user.click(await screen.findByRole("button", { name: "Resume" }));
    expect(await screen.findByRole("button", { name: "Stop session" })).toBeInTheDocument();
  });

  it("shows a held session's state, without buttons, to someone who may not stop sessions", async () => {
    signedIn({ projectRights: without("sessions.stop") });
    projectData();
    logsData({ rows: [logRow({ client_session: session })], sessions: { session: [clientGroup()] } });
    on("GET", HELD, page([held({ action: "slow", by: "rule", stopped_by: null, rule: "bursts", count: 60, delay_seconds: 10 })]));
    await renderApp(projectPath(`logs?client_session=${SESSION}`));
    expect(await screen.findByText("Slowed down")).toBeInTheDocument();
    expect(screen.getByText("Bursts tripped")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Resume" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Stop session" })).not.toBeInTheDocument();
  });

  it("says why a session whose every request a source reports can't be stopped, instead of offering to", async () => {
    signedIn();
    projectData();
    logsData({
      rows: [logRow({ source: "observed", key_id: null, client_session: session })],
      sessions: { session: [clientGroup({ requests: 12, observed: 12 })] },
    });
    await renderApp(projectPath(`logs?client_session=${SESSION}&source=observed`));
    expect(await screen.findByText("Kaeso sees this session but doesn't carry its requests, so it can't stop it.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Stop session" })).not.toBeInTheDocument();
    // The answer doesn't follow the log's filters: it reads the session's last 30 days whatever they keep.
    const asked = requests("GET", "orgs/:org/projects/:project/logs/sessions").map((r) => r.query);
    expect(asked.some((q) => q.get("client_session") === SESSION && q.get("by") === "session" && q.get("source") === "observed")).toBe(true);
    expect(asked.some((q) => q.get("client_session") === SESSION && q.get("by") === "session" && !q.has("source"))).toBe(true);
  });

  it("still shows and lifts a hold put on a session whose every request a source reports", async () => {
    signedIn();
    projectData();
    logsData({
      rows: [logRow({ source: "observed", key_id: null, client_session: session })],
      sessions: { session: [clientGroup({ requests: 3, observed: 3 })] },
    });
    let holds = [held()];
    on("GET", HELD, () => page(holds));
    on("POST", RESUME, () => {
      holds = [];
      return { session_id: SESSION, resumed: true };
    });
    const { user } = await renderApp(projectPath(`logs?client_session=${SESSION}`));
    expect(await screen.findByText("Stopped")).toBeInTheDocument();
    expect(screen.getByText("Kaeso sees this session but doesn't carry its requests, so it can't stop it.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Resume" }));
    await waitFor(() => expect(requests("POST", RESUME)).toHaveLength(1));
    await waitFor(() => expect(screen.queryByText("Stopped")).not.toBeInTheDocument());
    expect(screen.queryByRole("button", { name: "Stop session" })).not.toBeInTheDocument();
  });

  it("stops a session that also has requests a source reports, saying those go on", async () => {
    signedIn();
    projectData();
    logsData({ rows: [logRow({ client_session: session })], sessions: { session: [clientGroup({ requests: 12, observed: 5 })] } });
    on("POST", STOP, held());
    const { user } = await renderApp(projectPath(`logs?client_session=${SESSION}`));
    await user.click(await screen.findByRole("button", { name: "Stop session" }));
    const dialog = await screen.findByRole("dialog", { name: "Stop this session?" });
    expect(dialog).toHaveTextContent("Its running requests through Kaeso end now, later ones are refused; those a source reports go on.");
    await user.click(within(dialog).getByRole("button", { name: "Stop session" }));
    await waitFor(() => expect(requests("POST", STOP)).toHaveLength(1));
  });

  it("doesn't say a source's requests go on when the session has none", async () => {
    aSession();
    const { user } = await renderApp(projectPath(`logs?client_session=${SESSION}`));
    await user.click(await screen.findByRole("button", { name: "Stop session" }));
    const dialog = await screen.findByRole("dialog", { name: "Stop this session?" });
    expect(dialog).not.toHaveTextContent("those a source reports go on");
  });

  it("shows the gateway's refusal when a session turns out to have no request through Kaeso", async () => {
    aSession();
    on("POST", STOP, apiError(409, "session_not_carried", "No request of this session goes through Kaeso, so it can't stop it."));
    const { user } = await renderApp(projectPath(`logs?client_session=${SESSION}`));
    await user.click(await screen.findByRole("button", { name: "Stop session" }));
    const dialog = await screen.findByRole("dialog", { name: "Stop this session?" });
    await user.click(within(dialog).getByRole("button", { name: "Stop session" }));
    expect((await screen.findAllByText("No request of this session goes through Kaeso, so it can't stop it.")).length).toBeGreaterThan(0);
  });

  it("shows a person's stop over a rule's slow-down of the same session, as requests see it", async () => {
    aSession();
    on("GET", HELD, page([held({ action: "slow", by: "rule", stopped_by: null, rule: "bursts", count: 60, delay_seconds: 10 }), held()]));
    await renderApp(projectPath(`logs?client_session=${SESSION}`));
    expect(await screen.findByText("Ada Lovelace stopped it")).toBeInTheDocument();
    expect(screen.getByText("Stopped")).toBeInTheDocument();
  });
});
