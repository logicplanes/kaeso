import { screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { LogView, ModelToken } from "~/api/generated/types";
import { signedIn } from "~/test/fixtures";
import { memberRights, projectData, projectMember, projectPath } from "~/test/fixtures/project";
import { logRow } from "~/test/fixtures/project-logs";
import { apiError, on, page, requests } from "~/test/network";
import { renderApp } from "~/test/render";

const MEMBER = "orgs/:org/projects/:project/members/:user";
const LOGS = "orgs/:org/projects/:project/logs";
const entry: ModelToken = {
  id: "key_openwebui",
  name: "open-webui",
  issuer: "https://sso.example.com",
  audience: "https://api.example.com/kaeso",
  clients: [],
  allowed_networks: [],
  enabled: true,
  last_used_at: null,
  archived_at: null,
};

function grace(logs: LogView[] | Response) {
  signedIn();
  projectData({ members: [projectMember()] });
  on("GET", MEMBER, projectMember());
  on("GET", `${MEMBER}/rights`, memberRights(["project.view", "models.view"], "usr_grace"));
  on("GET", "orgs/:org/projects/:project/identity-provider-tokens", { issuer: entry.issuer, items: [entry] });
  on("GET", LOGS, logs instanceof Response ? logs : page(logs));
}

describe("A member's identity provider requests", () => {
  it("names each request by its token entry or model and opens it in the request log", async () => {
    grace([
      logRow({ id: "req_chat", key_id: entry.id, requested_model: "gpt-5.4-mini" }),
      logRow({ id: "req_gone", key_id: "key_archived", requested_model: "claude-haiku-5-5" }),
      logRow({ id: "req_nokey", key_id: null, requested_model: "text-embedding-3-small" }),
    ]);
    const { user, router } = await renderApp(projectPath("members?member=usr_grace"));

    const sheet = within(await screen.findByRole("dialog", { name: "Grace Hopper" }));
    expect(await sheet.findByRole("heading", { name: "Recent identity provider requests" })).toBeInTheDocument();
    expect(await sheet.findByText("open-webui")).toBeInTheDocument();
    expect(sheet.getAllByText("claude-haiku-5-5")).toHaveLength(2);
    const query = requests("GET", LOGS)[0]?.query;
    expect([query?.get("user"), query?.get("identity_provider_tokens"), query?.get("limit")]).toEqual(["usr_grace", "true", "5"]);

    await user.click(sheet.getByText("open-webui"));
    await waitFor(() => expect(router.state.location.pathname).toMatch(/\/logs$/));
    expect(router.state.location.search).toMatchObject({ member: "user:usr_grace", key: entry.id, log: "req_chat" });
  });

  it("opens a request without a key by the member alone", async () => {
    grace([logRow({ id: "req_nokey", key_id: null, requested_model: "text-embedding-3-small" })]);
    const { user, router } = await renderApp(projectPath("members?member=usr_grace"));

    const sheet = within(await screen.findByRole("dialog", { name: "Grace Hopper" }));
    const [title] = await sheet.findAllByText("text-embedding-3-small");
    if (!title) throw new Error("The request has no row");
    await user.click(title);
    await waitFor(() => expect(router.state.location.pathname).toMatch(/\/logs$/));
    expect(router.state.location.search).toMatchObject({ member: "user:usr_grace", log: "req_nokey" });
    expect(router.state.location.search).not.toHaveProperty("key");
  });

  it("says when the member sent no token requests", async () => {
    grace([]);
    await renderApp(projectPath("members?member=usr_grace"));

    const sheet = within(await screen.findByRole("dialog", { name: "Grace Hopper" }));
    expect(await sheet.findByText("No token requests in the past 24 hours.")).toBeInTheDocument();
  });

  it("says when the token requests couldn't load", async () => {
    grace(apiError(500, "server_error", "The gateway hit an error."));
    await renderApp(projectPath("members?member=usr_grace"));

    const sheet = within(await screen.findByRole("dialog", { name: "Grace Hopper" }));
    expect(await sheet.findByText("The token requests couldn't load")).toBeInTheDocument();
  });
});
