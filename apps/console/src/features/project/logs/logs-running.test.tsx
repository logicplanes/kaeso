import { screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { signedIn } from "~/test/fixtures";
import { projectData, projectPath } from "~/test/fixtures/project";
import { listPage, liveStream, logRow, runningView } from "~/test/fixtures/project-logs";
import { on, requests, type ApiRequest } from "~/test/network";
import { renderApp } from "~/test/render";

const LOGS = "orgs/:org/projects/:project/logs";
const RUNNING = "orgs/:org/projects/:project/logs/running";
const ENTRY = "orgs/:org/projects/:project/logs/:log";

const table = () => screen.getByRole("grid", { name: "Requests" });
const ids = () =>
  within(table())
    .getAllByRole("row")
    .slice(1)
    .map((r) => r.getAttribute("data-row-id") ?? r.textContent);

async function goLive(user: Awaited<ReturnType<typeof renderApp>>["user"]) {
  await user.click(await screen.findByRole("button", { name: "Live" }));
  await waitFor(() => expect(requests("GET", RUNNING)).toHaveLength(1));
}

describe("Running requests in the request log", () => {
  afterEach(() => vi.useRealTimers());

  it("shows a request while it runs and puts its log entry in the same place when it ends", async () => {
    signedIn();
    projectData();
    const finished = logRow({ id: "req_live", started_at: "2026-10-15T11:59:58Z", model: "claude-sonnet-4-5", provider: "anthropic", duration_ms: 4100 });
    let polled = [logRow()];
    on("GET", LOGS, ({ query }: ApiRequest) => listPage(query.get("to") ? [finished] : polled));
    const s = liveStream();
    on("GET", RUNNING, s.response);
    const { user } = await renderApp(projectPath("logs"));
    await screen.findByRole("row", { name: /gpt-5\.4-mini/ });
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    await goLive(user);

    s.send("snapshot", { running: [runningView({ tries: 2 })], total: 1 });
    const running = await screen.findByRole("row", { name: /claude-sonnet-4-5/ });
    expect(running).toHaveTextContent("Running");
    expect(running).toHaveTextContent("Streaming · try 2");
    expect(running).toHaveTextContent(/≈ 1,200 \//);
    expect(running).toHaveAttribute("data-fresh");
    expect(within(table()).getAllByRole("row")[1]).toBe(running);
    await waitFor(() => expect(screen.getByText("1 request running")).toBeInTheDocument());

    s.send("update", { ended: [{ id: "req_live", status: 200, duration_ms: 4100 }], total: 0 });
    await waitFor(() => expect(screen.getByRole("row", { name: /claude-sonnet-4-5/ })).toHaveTextContent("4.1 s"));
    expect(screen.getByRole("row", { name: /claude-sonnet-4-5/ })).not.toHaveTextContent("Running");
    await waitFor(() => expect(requests("GET", LOGS).some((r) => r.query.get("to") === "2026-10-15T11:59:58.001Z")).toBe(true));
    await waitFor(() => expect(screen.getByRole("row", { name: /claude-sonnet-4-5/ })).toHaveTextContent("120 / 48"));
    expect(within(table()).getAllByRole("row")).toHaveLength(3);
    expect(ids()).toHaveLength(2);

    polled = [finished, logRow()];
    const asked = requests("GET", LOGS).length;
    await vi.advanceTimersByTimeAsync(5000);
    await waitFor(() => expect(requests("GET", LOGS).length).toBeGreaterThan(asked));
    await waitFor(() => expect(within(table()).getAllByRole("row")).toHaveLength(3));
    expect(screen.getByRole("row", { name: /claude-sonnet-4-5/ })).not.toHaveAttribute("data-fresh");

    s.end();
    await user.click(screen.getByRole("button", { name: "Live" }));
    await waitFor(() => expect(screen.getByRole("button", { name: "Live" })).toHaveAttribute("aria-pressed", "false"));
    expect(screen.getByRole("row", { name: /claude-sonnet-4-5/ })).toHaveTextContent("120 / 48");
  });

  it("opens a running request from its row without asking for an entry it doesn't have yet", async () => {
    signedIn();
    projectData();
    on("GET", LOGS, listPage([logRow()]));
    const s = liveStream();
    on("GET", RUNNING, s.response);
    const { user } = await renderApp(projectPath("logs"));
    await screen.findByRole("row", { name: /gpt-5\.4-mini/ });
    await goLive(user);
    s.send("snapshot", { running: [runningView({ phase: "waiting", first_output_ms: null, output_tokens: 0 })], total: 1 });
    await user.click(await screen.findByRole("row", { name: /claude-sonnet-4-5/ }));

    const sheet = await screen.findByRole("dialog");
    expect(sheet).toHaveTextContent("Waiting for the provider. Its details appear here when it ends.");
    expect(sheet).toHaveTextContent("Running");
    expect(requests("GET", ENTRY).filter((r) => r.params.log === "req_live")).toHaveLength(0);
    s.end();
  });

  it("holds a request that starts while the list is scrolled down behind the new-requests button", async () => {
    signedIn();
    projectData();
    on("GET", LOGS, listPage([logRow()]));
    const s = liveStream();
    on("GET", RUNNING, s.response);
    const { user } = await renderApp(projectPath("logs"));
    await screen.findByRole("row", { name: /gpt-5\.4-mini/ });
    const body = table().closest<HTMLElement>(".overflow-y-auto");
    if (!body) throw new Error("no scrolling body");
    body.style.overflowY = "auto";
    body.scrollTop = 400;
    await goLive(user);
    s.send("snapshot", { running: [runningView()], total: 1 });

    await user.click(await screen.findByRole("button", { name: "Show 1 new request" }));
    expect(await screen.findByRole("row", { name: /claude-sonnet-4-5/ })).toHaveTextContent("Streaming");
    expect(screen.queryByRole("button", { name: /new request/ })).not.toBeInTheDocument();
    s.end();
  });

  it("watches nothing for filters that only an ended request can match", async () => {
    signedIn();
    projectData();
    on("GET", LOGS, listPage([logRow()]));
    await renderApp(projectPath("logs?live=true&status=200"));
    await screen.findByRole("row", { name: /gpt-5\.4-mini/ });
    expect(requests("GET", RUNNING)).toHaveLength(0);
  });
});
