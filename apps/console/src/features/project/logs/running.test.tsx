import type { ReactNode } from "react";
import { act, renderHook, waitFor } from "@testing-library/react";
import { QueryClientProvider } from "@tanstack/react-query";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { LogView } from "~/api/generated/types";
import { queryClient } from "~/query";
import { ORG, PROJECT } from "~/test/fixtures";
import { eventStream, liveStream, logRow, runningView } from "~/test/fixtures/project-logs";
import { apiError, json, on, page, requests } from "~/test/network";
import { mergeRunning, outputRate, runningMatch, shownOutput, useRunningRows, view, type LiveRow } from "./running";

const RUNNING = "orgs/:org/projects/:project/logs/running";
const LOGS = "orgs/:org/projects/:project/logs";

const wrapper = ({ children }: { children: ReactNode }) => <QueryClientProvider client={queryClient}>{children}</QueryClientProvider>;

describe("which filters running requests can match", () => {
  it("needs a range that reaches today and no filter on how a request ended", () => {
    expect(runningMatch({}, "2026-10-15")).toBe(true);
    expect(runningMatch({ key: "key_web", model: "gpt-5", stream: true, tag: "eval" }, "2026-10-15")).toBe(true);
    expect(runningMatch({ from: "2026-10-01", to: "2026-10-15" }, "2026-10-15")).toBe(true);
    expect(runningMatch({ from: "2026-10-01", to: "2026-10-14" }, "2026-10-15")).toBe(false);
    expect(runningMatch({ status: 200 }, "2026-10-15")).toBe(false);
    expect(runningMatch({ failed: false }, "2026-10-15")).toBe(false);
    expect(runningMatch({ min_duration_ms: 1000 }, "2026-10-15")).toBe(false);
    expect(runningMatch({ source: "observed" }, "2026-10-15")).toBe(false);
    expect(runningMatch({ source: "playground" }, "2026-10-15")).toBe(true);
  });
});

describe("a running request's row", () => {
  it("is a log row without an outcome yet", () => {
    const { key_id: _key, alias: _alias, client: _client, input_tokens: _input, ...bare } = runningView();
    const row = view(bare);
    expect(row).toMatchObject({ id: "req_live", status: 0, duration_ms: null, ttfb_ms: null, key_id: null, alias: null, client: null, cost_known: false });
    expect(row.usage).toMatchObject({ input_tokens: 0, output_tokens: 40, estimated: true });
  });

  it("names the agent session it belongs to, so the session can be stopped from its row", () => {
    expect(view(runningView({ client_session_id: "sess-42" })).client_session).toMatchObject({ id: "sess-42", prompt_id: null, agent_id: null });
    expect(view(runningView({ client_session_id: null })).client_session).toBeNull();
  });

  it("sits among the logged rows by when it started, and a logged row wins over it", () => {
    const logged = [logRow({ id: "req_3", started_at: "2026-10-15T11:59:30Z" }), logRow({ id: "req_1", started_at: "2026-10-15T11:58:00Z" })];
    const live = (id: string, at: string): LiveRow => ({ ...view(runningView({ id, started_at: at })) });
    const running = [
      live("req_4", "2026-10-15T11:59:50Z"),
      live("req_2", "2026-10-15T11:59:00Z"),
      live("req_3", "2026-10-15T11:59:30Z"),
      live("req_0", "2026-10-15T11:57:00Z"),
    ];
    const landed: LogView[] = [logRow({ id: "req_2", started_at: "2026-10-15T11:59:00Z", status: 201 })];
    const ids = (rows: LiveRow[]) => rows.map((r) => r.id);
    expect(ids(mergeRunning(logged, running, landed, new Set()))).toEqual(["req_4", "req_3", "req_2", "req_1", "req_0"]);
    expect(mergeRunning(logged, running, landed, new Set()).find((r) => r.id === "req_2")?.status).toBe(201);
    expect(ids(mergeRunning(logged, running, [], new Set(["req_4"])))).toEqual(["req_3", "req_2", "req_1", "req_0"]);
    expect(ids(mergeRunning(logged, running, landed, new Set(["req_2"])))).toEqual(["req_4", "req_3", "req_1", "req_0"]);
    expect(mergeRunning(logged, [], [], new Set())).toBe(logged);
    expect(mergeRunning(logged, [live("req_3", "2026-10-15T11:59:30Z")], [], new Set())).toBe(logged);
    const same = [live("req_b", "2026-10-15T11:59:00Z"), live("req_a", "2026-10-15T11:59:00Z")];
    expect(ids(mergeRunning([], [...same].reverse(), [], new Set()))).toEqual(["req_b", "req_a"]);
  });
});

