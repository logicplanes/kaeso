import { afterEach, describe, expect, it } from "vitest";
import { setFormatLocale } from "@logicplanes/kaeso-ui/format";
import { type Locale } from "~/i18n";
import { applyLanguage } from "~/test/language";
import {
  accessLabel,
  dialectLabel,
  ERROR_KIND_IDS,
  errorKindLabel,
  inviteStateLabel,
  joinList,
  keyStateLabel,
  limitDescription,
  limitKindLabel,
  limitUnit,
  periodLabel,
  sessionMethodLabel,
  sourceLabel,
  windowLabel,
  toolCallStatus,
  toolErrorLabel,
  userStateLabel,
} from "./labels";

const speak = async (l: Locale) => {
  await applyLanguage(l);
  setFormatLocale(l);
};
afterEach(() => setFormatLocale("en"));

describe("limitDescription", () => {
  it("says a limit as the gateway does in English", () => {
    expect(limitDescription({ kind: "spend_budget", period: "month", amount: "50.00" })).toBe("monthly spend budget of 50 USD");
    expect(limitDescription({ kind: "token_budget", period: "total", amount: "1000000" })).toBe("total token budget of 1,000,000 tokens");
    expect(limitDescription({ kind: "request_rate", period: "minute", amount: "60" })).toBe("request rate of 60 requests per minute");
    expect(limitDescription({ kind: "spend_budget", period: "day", amount: "0.5" })).toBe("daily spend budget of 0.5 USD");
    expect(limitDescription({ kind: "spend_budget", period: "month", amount: "40", currency: "EUR" })).toBe("monthly spend budget of 40 EUR");
  });

  it("says windows, measures and request budgets as the gateway does", async () => {
    expect(limitDescription({ kind: "request_budget", period: "hour", amount: "500" })).toBe("hourly request budget of 500 requests");
    expect(limitDescription({ kind: "token_budget", period: "week", amount: "5000", measure: "output" })).toBe("weekly output token budget of 5,000 tokens");
    expect(limitDescription({ kind: "token_rate", period: "minute", amount: "40", measure: "cached" })).toBe("cached token rate of 40 tokens per minute");
    expect(limitDescription({ kind: "token_budget", period: "day", rolling: 7, amount: "10" })).toBe("token budget of 10 tokens over 7 days");
    expect(limitDescription({ kind: "spend_budget", period: "hour", rolling: 1, amount: "5" })).toBe("spend budget of 5 USD over 1 hour");
    expect(windowLabel({ period: "hour", rolling: 24 })).toBe("Last 24 hours");
    expect(windowLabel({ period: "week" })).toBe("Per week");
    expect(limitKindLabel("request_budget")).toBe("Request budget");
    expect(limitUnit("request_budget")).toBe("requests");
    expect(limitKindLabel("token_budget", "output")).toBe("Output token budget");
    expect(limitKindLabel("token_rate", "cached")).toBe("Cached token rate");
    expect(limitKindLabel("token_rate", "input")).toBe("Input token rate");
    expect(limitKindLabel("token_rate", "output")).toBe("Output token rate");
    expect(limitKindLabel("token_budget", "cached")).toBe("Cached token budget");
    expect(periodLabel("hour")).toBe("Per hour");
    expect(limitKindLabel("token_budget", "all")).toBe("Token budget");
    expect(limitKindLabel("spend_budget", "input")).toBe("Spend budget");
    await speak("de");
    expect(limitDescription({ kind: "token_budget", period: "day", rolling: 7, amount: "10", measure: "input" })).toBe("Input-Token-Budget von 10 über 7 Tage");
    expect(windowLabel({ period: "day", rolling: 1 })).toBe("Rollierend, 1 Tag");
    expect(limitKindLabel("token_budget", "input")).toBe("Input-Token-Budget");
    await speak("zh-CN");
    expect(limitDescription({ kind: "token_budget", period: "day", amount: "10", measure: "output" })).toBe("每日输出 Token 预算（10 个 Token）");
    expect(limitDescription({ kind: "token_budget", period: "day", rolling: 3, amount: "10" })).toBe("Token 预算（10 个 Token，最近 3 天）");
    expect(limitDescription({ kind: "request_budget", period: "week", amount: "5" })).toBe("每周请求预算（5 次请求）");
    await speak("en");
  });

  it("says a session's limits as the gateway does, in each language", async () => {
    expect(limitDescription({ kind: "spend_budget", period: "session", amount: "5" })).toBe("spend budget of 5 USD per session");
    expect(limitDescription({ kind: "token_budget", period: "session", amount: "1000" })).toBe("token budget of 1,000 tokens per session");
    expect(limitDescription({ kind: "request_budget", period: "session", amount: "300" })).toBe("request budget of 300 requests per session");
    expect(limitDescription({ kind: "tool_call_budget", period: "session", amount: "300" })).toBe("tool call budget of 300 tool calls per session");
    expect(limitDescription({ kind: "duration", period: "session", amount: "120" })).toBe("duration of 120 minutes per session");
    expect(periodLabel("session")).toBe("Per session");
    expect(limitKindLabel("tool_call_budget")).toBe("Tool call budget");
    expect(limitUnit("tool_call_budget")).toBe("tool calls");
    expect(limitKindLabel("duration")).toBe("Duration");
    expect(limitUnit("duration")).toBe("minutes");
    await speak("de");
    expect(limitDescription({ kind: "spend_budget", period: "session", amount: "5" })).toBe("Ausgabenbudget von 5 USD pro Sitzung");
    expect(limitDescription({ kind: "duration", period: "session", amount: "120" })).toBe("Zeitlimit von 120 Minuten pro Sitzung");
    expect(periodLabel("session")).toBe("Pro Sitzung");
    await speak("zh-CN");
    expect(limitDescription({ kind: "spend_budget", period: "session", amount: "5" })).toBe("每个会话的支出预算（5 USD）");
    expect(limitDescription({ kind: "token_budget", period: "session", amount: "10" })).toBe("每个会话的 Token 预算（10 个 Token）");
    expect(limitDescription({ kind: "tool_call_budget", period: "session", amount: "300" })).toBe("每个会话的工具调用预算（300 次工具调用）");
    await speak("en");
  });

  it("says every kind and period of limit", () => {
    expect(limitDescription({ kind: "token_rate", period: "minute", amount: "40000" })).toBe("token rate of 40,000 tokens per minute");
    expect(limitDescription({ kind: "token_budget", period: "day", amount: "5000" })).toBe("daily token budget of 5,000 tokens");
    expect(limitDescription({ kind: "token_budget", period: "month", amount: "5000" })).toBe("monthly token budget of 5,000 tokens");
    expect(limitDescription({ kind: "spend_budget", period: "total", amount: "0.123456789" })).toBe("total spend budget of 0.123457 USD");
    expect(limitDescription({ kind: "tool_call_rate", period: "minute", amount: "30" })).toBe("tool call rate of 30 tool calls per minute");
  });

  it("groups large amounts and keeps the period in German", async () => {
    await speak("de");
    expect(limitDescription({ kind: "token_budget", period: "month", amount: "1000000" })).toBe("Token-Budget von 1.000.000 pro Monat");
    expect(limitDescription({ kind: "spend_budget", period: "total", amount: "12.5" })).toBe("Ausgabenbudget von 12,5 USD insgesamt");
    expect(limitDescription({ kind: "request_rate", period: "minute", amount: "1200" })).toBe("Anfragerate von 1.200 Anfragen pro Minute");
    expect(limitDescription({ kind: "token_rate", period: "minute", amount: "60" })).toBe("Token-Rate von 60 pro Minute");
  });
});

