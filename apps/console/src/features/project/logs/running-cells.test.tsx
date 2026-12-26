import { act, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { runningView } from "~/test/fixtures/project-logs";
import { view, type LiveRow, type Output, type RunningState } from "./running";
import { RunningAnnouncer, RunningDuration, RunningStatus, RunningSummary, RunningTokens, Ticking, elapsedText, phaseLabel } from "./running-cells";
import { onTick, stillNumbers } from "./ticker";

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
  vi.useFakeTimers({ toFake: ["performance", "setTimeout", "clearTimeout", "Date"] });
  vi.spyOn(document, "hidden", "get").mockImplementation(() => hidden);
  vi.stubGlobal("matchMedia", (query: string) => ({ matches: reduced && query.includes("reduce"), media: query }));
});
afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("the page's clock", () => {
  it("writes five times a second, never while the tab is hidden, and at once when it shows again", () => {
    const seen: number[] = [];
    const stop = onTick(document.createElement("span"), (now) => seen.push(now));
    expect(seen).toHaveLength(1);
    vi.advanceTimersByTime(1000);
    expect(seen).toHaveLength(6);

    hidden = true;
    document.dispatchEvent(new Event("visibilitychange"));
    vi.advanceTimersByTime(2000);
    expect(seen).toHaveLength(6);
    hidden = false;
    document.dispatchEvent(new Event("visibilitychange"));
    expect(seen).toHaveLength(7);
    vi.advanceTimersByTime(400);
    expect(seen).toHaveLength(9);

    const second: number[] = [];
    const stopSecond = onTick(document.createElement("span"), (now) => second.push(now));
    stop();
    vi.advanceTimersByTime(400);
    expect(seen).toHaveLength(9);
    expect(second).toHaveLength(3);
    stopSecond();
    vi.advanceTimersByTime(1000);
    expect(second).toHaveLength(3);
  });

  it("writes only rows on screen, watching each row once for all its numbers, and a row that comes on screen at once", () => {
    const watched: { callback: IntersectionObserverCallback; targets: Element[] }[] = [];
    vi.stubGlobal(
      "IntersectionObserver",
      class {
        targets: Element[] = [];
        constructor(public callback: IntersectionObserverCallback) {
          watched.push(this);
        }
        observe(el: Element) {
          this.targets.push(el);
        }
        unobserve(el: Element) {
          this.targets = this.targets.filter((t) => t !== el);
        }
      },
    );
    const row = document.createElement("div");
    row.setAttribute("role", "row");
    const [duration, tokens] = [document.createElement("span"), document.createElement("span")];
    row.append(duration, tokens);
    const seen: string[] = [];
    const stopDuration = onTick(duration, () => seen.push("duration"));
    const stopTokens = onTick(tokens, () => seen.push("tokens"));
    const observer = watched.at(-1);
    if (!observer) throw new Error("no observer");
    expect(observer.targets).toEqual([row]);
    const show = (isIntersecting: boolean) =>
      observer.callback([{ target: row, isIntersecting } as unknown as IntersectionObserverEntry], {} as IntersectionObserver);
    show(false);
    observer.callback([{ target: document.createElement("div"), isIntersecting: true } as unknown as IntersectionObserverEntry], {} as IntersectionObserver);
    const sheet: number[] = [];
    const stopSheet = onTick(document.createElement("span"), (now) => sheet.push(now));
    seen.length = 0;
    vi.advanceTimersByTime(1000);
    document.dispatchEvent(new Event("visibilitychange"));
    expect(seen).toEqual([]);
    expect(sheet).toHaveLength(7);
    stopSheet();
    show(true);
    expect(seen).toEqual(["duration", "tokens"]);
    vi.advanceTimersByTime(400);
    expect(seen).toHaveLength(6);
    show(false);
    vi.advanceTimersByTime(1000);
    expect(seen).toHaveLength(6);
    stopDuration();
    expect(observer.targets).toEqual([row]);
    stopTokens();
    expect(observer.targets).toEqual([]);
  });

  it("writes everything where the browser can't say what is on screen", () => {
    vi.stubGlobal("IntersectionObserver", undefined);
    const seen: number[] = [];
    const stop = onTick(document.createElement("span"), (now) => seen.push(now));
    vi.advanceTimersByTime(400);
    expect(seen).toHaveLength(3);
    stop();
  });

  it("keeps numbers still with reduced motion, and moves them where a browser can't say", () => {
    expect(stillNumbers()).toBe(false);
    reduced = true;
    expect(stillNumbers()).toBe(true);
    vi.stubGlobal("matchMedia", undefined);
    expect(stillNumbers()).toBe(false);
  });

  it("writes its text into the page without drawing the row again, and shows its still text with reduced motion", () => {
    let n = 0;
    const { container, unmount } = render(<Ticking text={() => `${++n}`} still="—" />);
    const shown = () => Number(container.textContent);
    const first = shown();
    expect(first).toBeGreaterThan(0);
    act(() => void vi.advanceTimersByTime(250));
    expect(shown()).toBeGreaterThan(first);
    unmount();

    reduced = true;
    const still = render(<Ticking text={() => `${++n}`} still="—" />);
    const asked = n;
    act(() => void vi.advanceTimersByTime(2000));
    expect(still.container).toHaveTextContent("—");
    expect(n).toBe(asked);
  });
});

describe("a running request's cells", () => {
  it("names every phase", () => {
    expect(
      ["starting", "waiting", "retrying", "falling_back", "streaming", "thinking", "tool_call"].map((p) => phaseLabel(p as RunningState["phase"])),
    ).toEqual(["Starting", "Waiting for the provider", "Trying again", "Falling back", "Streaming", "Thinking", "Writing a tool call"]);
    expect(elapsedText(1234)).toBe("1.2 s");
    expect(elapsedText(2000)).toBe("2.0 s");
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

  it("stays still with reduced motion: no clock, no count, until the request ends", () => {
    reduced = true;
    const now = performance.now();
    const output = new Map<string, Output>([["req_live", { from: 0, to: 300, at: now, firstAt: now - 3000 }]]);
    const duration = render(<RunningDuration running={state({ since: now - 2000 })} />);
    const tokens = render(<RunningTokens row={row(state())} output={output} />);
    act(() => void vi.advanceTimersByTime(2000));
    expect(duration.container).toHaveTextContent(/^—$/);
    expect(tokens.container).toHaveTextContent(/^≈ 1,200 \/ —$/);
    duration.rerender(<RunningDuration running={state({ ended: { status: 200, durationMs: 4100 } })} />);
    expect(duration.container).toHaveTextContent("4.1 s");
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
