import { describe, expect, it } from "vitest";
import { countText, limitProblem, limitSentence, newLimit, sameWindow, windowBody, type LimitDraft } from "./limit-editor";

const draft = (patch: Partial<LimitDraft>): LimitDraft => ({ ...newLimit(), amount: "10", ...patch });

describe("windows in the editor", () => {
  it("sends only the window fields that apply and differ from the defaults", () => {
    expect(windowBody(draft({ period: "month", reset_day: 15, reset_hour: 6 }))).toEqual({ reset_day: 15, reset_hour: 6 });
    expect(windowBody(draft({ period: "week", week_starts_on: "friday", reset_day: 15 }))).toEqual({ week_starts_on: "friday" });
    expect(windowBody(draft({ kind: "token_budget", period: "day", rolling: 7, reset_hour: 6, measure: "cached" }))).toEqual({
      rolling: 7,
      measure: "cached",
    });
    expect(windowBody(draft({ kind: "request_rate", period: "day", rolling: 7, reset_hour: 6, measure: "input" }))).toEqual({});
  });

  it("keeps a rolling window within its hours or days", () => {
    expect(limitProblem(draft({ period: "hour", rolling: 0 }))).toBe("A rolling window is 1 to 720 hours.");
    expect(limitProblem(draft({ period: "hour", rolling: 721 }))).toBe("A rolling window is 1 to 720 hours.");
    expect(limitProblem(draft({ period: "day", rolling: 91 }))).toBe("A rolling window is 1 to 90 days.");
    expect(limitProblem(draft({ period: "day", rolling: 1.5 }))).toBe("A rolling window is 1 to 90 days.");
    expect(limitProblem(draft({ period: "day", rolling: 90 }))).toBeNull();
  });

  it("tells limits over the same window apart by rolling length and tokens", () => {
    const tokens = draft({ kind: "token_budget", period: "day", rolling: 7, measure: "output" });
    expect(sameWindow({ kind: "token_budget", period: "day", rolling: 7, measure: "output" }, tokens)).toBe(true);
    expect(sameWindow({ kind: "token_budget", period: "day", rolling: null, measure: "output" }, tokens)).toBe(false);
    expect(sameWindow({ kind: "token_budget", period: "day", rolling: 7, measure: "input" }, tokens)).toBe(false);
    expect(sameWindow({ kind: "token_budget", period: "day" }, draft({ kind: "token_budget", period: "day" }))).toBe(true);
    // A rate's window is the minute, whatever the draft's period, and counts no measure but its tokens'.
    expect(sameWindow({ kind: "request_rate", period: "minute" }, draft({ kind: "request_rate", period: "month", measure: "input" }))).toBe(true);
    expect(sameWindow({ kind: "spend_budget", period: "week" }, draft({ period: "week", rolling: 3 }))).toBe(true);
  });

  it("counts tool calls, requests and tokens in the limit's own words", () => {
    expect(countText("tool_call_rate", 1, "all")).toBe("1 tool call");
    expect(countText("request_budget", 3, "all")).toBe("3 requests");
    expect(countText("token_rate", 2000, "input")).toBe("2,000 input tokens");
    expect(limitSentence(draft({ kind: "tool_call_rate", amount: "10" }), [], (id) => id, "USD")).toBe("Up to 10 tool calls a minute.");
  });
});
