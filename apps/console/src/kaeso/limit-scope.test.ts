import { describe, expect, it } from "vitest";
import { catalogueModel } from "~/test/fixtures/project";
import { limitBody, newLimit } from "./limit-editor";
import { sameScope, scopeCovers, scopeModels, scopeSentence } from "./limit-scope";

const names: Record<string, string> = { anthropic: "Anthropic", openai: "OpenAI", deepseek: "DeepSeek", google: "Google AI Studio", mistral: "Mistral" };
const providerName = (id: string) => names[id] ?? id;
const sonnet = catalogueModel();
const gpt = catalogueModel({ id: "cm_gpt", provider: "openai", model_id: "gpt-5", effective: { ...catalogueModel().effective, display_name: null } });
const catalogue = [sonnet, gpt];

describe("scopeSentence", () => {
  it("names a few entries, then counts the rest", () => {
    expect(scopeSentence({ models: [], providers: [] }, catalogue, providerName)).toBe("Counts every request.");
    expect(scopeSentence({ models: [sonnet.id], providers: ["openai"] }, catalogue, providerName)).toBe(
      "Counts requests to OpenAI and Claude Sonnet 4.5 at Anthropic.",
    );
    expect(scopeSentence({ models: [sonnet.id], providers: ["openai", "deepseek", "google", "mistral"] }, catalogue, providerName)).toBe(
      "Counts requests to OpenAI, DeepSeek, Google AI Studio, and 2 more.",
    );
  });
});

describe("scopeCovers", () => {
  it("covers a model by its provider, and never a model it can't place", () => {
    expect(scopeCovers({ models: [], providers: ["anthropic"] }, { models: [sonnet.id], providers: [] }, catalogue)).toBe(true);
    expect(scopeCovers({ models: [], providers: ["anthropic"] }, { models: ["cm_gone"], providers: [] }, catalogue)).toBe(false);
    expect(scopeCovers({ models: [], providers: [] }, { models: [sonnet.id], providers: [] }, catalogue)).toBe(true);
    expect(scopeCovers({ models: [sonnet.id], providers: [] }, { models: [], providers: [] }, catalogue)).toBe(false);
  });
});

describe("sameScope", () => {
  it("reads two scopes alike whatever their order", () => {
    expect(sameScope({ models: [sonnet.id, gpt.id], providers: ["deepseek"] }, { models: [gpt.id, sonnet.id], providers: ["deepseek"] })).toBe(true);
    expect(sameScope({ models: [sonnet.id], providers: ["deepseek"] }, { models: [gpt.id], providers: ["deepseek"] })).toBe(false);
    expect(sameScope({ models: [sonnet.id], providers: ["deepseek"] }, { models: [sonnet.id], providers: ["openai"] })).toBe(false);
    expect(sameScope({ models: [sonnet.id], providers: [] }, { models: [sonnet.id], providers: ["openai"] })).toBe(false);
  });
});

describe("scopeModels", () => {
  it("offers each model with its provider, its name only when it differs from the id, and whether it is deprecated", () => {
    expect(scopeModels([sonnet, { ...gpt, deprecated: true }])).toEqual([
      { value: sonnet.id, provider: "anthropic", model: sonnet.model_id, name: "Claude Sonnet 4.5" },
      { value: "cm_gpt", provider: "openai", model: "gpt-5", deprecated: true },
    ]);
  });
});

describe("limitBody", () => {
  it("sends the scope's providers and models only when there are some", () => {
    const body = limitBody({ ...newLimit(), amount: "200", providers: ["anthropic"], models: [gpt.id] });
    expect(body).toMatchObject({ providers: ["anthropic"], models: ["cm_gpt"] });
    expect(limitBody({ ...newLimit(), amount: "200" })).not.toHaveProperty("providers");
    expect(limitBody({ ...newLimit(), kind: "tool_call_rate", amount: "5", providers: ["anthropic"] })).not.toHaveProperty("providers");
  });
});