describe("counting output", () => {
  it("grows from the count drawn to the new one, and stays when still", () => {
    const o = { from: 10, to: 40, at: 1000, firstAt: 0 };
    expect(shownOutput(o, 1000)).toBe(10);
    expect(shownOutput(o, 1150)).toBe(25);
    expect(shownOutput(o, 5000)).toBe(40);
    expect(shownOutput(o, 900)).toBe(10);
    expect(shownOutput(o, 1000, true)).toBe(40);
    expect(shownOutput({ ...o, at: -Infinity }, 1000)).toBe(40);
  });

  it("says tokens a second once a second of output has at least 20 tokens", () => {
    expect(outputRate({ from: 0, to: 100, at: 3000, firstAt: 1000 }, 3000)).toBe(50);
    expect(outputRate({ from: 0, to: 100, at: 3000, firstAt: 1000 }, 9000)).toBe(50);
    expect(outputRate({ from: 0, to: 10, at: 3000, firstAt: 1000 }, 3000)).toBeNull();
    expect(outputRate({ from: 0, to: 100, at: 1500, firstAt: 1000 }, 1500)).toBeNull();
    expect(outputRate({ from: 0, to: 100, at: -Infinity, firstAt: 1000 }, 3000)).toBeNull();
    expect(outputRate({ from: 0, to: 100, at: 3000, firstAt: null }, 3000)).toBeNull();
  });
});

