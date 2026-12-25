import { QueryClient, queryOptions } from "@tanstack/react-query";
import { afterEach, describe, expect, it, vi } from "vitest";
import { inTime } from "./in-time";

const query = (queryFn: () => Promise<string>) => queryOptions({ queryKey: ["list"], queryFn, staleTime: 0 });

describe("waiting for what shapes a page", () => {
  afterEach(() => vi.useRealTimers());

  it("waits for the first answer, and for nothing once one is cached", async () => {
    const client = new QueryClient();
    await inTime(
      client,
      query(() => Promise.resolve("first")),
    );
    expect(client.getQueryData(["list"])).toBe("first");
    await inTime(
      client,
      query(() => new Promise(() => {})),
    );
    expect(client.isFetching()).toBe(1);
  });

  it("goes on without an answer that takes too long", async () => {
    vi.useFakeTimers();
    let on = false;
    void inTime(
      new QueryClient(),
      query(() => new Promise(() => {})),
    ).then(() => (on = true));
    await vi.advanceTimersByTimeAsync(1_900);
    expect(on).toBe(false);
    await vi.advanceTimersByTimeAsync(200);
    expect(on).toBe(true);
  });
});