describe("labels", () => {
  it("name every error kind of a request log", () => {
    expect(ERROR_KIND_IDS.map(errorKindLabel)).toEqual([
      "Invalid request",
      "Authentication",
      "Permission denied",
      "Not found",
      "Request too large",
      "Rate limited",
      "Provider overloaded",
      "Context too long",
      "Content filtered",
      "Unsupported by the target format",
      "Timeout",
      "Billing",
      "Provider error",
      "Stream interrupted",
      "Client disconnected",
      "Client stalled",
      "Gateway shutdown",
      "Session stopped",
    ]);
  });

  it("name every error kind in German", async () => {
    await speak("de");
    expect(ERROR_KIND_IDS.map(errorKindLabel)).toEqual([
      "Ungültige Anfrage",
      "Authentifizierung",
      "Zugriff verweigert",
      "Nicht gefunden",
      "Anfrage zu groß",
      "Ratenlimit erreicht",
      "Anbieter überlastet",
      "Kontext zu lang",
      "Inhalt gefiltert",
      "Vom Zielformat nicht unterstützt",
      "Zeitüberschreitung",
      "Abrechnung",
      "Anbieterfehler",
      "Stream unterbrochen",
      "Client getrennt",
      "Client liest nicht mehr",
      "Gateway heruntergefahren",
      "Sitzung gestoppt",
    ]);
  });

  it("write a value the console doesn't know yet as words", () => {
    expect(errorKindLabel("upstream_gone_away")).toBe("Upstream gone away");
    expect(accessLabel("read_only")).toBe("Read only");
    expect(accessLabel("read_only", true)).toBe("Read only and Tools");
    expect(keyStateLabel("suspended")).toBe("Suspended");
    expect(["api", "route", "batch_job"].map(sourceLabel)).toEqual(["API", "Route", "Batch job"]);
    expect(limitKindLabel("image_budget")).toBe("Image budget");
    expect(limitUnit("image_budget")).toBe("");
    expect(periodLabel("fortnight")).toBe("Fortnight");
    expect(sessionMethodLabel("passkey")).toBe("Passkey");
    expect(userStateLabel("locked")).toBe("Locked");
    expect(inviteStateLabel("bounced")).toBe("Bounced");
    expect(dialectLabel("gemini_generate")).toBe("gemini_generate");
  });

  it("keep product names as they are in every language", async () => {
    await speak("zh-CN");
    expect(["anthropic_messages", "openai_chat", "openai_responses", "openai_embeddings"].map(dialectLabel)).toEqual([
      "Anthropic Messages",
      "OpenAI Chat Completions",
      "OpenAI Responses",
      "OpenAI Embeddings",
    ]);
    expect(sessionMethodLabel("oidc")).toBe("SSO");
    expect(limitUnit("spend_budget")).toBe("USD");
    expect(limitUnit("spend_budget", "EUR")).toBe("EUR");
  });

  it("name limits, their units and periods", () => {
    expect(["request_rate", "token_rate", "token_budget", "spend_budget"].map((k) => [limitKindLabel(k), limitUnit(k)])).toEqual([
      ["Request rate", "requests / min"],
      ["Token rate", "tokens / min"],
      ["Token budget", "tokens"],
      ["Spend budget", "USD"],
    ]);
    expect(["minute", "day", "month", "total"].map(periodLabel)).toEqual(["Per minute", "Per day", "Per month", "In total"]);
  });

  it("name limits, their units and periods in German", async () => {
    await speak("de");
    expect(["request_rate", "token_rate", "token_budget", "spend_budget"].map((k) => [limitKindLabel(k), limitUnit(k)])).toEqual([
      ["Anfragerate", "Anfragen / Min."],
      ["Token-Rate", "Token / Min."],
      ["Token-Budget", "Token"],
      ["Ausgabenbudget", "USD"],
    ]);
    expect(["minute", "day", "month", "total"].map(periodLabel)).toEqual(["Pro Minute", "Pro Tag", "Pro Monat", "Insgesamt"]);
  });

  it("name key, user and invite states, access and sign-in methods", () => {
    expect(["inference", "platform", "both"].map((a) => accessLabel(a))).toEqual(["Models", "Platform API", "Models and Platform API"]);
    expect(["inference", "platform", "both"].map((a) => accessLabel(a, true))).toEqual([
      "Models and Tools",
      "Tools and Platform API",
      "Models, Tools, and Platform API",
    ]);
    expect(["active", "disabled", "expired", "archived"].map(keyStateLabel)).toEqual(["Active", "Disabled", "Expired", "Archived"]);
    expect(["active", "deactivated", "deleted"].map(userStateLabel)).toEqual(["Active", "Deactivated", "Deleted"]);
    expect(["pending", "accepted", "revoked", "expired"].map(inviteStateLabel)).toEqual(["Pending", "Accepted", "Revoked", "Expired"]);
    expect(["password", "magic_link", "oidc", "setup", "signup"].map(sessionMethodLabel)).toEqual(["Password", "Sign-in link", "SSO", "Setup", "Sign-up"]);
  });

  it("name key, user and invite states, access and sign-in methods in German", async () => {
    await speak("de");
    expect(["inference", "platform", "both"].map((a) => accessLabel(a))).toEqual(["Modelle", "Plattform-API", "Modelle und Plattform-API"]);
    expect(keyStateLabel("disabled")).toBe("Deaktiviert");
    expect(["deactivated", "deleted"].map(userStateLabel)).toEqual(["Deaktiviert", "Gelöscht"]);
    expect(["pending", "accepted"].map(inviteStateLabel)).toEqual(["Ausstehend", "Angenommen"]);
    expect(["password", "magic_link", "setup", "signup"].map(sessionMethodLabel)).toEqual(["Passwort", "Anmeldelink", "Einrichtung", "Registrierung"]);
  });

  it("join a list with the language's separator", async () => {
    expect(joinList(["Ada", "Grace", "Linus"])).toBe("Ada, Grace, Linus");
    expect(joinList([])).toBe("");
    await speak("zh-CN");
    expect(joinList(["Ada", "Grace"])).toBe("Ada、Grace");
  });
});

describe("tool call labels", () => {
  it("name every status and error type, and keep one they don't know", () => {
    expect(["ok", "error", "refused", "later"].map((s) => toolCallStatus(s))).toEqual([
      { tone: "success", label: "Called" },
      { tone: "danger", label: "Failed" },
      { tone: "warning", label: "Refused" },
      { tone: "warning", label: "later" },
    ]);
    expect(
      ["denied", "limited", "tool_off", "tool_changed", "upstream_auth", "upstream_unreachable", "upstream_error", "timeout", "too_large", "other"].map(
        toolErrorLabel,
      ),
    ).toEqual([
      "Caller may not use the tool",
      "Tool call rate reached",
      "Tool is off",
      "Tool waits for review",
      "Server sign-in failed",
      "Server unreachable",
      "Server or tool error",
      "Server too slow",
      "Answer too large",
      "other",
    ]);
  });
});
