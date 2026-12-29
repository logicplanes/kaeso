// The Platform API as first-load/ serves it to the built console, with something on every page it opens.
import { PROJECT, signedIn, signedOut } from "./fixtures";
import { fetchStub, on, page, resetNetwork } from "./network";
import { agents } from "./fixtures/agents";
import { instanceSettings, key as ownKey, updates } from "./fixtures/instance-account";
import { probeView, SERVERS } from "./fixtures/mcp";
import { errorGroup, logRow, logsData, playgroundModel } from "./fixtures/project-logs";
import { alias, apiKey, catalogueModel, limit, modelsApi, projectData, usageRow } from "./fixtures/project";
import { methods } from "./fixtures/public";
import { createdKey } from "./fixtures/shell";
import { overview, usedIn } from "./fixtures/overview";
import { usageSplit } from "./fixtures/split";

export { OLDER_MAC_APP, olderMacApp } from "./fixtures/older-mac-app";

const unanswered = new Set<string>();

/** The requests nothing here answered: their part of the page shows an error instead of its content. */
export const missing = (): string[] => [...unanswered];

export function serve(origin: string, signed: boolean): void {
  // The network's handlers read the page's address, and here there is no page.
  Object.assign(globalThis, { window: { location: { href: origin } } });
  resetNetwork();
  unanswered.clear();
  on("GET", "auth/methods", methods());
  on("POST", "auth/methods", methods());
  if (!signed) return signedOut();
  signedIn();
  on("GET", "instance/settings", instanceSettings());
  on("GET", "instance/settings/agents", { allowed: true, max: "configure" });
  on("GET", "instance/orgs", page([]));
  on("GET", "instance/updates", updates());
  on("GET", "me/agents/catalogue", agents);
  on("GET", "me/keys", page([ownKey({ project_id: PROJECT, expires_at: new Date(Date.now() + 86_400_000).toISOString() })]));
  on("GET", "orgs/:org/audit-log", page([]));
  on("GET", "orgs/:org/credentials", page([]));
  on("GET", "orgs/:org/custom-providers", { data: [] });
  on("GET", "orgs/:org/platform-keys", page([]));
  on("GET", "orgs/:org/groups", page([]));
  on("GET", "orgs/:org/invites", page([]));
  on("GET", "orgs/:org/limits", page([]));
  on("GET", SERVERS, page([]));
  on("POST", `${SERVERS}/probe`, probeView());
  on("GET", "orgs/:org/members", page([]));
  on("GET", "orgs/:org/usage", { data: [usageRow()] });
  on("GET", "orgs/:org/overview", overview());
  on("GET", "orgs/:org/usage/split", usageSplit([{ key: PROJECT, groups: [{ key: "openai/gpt-6.2-sol", name: "GPT-6.2 Sol" }] }]));
  on("GET", "orgs/:org/projects/:project/audit-log", page([]));
  on("GET", "orgs/:org/projects/:project/prices", page([]));
  on("GET", "orgs/:org/projects/:project/usage", { data: [usageRow()] });
  on(
    "GET",
    "orgs/:org/projects/:project/overview",
    overview({
      today: {
        projects: [],
        projects_total: 0,
        models: [
          { key: "openai/gpt-5.4-mini", name: "gpt-5.4-mini", so_far: usedIn(400, 4), hours: { requests: [400], errors: [4], tokens: [400_000], cost: ["4"] } },
        ],
        models_total: 1,
      },
    }),
  );
  on("GET", "orgs/:org/projects/:project/usage/split", usageSplit([{ key: "openai/gpt-6.2-sol", name: "GPT-6.2 Sol" }]));
  on("GET", "orgs/:org/projects/:project/usage/timeline", { data: [] });
  modelsApi();
  projectData({
    limits: [limit()],
    keys: [apiKey(), ...Array.from({ length: 60 }, (_, i) => apiKey({ id: `key_${i}`, name: `nightly-batch-${i}` }))],
    models: [catalogueModel()],
  });
  on("GET", "orgs/:org/projects/:project/aliases/al_fast", alias());
  on("GET", "orgs/:org/projects/:project/playground/models", page([playgroundModel()]));
  on("POST", "orgs/:org/projects/:project/keys", createdKey());
  logsData({ rows: [logRow()], errors: [errorGroup()] });
}

export async function answer(url: string, method: string, body: string | null): Promise<{ status: number; headers: Record<string, string>; body: string }> {
  const response = await fetchStub(url, { method, ...(body === null ? {} : { body }) });
  if (response.status === 404) unanswered.add(`${method} ${new URL(url).pathname}`);
  return { status: response.status, headers: Object.fromEntries(response.headers), body: await response.text() };
}
