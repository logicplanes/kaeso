import { describe, expect, it } from "vitest";
import { apply, load } from "~/i18n";
import type { RouteRule, RouteStep } from "~/api/generated/types";
import { fromRoute, type DraftClassify, type DraftCondition, type DraftSplit, type Problem } from "./draft";
import {
  bestNumber,
  bestValue,
  byHint,
  byLabel,
  classifySubtitle,
  classifyTitle,
  conditionSubtitle,
  conditionTitle,
  failureHint,
  failureLabel,
  featureLabel,
  fieldLabel,
  headerHint,
  kindLabel,
  moveLabel,
  orList,
  problemLabel,
  readsHint,
  readsLabel,
  ruleSummary,
  splitSubtitle,
  splitTitle,
  templateHint,
  templateLabel,
  templateLabels,
  unclassifiedLabel,
  weightLabel,
} from "./labels";

const names = {
  key: (id: string) => ({ key_web: "Web app", key_ci: "CI", key_cron: "Cron", key_bot: "Bot" })[id] ?? id,
  member: (id: string) => (id === "usr_ada" ? "Ada Okafor" : id),
  serviceAccount: (id: string) => (id === "svc_batch" ? "Nightly batch" : id),
};

const model: RouteStep = { type: "model", model: "m1", fallback: null, fall_back_on: ["unavailable"], timeout_seconds: null };

describe("best step labels", () => {
  it("write each number in its unit, with how many requests it averages", () => {
    expect(bestValue("cost", 1_200_000)).toBe("$0.0012");
    expect(bestValue("latency", 812)).toBe("812 ms");
    expect(bestValue("throughput", 42_500)).toBe("43 tokens/s");
    expect(bestValue("least_busy", 3)).toBe("3 in flight");
    expect(bestValue("latency", null)).toBe("No number yet");
    expect(bestNumber("latency", { value: 812, samples: 37 })).toBe("812 ms over 37 requests");
    expect(bestNumber("latency", { value: 812, samples: 1 })).toBe("812 ms over 1 request");
    expect(bestNumber("cost", { value: 1_200_000 })).toBe("$0.0012");
    expect(bestNumber("throughput", { value: null, samples: 0 })).toBe("No number yet");
    expect(Object.values(byLabel).map((l) => l())).toEqual(["Lowest cost", "Lowest latency", "Most tokens per second", "Least busy"]);
    expect(Object.values(byHint).every((h) => h().endsWith("."))).toBe(true);
    expect(kindLabel.best()).toBe("Best");
  });
});

describe("route labels", () => {
  it("say every rule as a sentence", () => {
    const cases: [RouteRule, string][] = [
      [{ field: "header", name: "x-plan", op: "equals", value: "paid" }, "x-plan is paid"],
      [{ field: "header", name: "x-plan", op: "not_equals", value: "paid" }, "x-plan isn't paid"],
      [{ field: "header", name: "x-plan", op: "contains", value: "pa" }, "x-plan contains pa"],
      [{ field: "header", name: "x-beta", op: "present", value: null }, "x-beta is sent"],
      [{ field: "header", name: "x-beta", op: "absent" }, "x-beta isn't sent"],
      [{ field: "header", name: " ", op: "present", value: null }, "A header is sent"],
      [{ field: "format", op: "in", value: ["anthropic_messages"] }, "Sent as Anthropic Messages"],
      [{ field: "format", op: "not_in", value: ["openai_chat", "openai_responses"] }, "Not sent as OpenAI Chat Completions or OpenAI Responses"],
      [{ field: "feature", op: "used", value: "images" }, "Uses Images"],
      [{ field: "feature", op: "not_used", value: "tools" }, "Doesn't use Tools"],
      [{ field: "input_tokens", op: "at_least", value: 100000 }, "100,000 input tokens or more"],
      [{ field: "input_tokens", op: "below", value: 2000 }, "Under 2,000 input tokens"],
      [{ field: "key", op: "in", value: ["key_web"] }, "Sent with Web app"],
      [{ field: "key", op: "not_in", value: ["key_web", "key_ci", "key_cron", "key_bot"] }, "Not sent with Web app or 3 others"],
      [{ field: "member", op: "in", value: ["usr_ada"] }, "Sent by Ada Okafor"],
      [{ field: "member", op: "not_in", value: ["usr_ada"] }, "Not sent by Ada Okafor"],
      [{ field: "service_account", op: "in", value: ["svc_batch"] }, "Sent by Nightly batch"],
      [{ field: "service_account", op: "not_in", value: ["svc_batch"] }, "Not sent by Nightly batch"],
    ];
    for (const [rule, text] of cases) expect(ruleSummary(rule, names)).toBe(text);
  });

  it("name a condition by its first rule and count the rest", () => {
    const condition = (rules: RouteRule[], match: "all" | "any") => fromRoute({ type: "condition", match, rules, then: model, else: model }) as DraftCondition;
    const header: RouteRule = { field: "header", name: "x-plan", op: "equals", value: "paid" };
    const tokens: RouteRule = { field: "input_tokens", op: "below", value: 10 };
    expect(conditionTitle(condition([header, tokens], "all"), names)).toBe("x-plan is paid");
    expect(conditionSubtitle(condition([header], "all"))).toBe("1 rule");
    expect(conditionSubtitle(condition([header, tokens], "all"))).toBe("All of 2 rules");
    expect(conditionSubtitle(condition([header, tokens], "any"))).toBe("Any of 2 rules");
    expect(conditionTitle({ ...condition([header], "all"), rules: [] }, names)).toBe("No rules yet");
  });

  it("name a split by how it draws", () => {
    const split = (by: "request" | "caller") =>
      fromRoute({
        type: "split",
        by,
        branches: [
          { weight: 50, step: model },
          { weight: 50, step: model },
        ],
      }) as DraftSplit;
    expect(splitTitle(split("caller"))).toBe("By caller");
    expect(splitTitle(split("request"))).toBe("Per request");
    expect(splitTitle({ ...split("request"), by: "header", header: " x-user-id " })).toBe("By x-user-id");
    expect(splitTitle({ ...split("request"), by: "header", header: "" })).toBe("By header");
    expect(splitSubtitle(split("request"))).toBe("2 branches");
    expect(weightLabel(80)).toBe("80%");
  });

  it("say every problem in a few words", () => {
    const problems: [Problem, string][] = [
      [{ kind: "noModel" }, "Choose a model"],
      [{ kind: "removedModel" }, "Model removed"],
      [{ kind: "weights", total: 90 }, "Weights add up to 90%"],
      [{ kind: "headerName" }, "Name the header"],
      [{ kind: "secretHeader" }, "Header carries credentials"],
      [{ kind: "headerValue" }, "Give the header's value"],
      [{ kind: "noFormats" }, "Choose a format"],
      [{ kind: "tokens" }, "Give a token count"],
      [{ kind: "noIds" }, "Choose at least one"],
      [{ kind: "timeout" }, "Timeout out of range"],
      [{ kind: "fallBackOn" }, "Choose when it falls back"],
      [{ kind: "tooMany" }, "Over 32 steps"],
      [{ kind: "tooDeep" }, "Over 12 steps deep"],
    ];
    for (const [p, text] of problems) expect(problemLabel(p)).toBe(text);
  });

  it("name kinds, failures, features and fields", () => {
    expect(Object.values(kindLabel).map((f) => f())).toEqual(["Start", "Model", "Condition", "Split", "Best", "Classify"]);
    expect(Object.values(failureLabel).every((f) => f().length > 0)).toBe(true);
    expect(Object.values(failureHint).every((f) => f().endsWith("."))).toBe(true);
    expect(Object.values(featureLabel).map((f) => f())).toEqual(["Images", "PDFs", "Tools", "Reasoning", "A JSON schema", "Streaming"]);
    expect(Object.values(fieldLabel).map((f) => f())).toEqual(["Header", "API format", "Feature", "Input tokens", "API key", "Member", "Service account"]);
  });

  it("name every template and every move", () => {
    expect(Object.values(templateLabel).map((f) => f())).toEqual([
      "One model",
      "A fallback chain",
      "By a header",
      "Long prompts elsewhere",
      "An A/B test",
      "The cheapest model",
      "The fastest model",
      "By difficulty",
      "By task",
    ]);
    expect(Object.values(templateHint).every((f) => f().endsWith("."))).toBe(true);
    expect(Object.values(moveLabel).map((f) => f())).toEqual(["Try earlier", "Try later"]);
    expect(headerHint({ kind: "headerName" })).toBe("Enter a lowercase header name, such as x-user-id.");
    expect(headerHint({ kind: "secretHeader" })).toBe("Routes can't read headers that carry credentials.");
  });
});

