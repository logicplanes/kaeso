import { describe, expect, it } from "vitest";
import { logMessage } from "./messages";

type Errors = NonNullable<Parameters<typeof logMessage>[0]>;
const errors = { knownMessage: (m: string) => (m === "Key revoked." ? "This key was revoked." : undefined) } as unknown as Errors;
const name = (id: string) => `Provider ${id}`;

describe("a request's message in the log", () => {
  it("leaves out none and the ones that only restate the status", () => {
    expect(logMessage(errors, null, "openai", name)).toBeNull();
    expect(logMessage(errors, " Bad gateway. ", "openai", name)).toBeNull();
  });
  it("shows the gateway's own words, and names the provider only for a provider's message", () => {
    expect(logMessage(undefined, "Key revoked.", "openai", name)).toEqual({ text: "Key revoked." });
    expect(logMessage(errors, "Key revoked.", "openai", name)).toEqual({ text: "This key was revoked." });
    expect(logMessage(errors, "context too long", "openai", name)).toEqual({ text: "context too long", provider: "Provider openai" });
    expect(logMessage(errors, "context too long", null, name)).toEqual({ text: "context too long" });
  });
});
