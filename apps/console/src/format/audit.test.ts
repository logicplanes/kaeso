import { describe, expect, it } from "vitest";
import { applyLanguage } from "~/test/language";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { AUDIT_ACTIONS, auditActionLabel, auditActionOptions, rightsChangeSummary, snapshotName, targetKindLabel } from "./audit";

const names: Record<string, string> = { "logs.export": "Export logs", "limits.manage": "Manage limits", "logs.metadata.view": "View request logs" };
const name = (id: string) => names[id] ?? id;

describe("rights change summary", () => {
  it("says what a role change added and removed, in the org and in every project", () => {
    expect(
      rightsChangeSummary(
        { name: "Support lead", rights: ["limits.manage"], project_rights: [] },
        { name: "Support lead", rights: ["logs.export"], project_rights: ["logs.metadata.view"] },
        name,
      ),
    ).toBe("Support lead: + Export logs, − Manage limits; in every project + View request logs");
  });
  it("says a member's new role", () => {
    expect(rightsChangeSummary({ role: { name: "Viewer" }, rights: ["a"] }, { role: { name: "Developer" }, rights: ["a"] }, name)).toBe("Viewer → Developer");
  });
  it("is null when no rights changed", () => {
    expect(rightsChangeSummary({ name: "x" }, { name: "x" }, name)).toBeNull();
  });

  it("names a role by its preset when it has no name, and says the change of role beside the rights", () => {
    expect(rightsChangeSummary({ preset: "viewer", rights: [] }, { preset: "developer", rights: ["logs.export"] }, name)).toBe(
      "viewer → developer: + Export logs",
    );
  });

  it("lists the rights alone when no role is named", () => {
    expect(rightsChangeSummary({ project_rights: ["logs.metadata.view"] }, { project_rights: [] }, name)).toBe("in every project − View request logs");
    expect(rightsChangeSummary(null, { rights: ["limits.manage"] }, name)).toBe("+ Manage limits");
  });

  it("names the role once a member was created or removed", () => {
    expect(rightsChangeSummary(undefined, { role: { name: "Auditor" }, rights: ["logs.export"] }, name)).toBe("Auditor: + Export logs");
    expect(rightsChangeSummary({ name: "Billing", rights: ["logs.export"] }, null, name)).toBe("Billing: − Export logs");
    expect(rightsChangeSummary(undefined, { role: { name: "Auditor" } }, name)).toBeNull();
  });

  it("ignores what isn't a list of rights", () => {
    expect(rightsChangeSummary(["rights"], "rights", name)).toBeNull();
    expect(rightsChangeSummary({ rights: "logs.export" }, { rights: [1, "logs.export", null] }, name)).toBe("+ Export logs");
  });

  it("is written in German", async () => {
    await applyLanguage("de");
    expect(
      rightsChangeSummary({ name: "Lead", rights: ["a"], project_rights: [] }, { name: "Lead", rights: ["b"], project_rights: ["c"] }, (r) => r.toUpperCase()),
    ).toBe("Lead: + B, − A; in jedem Projekt + C");
  });
});

