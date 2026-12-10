import { describe, expect, it } from "vitest";
import type { RouteStep } from "~/api/generated/types";
import { catalogueModel, modelRoute } from "~/test/fixtures/project";
import { routeSummary } from "./route-summary";

const models = new Map([
  ["cm_sonnet", catalogueModel()],
  [
    "cm_haiku",
    catalogueModel({ id: "cm_haiku", model_id: "claude-haiku-4-5", effective: { ...catalogueModel().effective, display_name: "Claude Haiku 4.5" } }),
  ],
]);

const classify = (labels: string[], step: RouteStep = modelRoute("cm_haiku")): RouteStep => ({
  type: "classify",
  model: "cm_luna",
  branches: labels.map((label) => ({ label, description: "Fits.", step })),
  else: modelRoute("cm_sonnet"),
});

describe("routeSummary", () => {
  it("names the labels a route sorts requests by, and the models they reach", () => {
    expect(routeSummary(classify(["simple", "complex"]), models)).toBe("Labels requests simple or complex, for 2 models");
    expect(routeSummary(classify(["code", "writing", "math", "chat"]), models)).toBe("Labels requests code or 3 others, for 2 models");
    const nested: RouteStep = {
      type: "condition",
      match: "all",
      rules: [{ field: "format", op: "in", value: ["openai_chat"] }],
      then: classify(["short"], classify(["short", "long"])),
      else: modelRoute("cm_haiku"),
    };
    expect(routeSummary(nested, models)).toBe("Labels requests short or long, for 2 models");
  });
});
