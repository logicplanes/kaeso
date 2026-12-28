import { describe, expect, it } from "vitest";
import type { LimitView } from "~/api/generated/types";
import { parentConflict } from "./limit-checks";
import { scopeModels } from "./limit-scope";
import { limitBody, limitProblem, newLimit } from "./limit-editor";
import { catalogueModel } from "~/test/fixtures/project";

const limit = (p: Partial<LimitView>): LimitView =>
  ({
    id: "lim_1",
    kind: "spend_budget",
    period: "month",
    amount: "50",
    model: null,
    models: [],
    providers: [],
    hard: true,
    alert_thresholds: [],
    level: "project",
    description: "monthly spend budget of 50 USD",
    subject: { type: "project", id: "proj_1" },
    created_at: "",
    updated_at: "",
    ...p,
  }) as LimitView;

describe("parentConflict", () => {
  it("finds the limit above that a higher amount would exceed", () => {
    expect(parentConflict({ ...newLimit(), amount: "80" }, [limit({})])?.id).toBe("lim_1");
    expect(parentConflict({ ...newLimit(), amount: "40" }, [limit({})])).toBeNull();
  });
  it("compares only the same kind and period, under a parent that counts every request the draft does", () => {
    const draft = { ...newLimit(), amount: "80" };
    const catalogue = scopeModels([catalogueModel({ id: "cm_a", provider: "anthropic" }), catalogueModel({ id: "cm_b", provider: "openai" })]);
    expect(parentConflict({ ...draft, period: "day" }, [limit({})])).toBeNull();
    expect(parentConflict({ ...draft, kind: "token_budget" }, [limit({})])).toBeNull();
    expect(parentConflict({ ...draft, models: ["cm_a"] }, [limit({ models: ["cm_b"] })], catalogue)).toBeNull();
    expect(parentConflict({ ...draft, models: ["cm_a"] }, [limit({})], catalogue)?.id).toBe("lim_1");
    expect(parentConflict({ ...draft, models: ["cm_a"] }, [limit({ providers: ["anthropic"] })], catalogue)?.id, "a model under its provider").toBe("lim_1");
    expect(parentConflict({ ...draft, models: ["cm_b"] }, [limit({ providers: ["anthropic"] })], catalogue)).toBeNull();
    expect(parentConflict({ ...draft }, [limit({ providers: ["anthropic"] })], catalogue), "every request is more than one provider's").toBeNull();
    expect(parentConflict({ ...draft, providers: ["anthropic", "openai"] }, [limit({ providers: ["anthropic"] })], catalogue)).toBeNull();
    expect(
      parentConflict({ ...draft, kind: "tool_call_rate", period: "minute", providers: ["anthropic"] }, [limit({ kind: "tool_call_rate", period: "minute" })])
        ?.id,
    ).toBe("lim_1");
  });
  it("treats rates as per minute", () => {
    expect(
      parentConflict({ ...newLimit(), kind: "request_rate", period: "month", amount: "100" }, [limit({ kind: "request_rate", period: "minute", amount: "60" })])
        ?.id,
    ).toBe("lim_1");
  });
  it("finds nothing for an amount that isn't a positive number", () => {
    for (const amount of ["", "0", "-5", "lots"]) expect(parentConflict({ ...newLimit(), amount }, [limit({ amount: "1" })])).toBeNull();
  });
  it("names the lowest of several limits above", () => {
    const parents = [limit({ id: "lim_high", amount: "60" }), limit({ id: "lim_low", amount: "20" }), limit({ id: "lim_mid", amount: "40" })];
    expect(parentConflict({ ...newLimit(), amount: "80" }, parents)?.id).toBe("lim_low");
  });
});

describe("limitProblem", () => {
  it("accepts up to 10 alert thresholds, as the gateway does", () => {
    const ten = Array.from({ length: 10 }, (_, i) => String((i + 1) * 10));
    expect(limitProblem({ ...newLimit(), amount: "5", alert_thresholds: ten })).toBeNull();
    expect(limitProblem({ ...newLimit(), amount: "5", alert_thresholds: ["5", ...ten] })).toBe("Set up to 10 alert thresholds.");
  });

  it("refuses an alert threshold that is no whole percent, whatever was typed", () => {
    for (const typed of ["abc", "0", "101", "12.5", "-5", "1e1"])
      expect(limitProblem({ ...newLimit(), amount: "5", alert_thresholds: ["50", typed] }), typed).toBe("Alert thresholds are between 1 and 100 percent.");
  });

  it("accepts a spend budget of 1,000,000,000 USD and refuses a nano-dollar more", () => {
    expect(limitProblem({ ...newLimit(), amount: "1000000000" })).toBeNull();
    expect(limitProblem({ ...newLimit(), amount: "1000000000.000000000" })).toBeNull();
    expect(limitProblem({ ...newLimit(), amount: "999999999.999999999" })).toBeNull();
    for (const amount of ["1000000000.000000001", "1000000001", "1e10", "00000001000000000.5"]) {
      expect(limitProblem({ ...newLimit(), amount })).toBe("Enter an amount up to 1,000,000,000 USD.");
    }
  });

  it("leaves the cap of a budget in another currency to the gateway, which knows the day's rate", () => {
    expect(limitProblem({ ...newLimit(), amount: "1000000001" }, "EUR")).toBeNull();
    expect(limitProblem({ ...newLimit(), amount: "0" }, "EUR")).toBe("Enter an amount above zero.");
  });

  it("lets tokens and requests go beyond the spend cap", () => {
    for (const kind of ["token_budget", "request_rate", "token_rate"] as const) {
      expect(limitProblem({ ...newLimit(), kind, period: kind === "token_budget" ? "month" : "minute", amount: "1000000000000" })).toBeNull();
    }
  });

  it("ignores thresholds on a rate, which has none", () => {
    expect(limitProblem({ ...newLimit(), kind: "request_rate", period: "minute", amount: "60", alert_thresholds: ["50"] })).toBeNull();
    expect(limitBody({ ...newLimit(), kind: "request_rate", period: "minute", amount: "60", alert_thresholds: ["50"] }).alert_thresholds).toEqual([]);
  });
});