describe("audit actions", () => {
  const gatewayActions = () => {
    const src = readFileSync(join(__dirname, "../../../../crates/kaeso-server/src/platform/audit.rs"), "utf8");
    const start = src.indexOf("pub const ACTIONS");
    return [...src.slice(start, src.indexOf("];", start)).matchAll(/"([a-z0-9_]+\.[a-z0-9_]+)"/g)].map((m) => m[1] ?? "");
  };

  it("name every action the gateway writes, and no other", () => {
    const gateway = gatewayActions();
    expect(gateway.length).toBeGreaterThan(90);
    expect(Object.values(AUDIT_ACTIONS).flat().sort()).toEqual([...gateway].sort());
    for (const action of gateway) expect(auditActionLabel(action), action).not.toBe(action);
    expect(new Set(gateway.map(auditActionLabel)).size).toBe(gateway.length);
  });

  it("name agents as targets and as a kind of action", () => {
    expect(targetKindLabel("agent")).toBe("Agent");
    expect(targetKindLabel("custom_provider")).toBe("Custom provider");
    expect(targetKindLabel("group")).toBe("Group");
    expect(targetKindLabel("shared_link")).toBe("Shared link");
    expect(targetKindLabel("webhook")).toBe("Webhook");
    expect(targetKindLabel("key_provision")).toBe("Provisioned key");
    expect(targetKindLabel("prompt")).toBe("Prompt");
    expect(targetKindLabel("dataset")).toBe("Dataset");
    expect(targetKindLabel("eval")).toBe("Eval");
    expect(targetKindLabel("source")).toBe("Source");
    expect(auditActionOptions().find((o) => o.value === "source.")?.label).toBe("Sources: every action");
    expect(["mcp_server", "tool", "portal_grant", "guardrail", "project_price"].map(targetKindLabel)).toEqual([
      "MCP server",
      "Tool",
      "Portal client",
      "Guardrail",
      "Model price",
    ]);
    expect(auditActionOptions().find((o) => o.value === "agent.")?.label).toBe("Agents: every action");
  });

  it("name the default project's changes from older gateways, but offer no filter for them", () => {
    expect(auditActionLabel("project.default")).toBe("Default project changed");
    expect(auditActionOptions().some((o) => o.value === "project.default")).toBe(false);
  });

  it("keep an action they don't know as it was written", () => {
    expect(auditActionLabel("teleport.create")).toBe("teleport.create");
  });

  it("offer every action by its name, each kind first with a choice for all its actions", () => {
    const options = auditActionOptions();
    expect(options.slice(0, 4)).toEqual([
      { value: "alias.", label: "Aliases: every action", description: "alias.*" },
      { value: "alias.create", label: "Alias created", description: "alias.create" },
      { value: "alias.update", label: "Alias changed", description: "alias.update" },
      { value: "alias.delete", label: "Alias deleted", description: "alias.delete" },
    ]);
    const kinds = [...Object.keys(AUDIT_ACTIONS), "models_dev"];
    const actions = Object.values(AUDIT_ACTIONS).flat();
    expect(options).toHaveLength(kinds.length + actions.length + 3);
    expect(options.slice(-4)).toEqual([
      { value: "models_dev.", label: "Model data before KPMR: every action", description: "models_dev.*" },
      { value: "models_dev.sync", label: "Model data synced", description: "models_dev.sync" },
      { value: "models_dev.price_change", label: "Price changed in the model data", description: "models_dev.price_change" },
      { value: "models_dev.model_delisted", label: "Model no longer in the model data", description: "models_dev.model_delisted" },
    ]);
    expect(options.filter((o) => o.value.endsWith(".")).map((o) => o.value)).toEqual(kinds.map((k) => `${k}.`));
    for (const kind of options.filter((o) => o.value.endsWith("."))) expect(kind.label, kind.value).not.toMatch(/^[a-z_]+: /);
  });

  it("are named in German and Chinese", async () => {
    await applyLanguage("de");
    expect(auditActionLabel("security.sso_delete")).toBe("Single Sign-on getrennt");
    expect(auditActionOptions()[0]?.label).toBe("Aliase: jede Aktion");
    await applyLanguage("zh-CN");
    expect(auditActionLabel("key.archive")).toBe("已归档密钥");
  });
});

