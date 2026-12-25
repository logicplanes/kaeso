import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { holdsKey, redactTokens, withoutSecret } from "./key-secret";

const RANDOM = "AbC123xYz789AbC123xYz789AbC123xYz789AbC123xYz789";
const HEX = "0123456789abcdef";
const IDS = [
  "req_01m7g2tr3hegy8qg6fav4nea97",
  "call_01m7g2tr3hegy8qg6fav4nea97",
  "proj_01m7g2tr3hegy8qg6fav4nea97",
  "srvtoolu_01AbCdEfGhIjKlMnOpQrStUv",
  `resp_${HEX}${HEX}${HEX}`,
  `req_${HEX}${HEX}`,
  "1e3d4dbc-772c-4507-95de-ecd7100b7c3f",
];

describe("redactTokens", () => {
  // Tests run from the console's folder; the gateway's own test reads the same file.
  const examples = JSON.parse(readFileSync(resolve(process.cwd(), "../../crates/kaeso-core/tests/redaction.json"), "utf8")) as {
    text: string;
    redacted?: string;
  }[];

  it.each(examples)("cuts only a secret's own characters, as the gateway does: $text", ({ text, redacted }) => {
    expect(redactTokens(text)).toBe(redacted ?? text);
  });
});

describe("holdsKey", () => {
  it.each([
    `sk-kso-${RANDOM}`,
    `Bearer sk-kso-org-${RANDOM}`,
    `KAESO_API_KEY=sk-kso-${RANDOM}`,
    `"sk-ant-api03-${RANDOM}"`,
    `kso_at_${RANDOM}`,
    `hf_${RANDOM}.`,
  ])("knows %s", (text) => {
    expect(holdsKey(text)).toBe(true);
  });

  it.each([...IDS, HEX + HEX, "org-AbCdEf0123456789", "chatcmpl-AbC123xYz789", ""])("takes %s for an id", (text) => {
    expect(holdsKey(text)).toBe(false);
  });
});

describe("withoutSecret", () => {
  it.each([
    ["alone", `sk-kso-${RANDOM}`, "sk-kso-AbC123"],
    ["after a space", ` sk-kso-${RANDOM}`, "sk-kso-AbC123"],
    ["in quotes", `"sk-kso-${RANDOM}"`, "sk-kso-AbC123"],
    ["in a header", `Authorization: Bearer sk-kso-${RANDOM}`, "sk-kso-AbC123"],
    ["as a variable", `KAESO_API_KEY=sk-kso-${RANDOM}`, "sk-kso-AbC123"],
    ["of an organization", `Bearer sk-kso-org-${RANDOM}`, "sk-kso-org-AbC123"],
    ["of a source", `sk-kso-src-${RANDOM}`, "sk-kso-src-AbC123"],
    ["for SCIM", `sk-kso-scim-${RANDOM}`, "sk-kso-scim-AbC123"],
    ["cut short", `sk-kso-${RANDOM.slice(0, 7)}`, "sk-kso-AbC123"],
    ["twice", `sk-kso-${RANDOM} sk-kso-org-${RANDOM}`, "sk-kso-AbC123"],
  ])("keeps only the start of a key %s", (_, text, kept) => {
    expect(withoutSecret(text)).toBe(kept);
  });

  it.each([
    ["a provider's key", `sk-ant-api03-${RANDOM}`, "sk-ant-a"],
    ["an agent's token", `Bearer kso_rt_${RANDOM}`, "kso_rt_A"],
    ["a bearer token", "Bearer abcd-1234-efgh-5678", "abcd-123"],
    ["another key", `gsk_${RANDOM}`, "gsk_AbC1"],
    ["any long run", `token ${HEX}${HEX}`, "01234567"],
  ])("keeps only the start of %s", (_, text, kept) => {
    expect(withoutSecret(text)).toBe(kept);
  });

  it("leaves names, ids, paths, and what a key shows as they are", () => {
    for (const text of [
      ...IDS,
      ...["checkout web", "sk-kso-", "sk-kso-AbC123", "sk-kso-AbC123…x789", "sk-learn-jobs", "key-production-eu-central-1"],
      ...["returns-production-eu-central-frankfurt-blue-193", "returns_production_eu_central_frankfurt_blue_193"],
      "projects/shop/locations/europe/publishers/google/models/gemini",
    ])
      expect(withoutSecret(text)).toBe(text);
  });
});
