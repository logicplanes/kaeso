import { act, renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { useMinute } from "./timeline";

describe("the minute a live view shows", () => {
  afterEach(() => vi.useRealTimers());

  it("moves on by itself once the next minute starts", () => {
    vi.useFakeTimers({ now: new Date("2026-10-14T12:00:50Z") });
    const { result } = renderHook(() => useMinute());
    expect(result.current).toBe(Date.parse("2026-10-14T12:00:00Z"));
    act(() => vi.advanceTimersByTime(15_000));
    expect(result.current).toBe(Date.parse("2026-10-14T12:01:00Z"));
  });
});
