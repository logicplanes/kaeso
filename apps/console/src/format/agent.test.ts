import { describe, expect, it } from "vitest";
import { agentDates, agentLabel } from "./agent";

describe("an agent's words", () => {
  it("say when it was added and used last, or that it never was", () => {
    expect(agentDates({ created_at: "2026-10-14T09:00:00Z", last_used_at: null })).toBe("Added 14 Oct 2026 · used never");
    expect(agentDates({ created_at: "2026-10-14T09:00:00Z", last_used_at: new Date().toISOString() })).not.toContain("never");
  });

  it("name its model, else its app unless that is its name already", () => {
    expect(agentLabel({ model: "", client: "Codex", name: "Release helper" })).toBe("Codex");
    expect(agentLabel({ model: "", client: "Codex", name: "Codex" })).toBeUndefined();
  });
});
