import { act, renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { Estimate, useLeft, words } from "./left";
import type { Amount } from "./types";

const MB = 1_000_000;
afterEach(() => {
  vi.useRealTimers();
});

describe("how long a download still takes", () => {
  it("is said in words a person uses", () => {
    expect(words(12)).toEqual({ key: "left.seconds" });
    expect(words(70)).toEqual({ key: "left.minute" });
    expect(words(130)).toEqual({ key: "left.minutes", values: { minutes: 2 } });
    expect(words(4000)).toEqual({ key: "left.hour" });
  });

  const run = (speeds: number[], total = 600) => {
    const estimate = new Estimate();
    let done = 0;
    return speeds.map((speed, second) => {
      done += speed;
      return estimate.feed(second * 1000, done * MB, total * MB);
    });
  };

  it("comes once it has held for six seconds", () => {
    const said = run(Array<number>(20).fill(2));
    expect(said.findIndex((left) => left !== undefined)).toBe(9);
    expect(said.at(-1)).toEqual({ key: "left.minutes", values: { minutes: 5 } });
  });

  it("only counts down, and falls silent when the speed breaks in", () => {
    const said = run([...Array<number>(30).fill(4), ...Array<number>(30).fill(0.2)]);
    const minutes = said.map((left) => left?.values?.minutes ?? 0).filter((minute) => minute > 0);
    expect(minutes.length).toBeGreaterThan(5);
    const before = said.slice(0, 32).flatMap((left) => left?.values?.minutes ?? []);
    expect(before).toEqual([...before].sort((a, b) => b - a));
    expect(said.slice(30, 50)).toContain(undefined);
  });

  it("begins anew when another download begins, and says nothing at its end", () => {
    const estimate = new Estimate();
    for (let second = 0; second < 12; second++) estimate.feed(second * 1000, second * 10 * MB, 600 * MB);
    expect(estimate.feed(12_000, 5 * MB, 600 * MB)).toBeUndefined();
    expect(estimate.feed(13_000, 600 * MB, 600 * MB)).toBeUndefined();
  });

  it("stops promising an end when nothing more comes", () => {
    vi.useFakeTimers();
    const amount = (done: number): Amount => ({ done: done * MB, total: 600 * MB, unit: "bytes" });
    const { result, rerender } = renderHook(({ now }) => useLeft(now), { initialProps: { now: amount(0) as Amount | null } });
    for (let second = 1; second <= 15; second++) {
      rerender({ now: amount(second * 4) });
      act(() => void vi.advanceTimersByTime(1000));
    }
    expect(result.current).toEqual({ key: "left.minutes", values: { minutes: 2 } });
    act(() => void vi.advanceTimersByTime(30_000));
    expect(result.current).toBeUndefined();
    rerender({ now: null });
    expect(result.current).toBeUndefined();
  });
});
