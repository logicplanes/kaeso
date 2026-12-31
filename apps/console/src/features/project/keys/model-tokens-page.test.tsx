import { screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { ModelToken } from "~/api/generated/types";
import { ALL_ORG_RIGHTS, membership, signedIn, whoAmI, without } from "~/test/fixtures";
import { projectData, projectPath } from "~/test/fixtures/project";
import { apiError, on, requests } from "~/test/network";
import { renderApp } from "~/test/render";
import { openWebUiEnv } from "./model-tokens-page";

const tokens = "orgs/:org/projects/:project/identity-provider-tokens";
const issuer = "https://sso.example.com";
const audience = "https://api.example.com/kaeso";
const entry = (overrides: Partial<ModelToken> = {}): ModelToken => ({
  id: "key_zeta",
  name: "zeta-chat",
  issuer,
  audience,
  clients: [],
  allowed_networks: [],
  enabled: true,
  last_used_at: null,
  archived_at: null,
  ...overrides,
});

describe("Identity provider tokens", () => {
  it("explains how to connect an identity provider before adding entries", async () => {
    signedIn();
    projectData();
    const { user } = await renderApp(projectPath("keys"));

    await user.click(await screen.findByRole("button", { name: "Identity provider tokens" }));
    expect(await screen.findByText("Connect an OIDC identity provider first")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Add token entry" })).not.toBeInTheDocument();
    await user.click(within(screen.getByRole("main")).getByRole("link", { name: "API keys" }));
    expect(await screen.findByRole("heading", { level: 1, name: "API keys" })).toBeInTheDocument();
  });

  it("creates a disabled entry and lets an admin enable it from its sheet", async () => {
    signedIn();
    projectData();
    let rows: ModelToken[] = [];
    on("GET", tokens, () => ({ issuer, items: rows }));
    on("POST", tokens, () => {
      const created = entry({ id: "key_openwebui", name: "open-webui", clients: ["open-webui", "notebooks"], enabled: false });
      rows = [created];
      return created;
    });
    on("PATCH", `${tokens}/:token`, ({ body }: { body: Partial<ModelToken> }) => {
      const changed = { ...entry({ id: "key_openwebui", name: "open-webui" }), ...rows[0], ...body };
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
    await user.type(dialog.getByRole("textbox", { name: "Client IDs" }), "open-webui\nnotebooks, open-webui");
    await user.click(dialog.getByRole("button", { name: "Add token entry" }));
    expect(requests("POST", tokens).map((request) => request.body)).toEqual([
      { name: "open-webui", audience, clients: ["open-webui", "notebooks"], enabled: false },
    ]);
    await waitFor(() => expect(router.state.location.search).toEqual({ tokenEntry: "key_openwebui" }));

    const sheet = within(await screen.findByRole("dialog", { name: "open-webui" }));
    expect(sheet.getByText(audience)).toBeInTheDocument();
    expect(sheet.getByText("open-webui, notebooks")).toBeInTheDocument();
    expect(sheet.getByText("No list of its own; the project's and the organization's networks apply.")).toBeInTheDocument();
    await user.click(sheet.getByRole("button", { name: "Edit allowed networks" }));
    await user.type(sheet.getByRole("textbox", { name: "Networks" }), "203.0.113.7");
    await user.click(sheet.getByRole("button", { name: "Save" }));
    expect(await sheet.findByText("203.0.113.7")).toBeInTheDocument();
    expect(requests("PATCH", `${tokens}/:token`).map((request) => request.body)).toEqual([{ allowed_networks: ["203.0.113.7"] }]);
    await user.click(sheet.getByRole("button", { name: "Edit token entry" }));
    const edit = within(await screen.findByRole("dialog", { name: "Edit token entry" }));
    await user.click(edit.getByRole("switch", { name: "Accept tokens" }));
    await user.clear(edit.getByRole("textbox", { name: "Client IDs" }));
    await user.click(edit.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(requests("PATCH", `${tokens}/:token`).at(-1)?.body).toEqual({ clients: [], enabled: true }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Edit token entry" })).not.toBeInTheDocument());
    expect(await sheet.findByText("Connect Open WebUI")).toBeInTheDocument();
    await user.click(sheet.getByRole("button", { name: "Archive" }));
    const confirmation = within(await screen.findByRole("alertdialog", { name: "Archive token entry?" }));
    expect(confirmation.getByText(/stop at once/)).toHaveTextContent(/stop at once\. .*Its history stays\.$/);
    expect(requests("DELETE", `${tokens}/:token`)).toHaveLength(0);
    await user.click(confirmation.getByRole("button", { name: "Archive" }));
    expect(await screen.findByText("No token entries yet")).toBeInTheDocument();
    expect(requests("DELETE", `${tokens}/:token`)).toHaveLength(1);
  });

  it("opens entries from their rows, adds one from the c shortcut and lists entries by name", async () => {
    signedIn();
    projectData();
    let rows: ModelToken[] = [entry(), entry({ id: "key_old", name: "old-chat", archived_at: "2026-11-02T12:00:00Z" })];
    on("GET", tokens, () => ({ issuer, items: [...rows].sort((a, b) => a.name.localeCompare(b.name)) }));
    on("POST", tokens, () => {
      const created = entry({ id: "key_alpha", name: "alpha-chat" });
      rows = [...rows, created];
      return created;
    });
    const { user, router } = await renderApp(projectPath("keys?tokenEntry=all"));

    await user.click(await screen.findByText("zeta-chat"));
    const zeta = await screen.findByRole("dialog", { name: "zeta-chat" });
    expect(within(zeta).getByText("Active")).toBeInTheDocument();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(router.state.location.search).toEqual({ tokenEntry: "all" }));
    expect(screen.queryByText("old-chat")).not.toBeInTheDocument();

    await user.keyboard("c");
    const dialog = within(await screen.findByRole("dialog", { name: "Add token entry" }));
    await user.type(dialog.getByRole("textbox", { name: "Name" }), "alpha-chat{Enter}");
    expect(requests("POST", tokens)).toHaveLength(0);
    await user.type(dialog.getByRole("textbox", { name: "Audience" }), `${audience}{Enter}`);
    await waitFor(() => expect(router.state.location.search).toEqual({ tokenEntry: "key_alpha" }));
    expect(requests("POST", tokens).map((request) => request.body)).toEqual([{ name: "alpha-chat", audience, clients: [], enabled: false }]);
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "alpha-chat" })).not.toBeInTheDocument());
    const names = screen.getAllByText(/^(alpha|zeta)-chat$/).map((name) => name.textContent);
    expect(names).toEqual(["alpha-chat", "zeta-chat"]);
  });

  it("closes the add dialog without saving", async () => {
    signedIn();
    projectData();
    on("GET", tokens, () => ({ issuer, items: [entry()] }));
    const { user } = await renderApp(projectPath("keys?tokenEntry=all"));

    await user.click(await screen.findByRole("button", { name: "Add token entry" }));
    const dialog = await screen.findByRole("dialog", { name: "Add token entry" });
    await user.keyboard("{Escape}");
    await waitFor(() => expect(dialog).not.toBeInTheDocument());
    expect(requests("POST", tokens)).toHaveLength(0);
  });

  it("holds back more than 20 client IDs and shows the API's refusal of one under the list", async () => {
    signedIn();
    projectData();
    on("GET", tokens, () => ({ issuer, items: [entry()] }));
    on("POST", tokens, apiError(422, "invalid_request", "Every entry of `clients` must be a client ID of 1 to 255 visible characters.", { param: "clients" }));
    const { user } = await renderApp(projectPath("keys?tokenEntry=all"));

    await user.click(await screen.findByRole("button", { name: "Add token entry" }));
    const dialog = within(await screen.findByRole("dialog", { name: "Add token entry" }));
    await user.type(dialog.getByRole("textbox", { name: "Name" }), "many-apps");
    await user.type(dialog.getByRole("textbox", { name: "Audience" }), audience);
    const clients = dialog.getByRole("textbox", { name: "Client IDs" });
    await user.click(clients);
    await user.paste(Array.from({ length: 21 }, (_, index) => `app-${index}`).join("\n"));
    expect(dialog.getByText("A list takes at most 20 client IDs.")).toBeInTheDocument();
    expect(dialog.getByRole("button", { name: "Add token entry" })).toHaveAccessibleDescription("A list takes at most 20 client IDs.");
    expect(dialog.getByRole("button", { name: "Add token entry" })).toHaveAttribute("aria-disabled", "true");

    await user.clear(clients);
    await user.type(clients, "app with spaces");
    await user.click(dialog.getByRole("button", { name: "Add token entry" }));
    expect(await dialog.findByText("Every entry of `clients` must be a client ID of 1 to 255 visible characters.")).toBeInTheDocument();
    expect(requests("POST", tokens).map((request) => request.body)).toEqual([{ name: "many-apps", audience, clients: ["app with spaces"], enabled: false }]);
  });

  it("marks an entry of a provider the organization no longer uses as disconnected", async () => {
    signedIn();
    projectData();
    on("GET", tokens, () => ({ issuer: "https://login.example.com", items: [entry()] }));
    await renderApp(projectPath("keys?tokenEntry=key_zeta"));

    const sheet = within(await screen.findByRole("dialog", { name: "zeta-chat" }));
    expect(sheet.getByText("Provider disconnected")).toBeInTheDocument();
    expect(sheet.getByText("Add an entry for the connected provider to restore access.")).toBeInTheDocument();
    expect(sheet.queryByText("Connect Open WebUI")).not.toBeInTheDocument();
  });

  it("shows entries to someone who can't manage keys without letting them add one", async () => {
    signedIn({ projectRights: without("keys.all.manage") });
    projectData();
    on("GET", tokens, () => ({ issuer, items: [entry()] }));
    await renderApp(projectPath("keys?tokenEntry=all"));

    expect(await screen.findByText("zeta-chat")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Add token entry" })).not.toBeInTheDocument();
  });

  it("says when the token entries couldn't load", async () => {
    signedIn();
    projectData();
    on("GET", tokens, apiError(500, "server_error", "The gateway hit an error."));
    await renderApp(projectPath("keys?tokenEntry=all"));

    expect(await screen.findByText("The token entries couldn't load")).toBeInTheDocument();
  });

  it("sends someone who can't set up single sign-on to the setup guide", async () => {
    signedIn({ session: whoAmI({ memberships: [membership({ rights: ALL_ORG_RIGHTS.filter((right) => right !== "security.sso.manage") })] }) });
    projectData();
    await renderApp(projectPath("keys?tokenEntry=all"));

    expect(await screen.findByText("Connect an OIDC identity provider first")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: /Setup guide/ })).toBeInTheDocument();
    expect(screen.queryByRole("link", { name: "Open organization security" })).not.toBeInTheDocument();
  });

  it.each([
    [null, window.location.origin],
    ["https://llm.example.com", "https://llm.example.com"],
  ])("points Open WebUI at the model API's address, %s", async (api_url, address) => {
    signedIn({ session: whoAmI({ api_url }) });
    projectData();
    on("GET", tokens, () => ({ issuer, items: [entry()] }));
    await renderApp(projectPath("keys?tokenEntry=key_zeta"));
    const sheet = await screen.findByRole("dialog", { name: "zeta-chat" });
    expect(await within(sheet).findByText("Connect Open WebUI")).toBeInTheDocument();
    await waitFor(() => expect(sheet).toHaveTextContent(`OPENAI_API_BASE_URL=${address}/v1`));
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
