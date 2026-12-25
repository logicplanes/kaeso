import { beforeEach, describe, expect, it, vi } from "vitest";
import { ApiError } from "./errors";

const refusal = (param: string | null, status = 400) => new ApiError({ type: "invalid_request", status, message: "`limit` must be between 1 and 100.", param });
const rows = Array.from({ length: 1250 }, (_, i) => i);

/** Gateways of an install, each with the most rows it gives at once, that answer in turn. */
function gateways(...most: number[]) {
  const asked: { limit: number; after?: string }[] = [];
  const fetchPage = (page: { limit: number; after?: string }) => {
    const limit = most[asked.length % most.length] ?? 0;
    asked.push(page);
    if (page.limit > limit) return Promise.reject(refusal("limit"));
    const from = Number(page.after ?? 0);
    const to = from + page.limit;
    return Promise.resolve({ data: rows.slice(from, to), has_more: to < rows.length, next_cursor: to < rows.length ? String(to) : null });
  };
  return { asked, fetchPage };
}

describe("a list read whole", () => {
  // What an older gateway answered counts for the rest of a visit, so each test is a visit of its own.
  let wholeList: typeof import("./paging").wholeList;
  beforeEach(async () => {
    vi.resetModules();
    vi.doMock("./errors", () => ({ isApiError: (error: unknown) => error instanceof ApiError }));
    ({ wholeList } = await import("./paging"));
  });

  it("asks for a thousand rows at once and goes on where more follow", async () => {
    const { asked, fetchPage } = gateways(1000);
    expect(await wholeList(fetchPage)).toEqual(rows);
    expect(asked).toEqual([{ limit: 1000 }, { limit: 1000, after: "1000" }]);
  });

  it("goes page by page once an older gateway refuses that many, and asks no other list for them in this visit", async () => {
    const older = gateways(100);
    expect(await wholeList(older.fetchPage)).toEqual(rows);
    expect(older.asked.map((page) => page.limit)).toEqual([1000, ...Array<number>(13).fill(100)]);
    const next = gateways(100);
    expect(await wholeList(next.fetchPage)).toEqual(rows);
    expect(next.asked.map((page) => page.limit)).toEqual(Array<number>(13).fill(100));
  });

  it("keeps the rows it has when the older gateway answers in the middle of the list", async () => {
    const { asked, fetchPage } = gateways(1000, 100);
    expect(await wholeList(fetchPage)).toEqual(rows);
    expect(asked.slice(0, 4)).toEqual([{ limit: 1000 }, { limit: 1000, after: "1000" }, { limit: 100, after: "1000" }, { limit: 100, after: "1100" }]);
  });

  it("passes every other failure on", async () => {
    for (const failure of [refusal("after"), refusal("limit", 500), new TypeError("Failed to fetch")]) {
      const fetchPage = vi.fn(() => Promise.reject(failure));
      await expect(wholeList(fetchPage)).rejects.toBe(failure);
      expect(fetchPage).toHaveBeenCalledTimes(1);
    }
  });
});
