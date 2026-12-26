import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import type { TimelineBucket } from "~/api/generated/types";
import { CLIENT_IDS, clientKind, clientLabel, clientName, clientUsage, toolClientLabel } from "./clients";

const bucket = (key: string | null, requests: number, cost: string | null, converted: string | null = cost, currency = "USD"): TimelineBucket => ({
  start: "2026-10-14T10:00:00Z",
  key,
  requests,
  errors: 1,
  input_tokens: 10,
  output_tokens: 5,
  cache_read_tokens: 0,
  cache_write_tokens: 0,
  reasoning_tokens: 0,
  cost,
  converted_cost: converted,
  currency,
  duration_p50_ms: 100,
  duration_p95_ms: 200,
  duration_max_ms: 300,
});

describe("client apps", () => {
  it("names every client the gateway's filter takes", () => {
    const doc = JSON.parse(readFileSync(join(__dirname, "../../../../openapi.json"), "utf8")) as {
      components: { schemas: { ClientApp: { enum: string[] } } };
    };
    expect([...CLIENT_IDS]).toEqual(doc.components.schemas.ClientApp.enum);
    expect([clientLabel(""), clientLabel("vim")]).toEqual(["No user agent", "vim"]);
  });

  it("names each client as the gateway does", () => {
    const table = readFileSync(join(__dirname, "../../../../crates/kaeso-store/src/clickhouse/clients_corpus.tsv"), "utf8").trimEnd().split("\n").slice(1);
    const named = new Map(table.map((l) => l.split("\t")).map(([, id = "", name = ""]) => [id, name]));
    named.delete("other");
    expect(Object.fromEntries([...named.keys()].map((id) => [id, clientLabel(id)]))).toEqual(Object.fromEntries(named));
    expect([...named.keys(), "other"].sort()).toEqual([...CLIENT_IDS].sort());
  });

  it("calls a client Kaeso doesn't know by the name it gives itself", () => {
    expect(clientName({ client: "other", client_name: "Studio Desktop" })).toBe("Studio Desktop");
    expect(clientName({ client: "other", client_name: null })).toBe("Other client");
    expect(clientName({ client: "codex", client_name: "Codex" })).toBe("Codex");
    expect(["claude-code", "grok-cli", "claude-ai", "other"].map(toolClientLabel)).toEqual(["Claude Code", "Grok Build", "claude-ai", "other"]);
  });

  it("draws a client that is also a source by its kind there, any other by its id", () => {
    expect(["claude-code", "grok-build", "gemini-cli", "codex"].map(clientKind)).toEqual(["claude_code", "grok", "gemini_cli", "codex"]);
  });

  it("sums the hourly timeline into a row per client", () => {
    const rows = clientUsage([bucket("codex", 2, "0.5"), bucket("codex", 3, null), bucket(null, 1, null), bucket("", 4, null)]);
    expect(rows.map((r) => [r.key, r.requests, r.errors, r.input_tokens, r.cost])).toEqual([
      ["codex", 5, 2, 20, "0.5"],
      ["", 5, 2, 20, null],
    ]);
  });

  it("sums each client's cost in the organization's currency too", () => {
    const rows = clientUsage([bucket("codex", 2, "1", "0.9", "EUR"), bucket("codex", 3, "0.5", "0.46", "EUR")]);
    expect(rows.map((r) => [r.cost, r.converted_cost, r.currency])).toEqual([["1.5", "1.36", "EUR"]]);
  });
});
