import { describe, expect, it, vi } from "vitest";
import { idleAfter, whenIdle } from "./when-idle.js";

describe("whenIdle", () => {
  it("waits for the app's first page, if it names one, and then for the browser", async () => {
    vi.useFakeTimers();
    let come = () => {};
    idleAfter(new Promise<void>((resolve) => (come = resolve)));
    const [run, never] = [vi.fn(), vi.fn()];
    whenIdle(run);
    const cancel = whenIdle(never);
    await vi.advanceTimersByTimeAsync(10_000);
    expect(run).not.toHaveBeenCalled();
    cancel();
    come();
    await vi.advanceTimersByTimeAsync(299);
    expect(run).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(1);
    expect(run).toHaveBeenCalledTimes(1);
    expect(never).not.toHaveBeenCalled();
    const after = vi.fn();
    whenIdle(after);
    vi.advanceTimersByTime(300);
    expect(after, "as ever from then on").toHaveBeenCalledTimes(1);
    vi.useRealTimers();
  });

  it("goes on when the first page fails, and leaves no rejection for the app to catch", async () => {
    vi.useFakeTimers();
    const unhandled = vi.fn();
    process.on("unhandledRejection", unhandled);
    let fail: (reason: Error) => void = () => {};
    idleAfter(new Promise((_, reject) => (fail = reject)));
    const [before, after] = [vi.fn(), vi.fn()];
    whenIdle(before);
    fail(new Error("The page did not load"));
    await vi.advanceTimersByTimeAsync(300);
    expect(before).toHaveBeenCalledTimes(1);
    whenIdle(after);
    await vi.advanceTimersByTimeAsync(300);
    expect(after).toHaveBeenCalledTimes(1);
    vi.useRealTimers();
    await new Promise((resolve) => setTimeout(resolve));
    process.off("unhandledRejection", unhandled);
    expect(unhandled).not.toHaveBeenCalled();
  });

  it("waits for the later of two moments, also when the earlier one comes first", async () => {
    vi.useFakeTimers();
    const come: (() => void)[] = [];
    const moment = () => new Promise<void>((resolve) => come.push(resolve));
    idleAfter(moment());
    idleAfter(moment());
    come[0]!();
    await vi.advanceTimersByTimeAsync(0);
    const run = vi.fn();
    whenIdle(run);
    await vi.advanceTimersByTimeAsync(10_000);
    expect(run).not.toHaveBeenCalled();
    come[1]!();
    await vi.advanceTimersByTimeAsync(300);
    expect(run).toHaveBeenCalledTimes(1);
    vi.useRealTimers();
  });

  it("runs once the browser is idle, or soon where it can't tell, and not after it is cancelled", () => {
    const requests: { run: () => void; timeout: number | undefined }[] = [];
    vi.stubGlobal("requestIdleCallback", (run: () => void, options?: { timeout?: number }) => requests.push({ run, timeout: options?.timeout }));
    vi.stubGlobal("cancelIdleCallback", vi.fn());
    const idle = vi.fn();
    const cancel = whenIdle(idle);
    expect(requests).toEqual([{ run: idle, timeout: 2000 }]);
    cancel();
    expect(cancelIdleCallback).toHaveBeenCalledWith(1);
    vi.unstubAllGlobals();

    vi.useFakeTimers();
    const soon = vi.fn();
    whenIdle(soon);
    vi.advanceTimersByTime(299);
    expect(soon).not.toHaveBeenCalled();
    vi.advanceTimersByTime(1);
    expect(soon).toHaveBeenCalledTimes(1);
    const never = vi.fn();
    whenIdle(never)();
    vi.runAllTimers();
    expect(never).not.toHaveBeenCalled();
    vi.useRealTimers();
  });
});