describe("watching running requests", () => {
  let hidden = false;
  beforeEach(() => {
    hidden = false;
    vi.spyOn(document, "hidden", "get").mockImplementation(() => hidden);
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
  });

  const watch = (filters = {}, enabled = true) =>
    renderHook((p: { enabled: boolean }) => useRunningRows({ org: ORG, project: PROJECT, filters, enabled: p.enabled }), {
      wrapper,
      initialProps: { enabled },
    });

  it("asks for nothing while off", async () => {
    const { result } = watch({}, false);
    await act(async () => {});
    expect(requests("GET", RUNNING)).toHaveLength(0);
    expect(result.current.rows).toEqual([]);
  });

  it("shows the running requests, their progress and their end, then the log entry in their place", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"], shouldAdvanceTime: true });
    const s = liveStream();
    on("GET", RUNNING, s.response);
    const { result, rerender } = watch({ key: "key_web", range: "1h" });
    await waitFor(() => expect(requests("GET", RUNNING)).toHaveLength(1));
    expect(Object.fromEntries(requests("GET", RUNNING)[0]?.query ?? [])).toMatchObject({ key: "key_web" });

    s.send("snapshot", {
      running: [runningView(), runningView({ id: "req_old", started_at: "2026-10-15T11:59:00Z", phase: "waiting", first_output_ms: null, stream: false })],
      total: 2,
    });
    await waitFor(() => expect(result.current.rows.map((r) => r.id)).toEqual(["req_live", "req_old"]));
    const live = result.current.rows[0];
    expect(live?.running).toMatchObject({ phase: "streaming", tries: 1, firstOutputMs: 400, inputTokens: 1200 });
    expect(result.current.total).toBe(2);
    expect(result.current.output.get("req_live")).toMatchObject({ to: 40 });

    const rows = result.current.rows;
    s.send("update", {
      progress: [
        { id: "req_live", output_tokens: 90 },
        { id: "req_gone", output_tokens: 1 },
      ],
      total: 2,
    });
    await waitFor(() => expect(result.current.output.get("req_live")?.to).toBe(90));
    expect(result.current.rows).toBe(rows);

    s.send("update", { running: [runningView({ phase: "tool_call", output_tokens: 120 })], total: 2 });
    await waitFor(() => expect(result.current.rows[0]?.running?.phase).toBe("tool_call"));

    on("GET", LOGS, page([logRow({ id: "req_live", started_at: "2026-10-15T11:59:58Z" }), logRow({ id: "req_other" })]));
    s.send("update", {
      ended: [
        { id: "req_live", status: 200, duration_ms: 4100 },
        { id: "req_unknown", status: 200 },
      ],
      total: 1,
    });
    await waitFor(() => expect(result.current.rows[0]?.running?.ended).toEqual({ status: 200, durationMs: 4100 }));
    expect(result.current.output.get("req_live")).toMatchObject({ to: 120 });
    await act(() => vi.advanceTimersByTimeAsync(1200));
    await waitFor(() => expect(result.current.landed.map((r) => r.id)).toEqual(["req_live"]));
    expect(result.current.rows.map((r) => r.id)).toEqual(["req_old"]);
    const asked = Object.fromEntries(requests("GET", LOGS)[0]?.query ?? []);
    expect(asked).toMatchObject({ from: "2026-10-15T11:59:58Z", to: "2026-10-15T11:59:58.001Z", key: "key_web", limit: "100" });
    s.end();
    rerender({ enabled: false });
    expect(result.current.rows).toEqual([]);
    expect(result.current.landed.map((r) => r.id)).toEqual(["req_live"]);
  });

  it("changes its rows at most once a second while requests come and go, and at once after a quiet second", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "performance"], shouldAdvanceTime: true });
    const s = liveStream();
    on("GET", RUNNING, s.response);
    const { result } = watch();
    await waitFor(() => expect(requests("GET", RUNNING)).toHaveLength(1));
    const ids = () => result.current.rows.map((r) => r.id);
    s.send("snapshot", { running: [runningView({ id: "req_a", started_at: "2026-10-15T11:59:00Z" })], total: 1 });
    await waitFor(() => expect(ids()).toEqual(["req_a"]));

    s.send("update", { running: [runningView({ id: "req_b", started_at: "2026-10-15T11:59:10Z" })], total: 2 });
    await act(() => vi.advanceTimersByTimeAsync(300));
    s.send("update", { running: [runningView({ id: "req_c", started_at: "2026-10-15T11:59:20Z" })], total: 3 });
    await act(() => vi.advanceTimersByTimeAsync(300));
    expect(ids()).toEqual(["req_a"]);
    await act(() => vi.advanceTimersByTimeAsync(500));
    expect(ids()).toEqual(["req_c", "req_b", "req_a"]);
    expect(result.current.total).toBe(3);

    await act(() => vi.advanceTimersByTimeAsync(1500));
    s.send("update", { running: [runningView({ id: "req_d", started_at: "2026-10-15T11:59:30Z" })], total: 4 });
    await waitFor(() => expect(ids()).toEqual(["req_d", "req_c", "req_b", "req_a"]));
    s.end();
  });

  it("asks again for a log entry that isn't written yet, and lets the row go after a while", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"], shouldAdvanceTime: true });
    const s = liveStream();
    on("GET", RUNNING, s.response);
    let found: LogView[] = [];
    on("GET", LOGS, () => page(found));
    const { result } = watch();
    s.send("snapshot", { running: [runningView(), runningView({ id: "req_slow", started_at: "2026-10-15T11:59:00Z" })], total: 2 });
    await waitFor(() => expect(result.current.rows).toHaveLength(2));
    s.send("update", {
      ended: [
        { id: "req_live", status: 200, duration_ms: 10 },
        { id: "req_slow", status: 502, duration_ms: 10 },
      ],
      total: 0,
    });
    await waitFor(() => expect(result.current.rows.every((r) => r.running?.ended)).toBe(true));
    await act(() => vi.advanceTimersByTimeAsync(1200));
    await waitFor(() => expect(requests("GET", LOGS)).toHaveLength(1));
    expect(Object.fromEntries(requests("GET", LOGS)[0]?.query ?? [])).toMatchObject({ from: "2026-10-15T11:59:00Z", to: "2026-10-15T11:59:58.001Z" });
    found = [logRow({ id: "req_live" })];
    on("GET", LOGS, () => (requests("GET", LOGS).length === 2 ? Promise.reject(new TypeError("offline")) : page(found)));
    await act(() => vi.advanceTimersByTimeAsync(1200));
    await act(() => vi.advanceTimersByTimeAsync(1200));
    await waitFor(() => expect(result.current.landed.map((r) => r.id)).toEqual(["req_live"]));
    expect(result.current.rows.map((r) => r.id)).toEqual(["req_slow"]);
    for (let i = 0; i < 8; i++) await act(() => vi.advanceTimersByTimeAsync(1200));
    await waitFor(() => expect(result.current.rows).toEqual([]));
    const asked = requests("GET", LOGS).length;
    await act(() => vi.advanceTimersByTimeAsync(5000));
    expect(requests("GET", LOGS)).toHaveLength(asked);
  });

  it("orders requests that started together by id, and lands those that ended together with one question", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"], shouldAdvanceTime: true });
    const s = liveStream();
    on("GET", RUNNING, s.response);
    const at = (id: string, started_at: string) => runningView({ id, started_at });
    const { result } = watch();
    s.send("snapshot", {
      running: [
        at("req_a", "2026-10-15T11:59:00Z"),
        at("req_c", "2026-10-15T11:59:00Z"),
        at("req_b", "2026-10-15T11:59:00Z"),
        runningView({ id: "req_early", started_at: "2026-10-15T11:58:00Z", input_tokens: null }),
        at("req_late", "2026-10-15T11:59:30Z"),
      ],
      total: 5,
    });
    await waitFor(() => expect(result.current.rows.map((r) => r.id)).toEqual(["req_late", "req_c", "req_b", "req_a", "req_early"]));
    expect(result.current.rows.at(-1)?.running?.inputTokens).toBeNull();

    on("GET", LOGS, apiError(500, "internal", "Something went wrong."));
    s.send("update", {
      ended: [
        { id: "req_a", status: 200, duration_ms: 10 },
        { id: "req_late", status: 200, duration_ms: 10 },
        { id: "req_early" },
        { id: "req_c", status: 499, duration_ms: 10 },
      ],
      total: 1,
    });
    await waitFor(() => expect(result.current.rows.find((r) => r.id === "req_early")?.running?.ended).toEqual({ status: null, durationMs: null }));
    await act(() => vi.advanceTimersByTimeAsync(1200));
    await waitFor(() => expect(requests("GET", LOGS)).toHaveLength(1));
    expect(Object.fromEntries(requests("GET", LOGS)[0]?.query ?? [])).toMatchObject({ from: "2026-10-15T11:58:00Z", to: "2026-10-15T11:59:30.001Z" });
    expect(result.current.landed).toEqual([]);

    on("GET", LOGS, page(["req_a", "req_late", "req_early", "req_c"].map((id) => logRow({ id }))));
    await act(() => vi.advanceTimersByTimeAsync(1200));
    await waitFor(() => expect(result.current.rows.map((r) => r.id)).toEqual(["req_b"]));
    expect(result.current.landed).toHaveLength(4);
    s.end();
  });

  it("forgets what it was asking for once the page closes", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"], shouldAdvanceTime: true });
    const s = liveStream();
    on("GET", RUNNING, s.response);
    let answer: (r: unknown) => void = () => {};
    on("GET", LOGS, () => new Promise<unknown>((resolve) => (answer = resolve)));
    const { result, unmount } = watch();
    s.send("snapshot", { running: [runningView()], total: 1 });
    await waitFor(() => expect(result.current.rows).toHaveLength(1));
    s.send("update", { ended: [{ id: "req_live", status: 200, duration_ms: 10 }], total: 0 });
    await act(() => vi.advanceTimersByTimeAsync(1200));
    await waitFor(() => expect(requests("GET", LOGS)).toHaveLength(1));
    unmount();
    answer(page([logRow({ id: "req_live" })]));
    await act(() => vi.advanceTimersByTimeAsync(5000));
    expect(requests("GET", LOGS)).toHaveLength(1);

    let refuse: (e: Error) => void = () => {};
    on("GET", RUNNING, () => new Promise<Response>((_resolve, reject) => (refuse = reject)));
    const closing = watch();
    await waitFor(() => expect(requests("GET", RUNNING)).toHaveLength(2));
    closing.unmount();
    refuse(new DOMException("The page closed.", "AbortError"));
    await act(() => vi.advanceTimersByTimeAsync(5000));
    expect(requests("GET", RUNNING)).toHaveLength(2);
  });

  it("skips events it doesn't know, and takes an answer that isn't an event stream as a failure", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"], shouldAdvanceTime: true });
    on("GET", RUNNING, eventStream('event: ping\ndata: {}\n\nevent: snapshot\ndata: {"kind":"snapshot","running":[],"progress":[],"ended":[],"total":3}\n\n'));
    const { result } = watch();
    await waitFor(() => expect(result.current.total).toBe(3));
    on("GET", RUNNING, () => new Response(new ReadableStream({ start: (c) => c.close() })));
    await act(() => vi.advanceTimersByTimeAsync(1000));
    await waitFor(() => expect(requests("GET", RUNNING)).toHaveLength(2));
    await act(() => vi.advanceTimersByTimeAsync(1000));
    await waitFor(() => expect(requests("GET", RUNNING)).toHaveLength(3));
  });

  it("opens the stream again when it ends, and takes a request the new snapshot lacks as ended", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"], shouldAdvanceTime: true });
    const first = liveStream();
    on("GET", RUNNING, first.response);
    on("GET", LOGS, page([]));
    const { result } = watch();
    first.send("snapshot", { running: [runningView(), runningView({ id: "req_stays", started_at: "2026-10-15T11:59:00Z" })], total: 2 });
    await waitFor(() => expect(result.current.rows).toHaveLength(2));
    const second = liveStream();
    on("GET", RUNNING, second.response);
    first.end();
    await act(() => vi.advanceTimersByTimeAsync(1000));
    await waitFor(() => expect(requests("GET", RUNNING)).toHaveLength(2));
    second.send("snapshot", { running: [runningView({ id: "req_stays", started_at: "2026-10-15T11:59:00Z" })], total: 1 });
    await waitFor(() => expect(result.current.rows.find((r) => r.id === "req_live")?.running?.ended).toEqual({ status: null, durationMs: null }));
    expect(result.current.rows.find((r) => r.id === "req_stays")?.running?.ended).toBeUndefined();
    second.end();
  });

  it("stops for good when the gateway refuses, and tries again later after a failure", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"], shouldAdvanceTime: true });
    on("GET", RUNNING, apiError(403, "permission_denied", "You need View request logs."));
    const refused = watch();
    await waitFor(() => expect(requests("GET", RUNNING)).toHaveLength(1));
    await act(() => vi.advanceTimersByTimeAsync(60_000));
    expect(requests("GET", RUNNING)).toHaveLength(1);
    refused.unmount();

    on("GET", RUNNING, apiError(503, "unavailable", "Kaeso is busy."));
    watch();
    await waitFor(() => expect(requests("GET", RUNNING)).toHaveLength(2));
    await act(() => vi.advanceTimersByTimeAsync(1000));
    await waitFor(() => expect(requests("GET", RUNNING)).toHaveLength(3));
    on("GET", RUNNING, json({ not: "a stream" }));
    await act(() => vi.advanceTimersByTimeAsync(2000));
    await waitFor(() => expect(requests("GET", RUNNING)).toHaveLength(4));
    on("GET", RUNNING, apiError(429, "rate_limited", "Too many consoles are watching running requests on this gateway; try again in a minute."));
    await act(() => vi.advanceTimersByTimeAsync(5000));
    await waitFor(() => expect(requests("GET", RUNNING)).toHaveLength(5));
    for (const wait of [10_000, 30_000, 30_000]) await act(() => vi.advanceTimersByTimeAsync(wait));
    await waitFor(() => expect(requests("GET", RUNNING)).toHaveLength(8));
  });

  it("closes the stream while the tab is hidden and opens it again when it shows", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"], shouldAdvanceTime: true });
    const s = liveStream();
    on("GET", RUNNING, s.response);
    const { result, rerender } = watch();
    s.send("snapshot", { running: [runningView()], total: 1 });
    await waitFor(() => expect(result.current.rows).toHaveLength(1));
    hidden = true;
    act(() => void document.dispatchEvent(new Event("visibilitychange")));
    await act(() => vi.advanceTimersByTimeAsync(5000));
    expect(requests("GET", RUNNING)).toHaveLength(1);
    const again = liveStream();
    on("GET", RUNNING, again.response);
    hidden = false;
    act(() => void document.dispatchEvent(new Event("visibilitychange")));
    await act(() => vi.advanceTimersByTimeAsync(0));
    await waitFor(() => expect(requests("GET", RUNNING)).toHaveLength(2));
    again.send("snapshot", { running: [runningView()], total: 1 });
    await waitFor(() => expect(result.current.total).toBe(1));

    rerender({ enabled: false });
    expect(result.current.rows).toEqual([]);
    await act(() => vi.advanceTimersByTimeAsync(5000));
    expect(requests("GET", RUNNING)).toHaveLength(2);
  });

  it("doesn't open the stream from a hidden tab", async () => {
    hidden = true;
    watch();
    await act(async () => {});
    expect(requests("GET", RUNNING)).toHaveLength(0);
  });
});
