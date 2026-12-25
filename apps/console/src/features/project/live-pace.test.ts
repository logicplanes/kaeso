import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { livePace } from "./live-pace";

describe("how soon a project's overview asks for new requests", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());
  const newest = (id?: string) => ({ state: { data: id ? [{ id }] : [] } });

  it("slows down once nothing new came for five minutes, and speeds up with the next request", () => {
    const pace = livePace();
    expect(pace(newest("req_1"))).toBe(5_000);
    vi.advanceTimersByTime(299_000);
    expect(pace(newest("req_1"))).toBe(5_000);
    vi.advanceTimersByTime(1_000);
    expect(pace(newest("req_1"))).toBe(30_000);
    expect(pace(newest("req_2"))).toBe(5_000);
  });

  it("slows down for a project without requests too", () => {
    const pace = livePace();
    expect(pace(newest())).toBe(5_000);
    vi.advanceTimersByTime(300_000);
    expect(pace(newest())).toBe(30_000);
  });
});
