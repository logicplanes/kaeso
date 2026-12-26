import { describe, expect, it } from "vitest";
import { countText, limitBody, limitProblem, limitSentence, newLimit, sameWindow, windowBody, type LimitDraft } from "./limit-editor";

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
    const say = (patch: Partial<LimitDraft>) => limitSentence(draft({ providers: ["openai"], ...patch }), [], () => "OpenAI", "USD");
    expect(say({ kind: "request_rate" })).toBe("Up to 10 requests a minute to OpenAI.");
    expect(say({ kind: "request_budget", period: "day" })).toBe("Up to 10 requests a day to OpenAI.");
    expect(say({ kind: "token_rate" })).toBe("Up to 10 tokens a minute for requests to OpenAI.");
  });
});

describe("limits of each agent session", () => {
  it("sends a session's limit without window fields or, for a duration, a scope", () => {
    expect(limitBody(draft({ period: "session", amount: "5", reset_day: 15 }))).toEqual({
      kind: "spend_budget",
      amount: "5",
      period: "session",
      hard: true,
      alert_thresholds: [50, 80, 100],
    });
    expect(limitBody(draft({ kind: "duration", period: "session", amount: "120", providers: ["anthropic"] }))).toMatchObject({
      kind: "duration",
      period: "session",
    });
    expect(limitBody(draft({ kind: "duration", period: "session", providers: ["anthropic"] }))).not.toHaveProperty("providers");
    expect(limitBody(draft({ kind: "tool_call_budget", period: "session", providers: ["anthropic"] }))).toMatchObject({ providers: ["anthropic"] });
  });

  it("checks tool calls and minutes as the gateway does", () => {
    expect(limitProblem(draft({ kind: "tool_call_budget", period: "session", amount: "1.5" }))).toBe("Tool calls and minutes are whole numbers.");
    expect(limitProblem(draft({ kind: "duration", period: "session", amount: "43201" }))).toBe("A session's duration is at most 43,200 minutes (30 days).");
    expect(limitProblem(draft({ kind: "duration", period: "session", amount: "43200" }))).toBeNull();
  });

  it("says what each session may do", () => {
    const say = (patch: Partial<LimitDraft>) => limitSentence(draft({ providers: ["openai"], ...patch }), [], () => "OpenAI", "USD");
    expect(say({ period: "session", amount: "5" })).toBe("Up to $5.00 in each agent session for requests to OpenAI.");
    expect(say({ kind: "tool_call_budget", period: "session", amount: "300" })).toBe("Up to 300 tool calls in each agent session to OpenAI.");
    expect(countText("duration", 1, "all")).toBe("1 minute");
    expect(sameWindow({ kind: "spend_budget", period: "session" }, draft({ period: "session" }))).toBe(true);
    expect(sameWindow({ kind: "spend_budget", period: "total" }, draft({ period: "session" }))).toBe(false);
  });
});
