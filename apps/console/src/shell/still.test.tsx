import { act } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

let isStill: boolean;

async function fresh() {
  vi.resetModules();
  const still = await import("./still");
  isStill = false;
  void still.whenStill().then(() => (isStill = true));
  return still;
}

const pass = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));

beforeEach(() => {
  vi.useFakeTimers();
  return () => {
    vi.useRealTimers();
    vi.restoreAllMocks();
  };
});

describe("a page that stands", () => {
  it("is drawn once its answers are in, and still when nothing has been on its way for a moment after", async () => {
    const { lookForStill, whenDrawn } = await fresh();
    const { queryClient } = await import("~/query");
    const fetching = vi.spyOn(queryClient, "isFetching").mockReturnValue(1);
    let drawn = false;
    void whenDrawn().then(() => (drawn = true));
    await pass(5000);
    expect(isStill, "before a page is drawn").toBe(false);
    lookForStill();
    await pass(2000);
    expect(drawn).toBe(false);
    fetching.mockReturnValue(0);
    await pass(50);
    expect(drawn).toBe(true);
    await pass(500);
    expect(isStill).toBe(false);
    await pass(100);
    expect(isStill).toBe(true);
  });

  it.each(["pointermove", "pointerdown", "touchstart", "keydown", "popstate"])("is taken for still as soon as somebody touches it (%s)", async (sign) => {
    await fresh();
    window.dispatchEvent(new Event(sign));
    await pass(0);
    expect(isStill).toBe(true);
  });

  it("isn't looked at any more once it is left", async () => {
    const { lookForStill } = await fresh();
    lookForStill()();
    await pass(5000);
    expect(isStill).toBe(false);
  });

  it("is taken for still five seconds after the shell, whatever is on its way and also where no page was drawn", async () => {
    const { stillAtTheLatest } = await fresh();
    const { queryClient } = await import("~/query");
    vi.spyOn(queryClient, "isFetching").mockReturnValue(1);
    stillAtTheLatest();
    await pass(3000);
    stillAtTheLatest();
    await pass(1900);
    expect(isStill).toBe(false);
    await pass(200);
    expect(isStill).toBe(true);
  });
});
