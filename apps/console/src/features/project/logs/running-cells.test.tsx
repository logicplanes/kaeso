import { act, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { runningView } from "~/test/fixtures/project-logs";
import { view, type LiveRow, type Output, type RunningState } from "./running";
import { RunningAnnouncer, RunningDuration, RunningStatus, RunningSummary, RunningTokens, Ticking, elapsedText, phaseLabel } from "./running-cells";
import { onTick, tickEvery } from "./ticker";

const state = (overrides: Partial<RunningState> = {}): RunningState => ({
  phase: "streaming",
  tries: 1,
  since: 0,
  firstOutputMs: 400,
  inputTokens: 1200,
  ...overrides,
});

const row = (running: RunningState, overrides = {}): LiveRow => ({ ...view(runningView(overrides)), running });

let reduced = false;
let hidden = false;

beforeEach(() => {
  reduced = false;
  hidden = false;
  vi.useFakeTimers({ toFake: ["requestAnimationFrame", "cancelAnimationFrame", "performance", "setTimeout", "clearTimeout", "Date"] });
  vi.spyOn(document, "hidden", "get").mockImplementation(() => hidden);
  vi.stubGlobal("matchMedia", (query: string) => ({ matches: reduced && query.includes("reduce"), media: query }));
});
afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("the page's clock", () => {
  it("writes five times a second, once with reduced motion, and never while hidden", () => {
    const seen: number[] = [];
    const stop = onTick((now) => seen.push(now));
    expect(seen).toHaveLength(1);
    vi.advanceTimersByTime(1000);
    expect(seen.length).toBeGreaterThanOrEqual(5);
    expect(seen.length).toBeLessThanOrEqual(6);

    reduced = true;
    expect(tickEvery()).toBe(1000);
    const before = seen.length;
    vi.advanceTimersByTime(2000);
    expect(seen.length - before).toBeLessThanOrEqual(2);

    reduced = false;
    hidden = true;
    vi.advanceTimersByTime(100);
    const whileHidden = seen.length;
    vi.advanceTimersByTime(2000);
    expect(seen).toHaveLength(whileHidden);
    hidden = false;
    document.dispatchEvent(new Event("visibilitychange"));
    vi.advanceTimersByTime(500);
    expect(seen.length).toBeGreaterThan(whileHidden);

    const second: number[] = [];
    const stopSecond = onTick((now) => second.push(now));
    stop();
    vi.advanceTimersByTime(300);
    const after = seen.length;
    vi.advanceTimersByTime(300);
    expect(seen).toHaveLength(after);
    expect(second.length).toBeGreaterThan(1);
    stopSecond();
    hidden = true;
    document.dispatchEvent(new Event("visibilitychange"));
  });

  it("knows no matchMedia, as in an old browser", () => {
    vi.stubGlobal("matchMedia", undefined);
    expect(tickEvery()).toBe(200);
  });

  it("writes its text into the page without drawing the row again", () => {
    let n = 0;
    const { container, unmount } = render(<Ticking text={() => `${++n}`} />);
    const shown = () => Number(container.textContent);
    const first = shown();
    expect(first).toBeGreaterThan(0);
    act(() => void vi.advanceTimersByTime(250));
    expect(shown()).toBeGreaterThan(first);
    unmount();
  });
});

describe("a running request's cells", () => {
  it("names every phase", () => {
    expect(
      ["starting", "waiting", "retrying", "falling_back", "streaming", "thinking", "tool_call"].map((p) => phaseLabel(p as RunningState["phase"])),
    ).toEqual(["Starting", "Waiting for the provider", "Trying again", "Falling back", "Streaming", "Thinking", "Writing a tool call"]);
    expect(elapsedText(1234)).toBe("1.23 s");
    expect(elapsedText(12_345)).toBe("12.3 s");
    expect(elapsedText(150_000)).toBe("2 min 30 s");
    expect(elapsedText(-5)).toBe("0 ms");
  });

  it("says it runs in words in a row and with a spinner in its sheet, then shows the status it ended with", () => {
    const { rerender, container } = render(<RunningStatus running={state()} />);
    expect(screen.getByText("Running")).toBeVisible();
    expect(container.querySelector("svg")).toBeNull();
    rerender(<RunningStatus running={state()} spinner />);
    expect(screen.getByText("Running")).toBeInTheDocument();
    expect(container.querySelector("svg")).toHaveAttribute("aria-hidden", "true");
    rerender(<RunningStatus running={state({ ended: { status: 429, durationMs: 10 } })} />);
    expect(container).toHaveTextContent("429");
    rerender(<RunningStatus running={state({ ended: { status: null, durationMs: null } })} />);
    expect(container).toHaveTextContent("—");
  });

  it("counts its time up, then keeps how long it took", () => {
    const { rerender, container } = render(<RunningDuration running={state({ since: performance.now() - 2000 })} />);
    expect(container).toHaveTextContent("2.00 s");
    act(() => void vi.advanceTimersByTime(1300));
    expect(container.textContent).toMatch(/^3\.[123]\d s$/);
    rerender(<RunningDuration running={state({ ended: { status: 200, durationMs: 4100 } })} />);
    expect(container).toHaveTextContent("4.1 s");
    rerender(<RunningDuration running={state({ ended: { status: null, durationMs: null } })} />);
    expect(container).toHaveTextContent("—");
  });

  it("counts a stream's output up smoothly, with its tokens a second", () => {
    const now = performance.now();
    const output = new Map<string, Output>([["req_live", { from: 0, to: 300, at: now, firstAt: now - 3000 }]]);
    const { container, rerender } = render(<RunningTokens row={row(state())} output={output} />);
    expect(container).toHaveTextContent("≈ 1,200 / 0");
    act(() => void vi.advanceTimersByTime(250));
    expect(Number(/\/ ([\d,]+)/.exec(container.textContent ?? "")?.[1])).toBeGreaterThan(0);
    act(() => void vi.advanceTimersByTime(250));
    expect(container).toHaveTextContent("≈ 1,200 / 300· 100/s");

    rerender(<RunningTokens row={row(state({ ended: { status: 200, durationMs: 10 } }))} output={output} />);
    act(() => void vi.advanceTimersByTime(200));
    expect(container).toHaveTextContent("≈ 1,200 / 300");
    expect(container).not.toHaveTextContent("/s");

    const quiet = new Map<string, Output>([["req_live", { from: 0, to: 0, at: now, firstAt: null }]]);
    rerender(<RunningTokens row={row(state({ inputTokens: null }), { stream: false })} output={quiet} />);
    act(() => void vi.advanceTimersByTime(200));
    expect(container).toHaveTextContent("≈ — / —");
    rerender(<RunningTokens row={row(state(), { stream: false })} output={new Map()} />);
    act(() => void vi.advanceTimersByTime(200));
    expect(container).toHaveTextContent("≈ 1,200 / —");
    rerender(<RunningTokens row={{ ...row(state()), running: undefined }} output={output} />);
    expect(container).toBeEmptyDOMElement();
  });

  it("opens as the tiles its log entry fills in", () => {
    const output = new Map<string, Output>();
    const { rerender, container } = render(
      <RunningSummary row={row(state({ phase: "waiting", firstOutputMs: null, since: performance.now() }))} output={output} />,
    );
    expect(container).toHaveTextContent("Waiting for the provider. Its details appear here when it ends.");
    expect(container).toHaveTextContent(/Duration.*First output—Waiting for the provider.*Tokens.*Cost—Once it ends/);
    const now = performance.now();
    const streamed = new Map<string, Output>([["req_live", { from: 300, to: 300, at: now, firstAt: now - 3000 }]]);
    rerender(<RunningSummary row={row(state({ tries: 2 }))} output={streamed} />);
    expect(container).toHaveTextContent("≈ 1,200 / 300100 a second");
    expect(container).toHaveTextContent("First output400 msFrom the provider");
    expect(container).toHaveTextContent("2 tries");
    rerender(<RunningSummary row={row(state({ ended: { status: 200, durationMs: 900 } }))} output={output} />);
    expect(container).toHaveTextContent("This request has ended; its details are on their way.");
    rerender(<RunningSummary row={{ ...row(state()), running: undefined }} output={output} />);
    expect(container).toBeEmptyDOMElement();
  });
});

describe("telling a screen reader how many requests run", () => {
  it("says the count politely, at most every ten seconds, and nothing while not watching", () => {
    vi.setSystemTime(new Date("2026-10-15T12:00:00Z"));
    const { rerender } = render(<RunningAnnouncer count={0} on={false} />);
    const status = screen.getByRole("status");
    expect(status).toHaveAttribute("aria-live", "polite");
    expect(status).toBeEmptyDOMElement();
    rerender(<RunningAnnouncer count={2} on />);
    act(() => void vi.advanceTimersByTime(0));
    expect(status).toHaveTextContent("2 requests running");
    rerender(<RunningAnnouncer count={1} on />);
    act(() => void vi.advanceTimersByTime(5000));
    expect(status).toHaveTextContent("2 requests running");
    rerender(<RunningAnnouncer count={0} on />);
    act(() => void vi.advanceTimersByTime(5000));
    expect(status).toHaveTextContent("No requests running");
  });
});