describe("target names in snapshots", () => {
  it("come from the event's values, by the kind of target", () => {
    expect(snapshotName({ target_kind: "key", after: { name: "checkout-web" } })).toBe("checkout-web");
    expect(snapshotName({ target_kind: "catalogue_model", after: { provider: "deepseek", model_id: "deepseek-flash" } })).toBe("deepseek/deepseek-flash");
    expect(snapshotName({ target_kind: "invite", after: { email: "sam@example.com" } })).toBe("sam@example.com");
    expect(snapshotName({ target_kind: "limit", after: { description: "daily token budget of 20,000,000 tokens" } })).toBe(
      "daily token budget of 20,000,000 tokens",
    );
    expect(snapshotName({ target_kind: "org", after: { org: { id: "org_1", name: "Northwind Labs" } } })).toBe("Northwind Labs");
    expect(snapshotName({ target_kind: "org", before: { name: "Northwind" } })).toBe("Northwind");
    expect(snapshotName({ target_kind: "role", after: null, before: { name: "Support lead" } })).toBe("Support lead");
    expect(snapshotName({ target_kind: "catalogue_model", after: { model_id: "gpt-5" } })).toBe("gpt-5");
    expect(snapshotName({ target_kind: "user", after: { email: "grace@example.com" } })).toBe("grace@example.com");
    expect(snapshotName({ target_kind: "project", after: { email: "grace@example.com" } })).toBeNull();
    expect(snapshotName({ target_kind: "key", after: null, before: null })).toBeNull();
    expect(snapshotName({ target_kind: "prompt", after: { prompt: { name: "support-reply" }, version: null } })).toBe("support-reply");
    expect(snapshotName({ target_kind: "prompt", after: { name: "support-reply" } })).toBe("support-reply");
    expect(snapshotName({ target_kind: "project_price", after: { provider: "anthropic", model_id: "claude-haiku-5-5" } })).toBe("anthropic/claude-haiku-5-5");
    expect(snapshotName({ target_kind: "shared_link", after: { title: "Checkout assistant usage" } })).toBe("Checkout assistant usage");
    expect(snapshotName({ target_kind: "project_price", before: { provider: "anthropic", model_id: null } })).toBe("anthropic");
  });

  it("name an MCP tool by its definition, so an approved or auto-approved change doesn't read as an id", () => {
    const definition = (description: string) => ({ name: "search_runbooks", description, inputSchema: { type: "object" } });
    expect(
      snapshotName({ target_kind: "tool", before: { hash: "aa", definition: definition("v1") }, after: { hash: "bb", definition: definition("v2") } }),
    ).toBe("search_runbooks");
    // A tool approved for the first time has no approved definition before.
    expect(snapshotName({ target_kind: "tool", before: { hash: null, definition: null }, after: { hash: "bb", definition: definition("v1") } })).toBe(
      "search_runbooks",
    );
    // A rejection keeps only the hash.
    expect(snapshotName({ target_kind: "tool", after: { hash: "bb", switched_off_in: [] } })).toBeNull();
  });
});

describe("target kinds", () => {
  it("are named in English and German, and an unknown kind stays as written", async () => {
    expect([targetKindLabel("role"), targetKindLabel("update")]).toEqual(["Role", "Update"]);
    expect(auditActionLabel("models_dev.price_change")).toBe("Price changed in the model data");
    expect(auditActionLabel("models_dev.model_delisted")).toBe("Model no longer in the model data");
    expect(auditActionLabel("models_dev.sync")).toBe("Model data synced");
    const kinds = ["user", "org", "invite", "project", "service_account", "limit", "credential", "catalogue_model", "alias", "platform_key", "key"];
    expect(kinds.map(targetKindLabel)).toEqual([
      "User",
      "Organization",
      "Invitation",
      "Project",
      "Service account",
      "Limit",
      "Provider key",
      "Model",
      "Alias",
      "Platform key",
      "Key",
    ]);
    expect(targetKindLabel("teleport")).toBe("teleport");
    await applyLanguage("de");
    expect(kinds.map(targetKindLabel)).toEqual([
      "Benutzer",
      "Organisation",
      "Einladung",
      "Projekt",
      "Dienstkonto",
      "Limit",
      "Anbieter-Schlüssel",
      "Modell",
      "Alias",
      "Plattform-Schlüssel",
      "Schlüssel",
    ]);
  });
});
