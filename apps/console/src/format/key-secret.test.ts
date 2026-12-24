import { expect, it } from "vitest";
import { withoutSecret } from "./key-secret";

const RANDOM = "AbC123xYz789AbC123xYz789AbC123xYz789AbC123xYz789";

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
  ["another token", `token ${RANDOM}`, "AbC123xY"],
])("keeps only the start of %s", (_, text, kept) => {
  expect(withoutSecret(text)).toBe(kept);
});

it("leaves other text, and what a key shows, as it is", () => {
  for (const text of [
    "checkout web",
    "sk-kso-",
    "sk-kso-AbC123",
    "sk-kso-AbC123…x789",
    "req_01m7g2tr3hegy8qg6fav4nea97",
    "returns-production-eu-central-frankfurt-blue-193",
    "sk-learn-jobs",
  ])
    expect(withoutSecret(text)).toBe(text);
});
