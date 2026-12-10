import { screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { ModelToken } from "~/api/generated/types";
import { signedIn } from "~/test/fixtures";
import { projectData, projectPath } from "~/test/fixtures/project";
import { on, requests } from "~/test/network";
import { renderApp } from "~/test/render";
import { openWebUiEnv } from "./model-tokens-page";

const tokens = "orgs/:org/projects/:project/identity-provider-tokens";
const issuer = "https://sso.example.com";
const audience = "https://api.example.com/kaeso";

describe("Identity provider tokens", () => {
  it("explains how to connect an identity provider before adding entries", async () => {
    signedIn();
    projectData();
    const { user } = await renderApp(projectPath("keys"));

    await user.click(await screen.findByRole("button", { name: "Identity provider tokens" }));
    expect(await screen.findByText("Connect an OIDC identity provider first")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Add token entry" })).not.toBeInTheDocument();
  });

  it("creates a disabled entry and lets an admin enable it from its sheet", async () => {
    signedIn();
    projectData();
    let rows: ModelToken[] = [];
    on("GET", tokens, () => ({ issuer, items: rows }));
    on("POST", tokens, () => {
      const created = { id: "key_openwebui", name: "open-webui", issuer, audience, enabled: false };
      rows = [created];
      return created;
    });
    on("PATCH", `${tokens}/:token`, () => {
      const changed = { id: "key_openwebui", name: "open-webui", issuer, audience, enabled: true };
      rows = [changed];
      return changed;
    });
    on("DELETE", `${tokens}/:token`, () => {
      rows = [];
    });
    const { user, router } = await renderApp(projectPath("keys?tokenEntry=all"));

    await user.click(await screen.findByRole("button", { name: "Add token entry" }));
    const dialog = within(await screen.findByRole("dialog", { name: "Add token entry" }));
    expect(dialog.getByRole("switch", { name: "Accept tokens" })).not.toBeChecked();
    await user.type(dialog.getByRole("textbox", { name: "Name" }), "open-webui");
    await user.type(dialog.getByRole("textbox", { name: "Audience" }), audience);
    await user.click(dialog.getByRole("button", { name: "Add token entry" }));
    expect(requests("POST", tokens).map((request) => request.body)).toEqual([{ name: "open-webui", audience, enabled: false }]);
    await waitFor(() => expect(router.state.location.search).toEqual({ tokenEntry: "key_openwebui" }));

    const sheet = within(await screen.findByRole("dialog", { name: "open-webui" }));
    expect(sheet.getByText(audience)).toBeInTheDocument();
    await user.click(sheet.getByRole("button", { name: "Edit token entry" }));
    const edit = within(await screen.findByRole("dialog", { name: "Edit token entry" }));
    await user.click(edit.getByRole("switch", { name: "Accept tokens" }));
    await user.click(edit.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(requests("PATCH", `${tokens}/:token`).map((request) => request.body)).toEqual([{ enabled: true }]));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Edit token entry" })).not.toBeInTheDocument());
    expect(await sheet.findByText("Connect Open WebUI")).toBeInTheDocument();
    await user.click(sheet.getByRole("button", { name: "Archive" }));
    const confirmation = within(await screen.findByRole("alertdialog", { name: "Archive open-webui?" }));
    expect(requests("DELETE", `${tokens}/:token`)).toHaveLength(0);
    await user.click(confirmation.getByRole("button", { name: "Archive" }));
    expect(await screen.findByText("No token entries yet")).toBeInTheDocument();
    expect(requests("DELETE", `${tokens}/:token`)).toHaveLength(1);
  });

  it("writes Open WebUI's environment for this install and project", () => {
    const env = openWebUiEnv("https://kaeso.example.com", "proj_01");
    expect(env.split("\n")).toEqual([
      "OPENAI_API_BASE_URL=https://kaeso.example.com/v1",
      "OPENAI_API_KEY=",
      'OPENAI_API_CONFIGS={"0":{"enable":true,"auth_type":"system_oauth","headers":{"x-kaeso-project":"proj_01"}}}',
      "OAUTH_SCOPES=openid email profile offline_access <kaeso-api-scope>",
      "BYPASS_MODEL_ACCESS_CONTROL=true",
    ]);
  });
});