describe("classify labels", () => {
  const classify = (labels: string[]): DraftClassify => {
    const step = fromRoute({
      type: "classify",
      model: "cm_luna",
      branches: labels.map((label) => ({ label, description: "Fits.", step: model })),
      else: model,
    });
    if (step.type !== "classify") throw new Error("not a classify step");
    return step;
  };

  it("name a step by its labels and count them with Else", () => {
    expect(classifyTitle(classify(["simple", "complex"]))).toBe("simple or complex");
    expect(classifyTitle(classify(["code", "writing", "math", "chat"]))).toBe("code or 3 others");
    expect(classifyTitle(classify(["", " "]))).toBe("No labels yet");
    expect(classifySubtitle(classify(["simple", "complex"]))).toBe("2 labels and Else");
  });

  it("set a space between Chinese and Latin label names, and none between Chinese ones", async () => {
    apply(await load("zh-CN"));
    expect(classifyTitle(classify(["simple", "complex"]))).toBe("simple 或 complex");
    expect(classifyTitle(classify(["code", "writing", "math"]))).toBe("code、writing 或 math");
    expect(orList(["中国", "日本"])).toBe("中国或日本");
    expect(orList(["simple", ""]), "a label still without a name").toBe("simple 或");
    expect(orList(["", "simple"])).toBe("或 simple");
  });

  it("say what each step reads, why a request took Else, and what each problem needs", () => {
    expect(Object.values(readsLabel).map((f) => f())).toEqual(["The last message", "The first message", "Every message"]);
    expect(Object.values(readsHint).every((f) => f().endsWith("."))).toBe(true);
    expect(unclassifiedLabel.unsure()).toBe("The model wasn't sure enough");
    expect(unclassifiedLabel.timeout()).toBe("No label in time");
    expect(Object.values(unclassifiedLabel).every((f) => f().length > 0 && !f().endsWith("."))).toBe(true);
    const kinds: Problem["kind"][] = [
      "noDecisions",
      "question",
      "labels",
      "labelName",
      "labelTaken",
      "labelDescription",
      "minProbability",
      "classifyTimeout",
      "classifyTokens",
      "classifyAfterModel",
      "classifyMany",
      "classifyNested",
    ];
    const said = kinds.map((kind) => problemLabel({ kind } as Problem));
    expect(new Set(said).size).toBe(kinds.length);
    expect(problemLabel({ kind: "classifyAfterModel" })).toBe("Move it before every model");
    expect(Object.values(templateLabels).every((f) => f().endsWith(".") && f().length <= 300)).toBe(true);
  });
});
