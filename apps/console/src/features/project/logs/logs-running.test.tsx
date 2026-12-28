import { screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, onTestFinished, vi } from "vitest";
import { signedIn } from "~/test/fixtures";
import { projectData, projectPath } from "~/test/fixtures/project";
import { listPage, liveStream, logRow, runningView } from "~/test/fixtures/project-logs";
import { on, page, requests, type ApiRequest } from "~/test/network";
import { renderApp } from "~/test/render";

const filterBar = vi.hoisted(() => ({ drawn: 0 }));
vi.mock("./toolbar", async (actual) => {
  const real = await actual<typeof import("./toolbar")>();
  return {
    ...real,
    FilterToolbar: (props: Parameters<typeof real.FilterToolbar>[0]) => {
      filterBar.drawn++;
      return real.FilterToolbar(props);
    },
  };
});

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

  it("counts a running request up in a phone's two lines", async () => {
    vi.stubGlobal("matchMedia", (query: string) => ({
      matches: query === "(max-width: 639px)",
      media: query,
      addEventListener() {},
      removeEventListener() {},
      addListener() {},
      removeListener() {},
    }));
    onTestFinished(() => void vi.unstubAllGlobals());
    signedIn();
    projectData();
    on("GET", LOGS, listPage([logRow()]));
    const s = liveStream();
    on("GET", RUNNING, s.response);
    const { user } = await renderApp(projectPath("logs"));
    await goLive(user);
    s.send("snapshot", { running: [runningView()], total: 1 });
    const running = await screen.findByRole("row", { name: /claude-sonnet-4-5/ });
    expect(running).toHaveTextContent(/Running.*\d s/);
    expect(running).toHaveTextContent(/≈ 1,200 \//);
    s.end();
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

  it("offers to stop the agent session of a running request from its inspector", async () => {
    signedIn();
    projectData();
    on("GET", LOGS, listPage([logRow()]));
    on("GET", "orgs/:org/projects/:project/sessions/held", page([]));
    const s = liveStream();
    on("GET", RUNNING, s.response);
    const { user } = await renderApp(projectPath("logs"));
    await screen.findByRole("row", { name: /gpt-5\.4-mini/ });
    await goLive(user);
    s.send("snapshot", { running: [runningView({ stream: false, client_session_id: "sess-42" })], total: 1 });
    await user.click(await screen.findByRole("row", { name: /claude-sonnet-4-5/ }));

    const sheet = await screen.findByRole("dialog");
    expect(await within(sheet).findByRole("button", { name: "Stop session" })).toBeInTheDocument();
    s.end();
  });

  it("offers no stop for a running Playground request, which a session's stop never reaches", async () => {
    signedIn();
    projectData();
    on("GET", LOGS, listPage([logRow()]));
    on("GET", "orgs/:org/projects/:project/sessions/held", page([]));
    const s = liveStream();
    on("GET", RUNNING, s.response);
    const { user } = await renderApp(projectPath("logs"));
    await screen.findByRole("row", { name: /gpt-5\.4-mini/ });
    await goLive(user);
    s.send("snapshot", { running: [runningView({ stream: false, source: "playground", key_id: null, client_session_id: "sess-42" })], total: 1 });
    await user.click(await screen.findByRole("row", { name: /claude-sonnet-4-5/ }));

    const sheet = await screen.findByRole("dialog");
    await within(sheet).findByText(/claude-sonnet-4-5/);
    expect(within(sheet).queryByRole("button", { name: "Stop session" })).not.toBeInTheDocument();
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

  it("draws only the table again as requests start and end, not the filters above it", async () => {
    signedIn();
    projectData();
    on("GET", LOGS, listPage([logRow()]));
    const s = liveStream();
    on("GET", RUNNING, s.response);
    const { user } = await renderApp(projectPath("logs"));
    await screen.findByRole("row", { name: /gpt-5\.4-mini/ });
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    await goLive(user);
    s.send("snapshot", { running: [runningView()], total: 1 });
    await screen.findByRole("row", { name: /claude-sonnet-4-5/ });
    const drawn = filterBar.drawn;

    s.send("update", { running: [runningView({ id: "req_two", started_at: "2026-10-15T11:59:59Z", model: "gpt-6-sol", provider: "openai" })], total: 2 });
    await screen.findByRole("row", { name: /gpt-6-sol/ });
    s.send("update", { ended: [{ id: "req_two", status: 200, duration_ms: 900 }], total: 1 });
    await waitFor(() => expect(screen.getByRole("row", { name: /gpt-6-sol/ })).not.toHaveTextContent("Running"));
    expect(filterBar.drawn).toBe(drawn);
  });

  it("keeps held requests behind the button with the new log entries, also once they ended, and shows them all on a click", async () => {
    signedIn();
    projectData();
    const landed = logRow({ id: "req_live", started_at: "2026-10-15T11:59:58Z", model: "claude-sonnet-4-5", provider: "anthropic" });
    let polled = [logRow()];
    on("GET", LOGS, ({ query }: ApiRequest) => listPage(query.get("to") ? [landed] : polled));
    const s = liveStream();
    on("GET", RUNNING, s.response);
    const { user } = await renderApp(projectPath("logs"));
    await screen.findByRole("row", { name: /gpt-5\.4-mini/ });
    const body = table().closest<HTMLElement>(".overflow-y-auto");
    if (!body) throw new Error("no scrolling body");
    body.style.overflowY = "auto";
    body.scrollTop = 400;
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    await goLive(user);
    s.send("snapshot", { running: [runningView()], total: 1 });
    await screen.findByRole("button", { name: "Show 1 new request" });

    polled = [logRow({ id: "req_new", started_at: "2026-10-15T11:59:59Z", model: "gpt-5.4" }), logRow()];
    await vi.advanceTimersByTimeAsync(5000);
    await screen.findByRole("button", { name: "Show 2 new requests" });
    s.send("update", { running: [runningView({ id: "req_two", started_at: "2026-10-15T11:59:59.500Z", model: "claude-haiku-5-5" })], total: 2 });
    await screen.findByRole("button", { name: "Show 3 new requests" });

    s.send("update", { ended: [{ id: "req_live", status: 200, duration_ms: 1500 }], total: 1 });
    // waitFor checks on DOM changes alone while setInterval is faked, and an ended request that is held changes none.
    await vi.waitFor(() => expect(requests("GET", LOGS).some((r) => r.query.get("to") === "2026-10-15T11:59:58.001Z")).toBe(true), { timeout: 3000 });
    await vi.advanceTimersByTimeAsync(0);
    expect(screen.getByRole("button", { name: "Show 3 new requests" })).toBeInTheDocument();
    expect(within(table()).getAllByRole("row")).toHaveLength(2);

    body.scrollTop = 0;
    s.send("update", { running: [runningView({ id: "req_three", started_at: "2026-10-15T12:00:00Z", model: "gpt-6-sol", provider: "openai" })], total: 2 });
    expect(await screen.findByRole("row", { name: /gpt-6-sol/ })).toHaveTextContent("Running");
    expect(screen.getByRole("button", { name: "Show 3 new requests" })).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Show 3 new requests" }));
    await waitFor(() => expect(within(table()).getAllByRole("row")).toHaveLength(6));
    const shown = within(table())
      .getAllByRole("row")
      .slice(1)
      .map((r) => /\d\d:\d\d:\d\d(?:Running|\d{3})/.exec(r.textContent ?? "")?.[0]);
    expect(shown).toEqual(["12:00:00Running", "11:59:59200", "11:59:59Running", "11:59:58200", "11:58:30200"]);
    expect(screen.queryByRole("button", { name: /new request/ })).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Live" }));
    await waitFor(() => expect(within(table()).queryByText("Running")).not.toBeInTheDocument());
    const kept = within(table())
      .getAllByRole("row")
      .slice(1)
      .map((r) => /\d\d:\d\d:\d\d(?:Running|\d{3})/.exec(r.textContent ?? "")?.[0]);
    expect(kept).toEqual(["11:59:59200", "11:59:58200", "11:58:30200"]);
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
