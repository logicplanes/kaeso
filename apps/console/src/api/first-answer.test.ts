import { describe, expect, it } from "vitest";
import { awaitingFirst } from "./first-answer";

describe("awaitingFirst", () => {
  it("waits only until a query's first answer, whether it succeeded or failed", () => {
    expect(awaitingFirst({ isPending: true, errorUpdateCount: 0 })).toBe(true);
    expect(awaitingFirst({ isPending: false, errorUpdateCount: 0 })).toBe(false);
    expect(awaitingFirst({ isPending: true, errorUpdateCount: 1 })).toBe(false);
  });
});
