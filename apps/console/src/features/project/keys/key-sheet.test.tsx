import { screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { KeyView } from "~/api/generated/types";
import { ORG, PROJECT, signedIn, whoAmI, without } from "~/test/fixtures";
import { hoverReason, notifications } from "~/test/fixtures/org";
import { apiKey, limit, projectData, projectMember, projectPath, serviceAccount } from "~/test/fixtures/project";
import { createdKey } from "~/test/fixtures/shell";
import { apiError, on, page, requests } from "~/test/network";
import { PROJECT_TOOLS, TOOL_ACCESS, projectTool } from "~/test/fixtures/mcp";
import { renderApp } from "~/test/render";

const KEY = "orgs/:org/projects/:project/keys/:key";
const sheet = (name = "checkout-web") => screen.findByRole("dialog", { name });

function keyApi(key: KeyView): void {
  let current = key;
  on("GET", KEY, () => current);
  const act = (state: KeyView["state"]) => () => (current = { ...current, state });
  on("POST", `${KEY}/disable`, act("disabled"));
  on("POST", `${KEY}/enable`, act("active"));
  on("POST", `${KEY}/archive`, act("archived"));
  on("POST", "me/keys/:key/disable", act("disabled"));
  on("POST", "me/keys/:key/enable", act("active"));
  on("POST", "me/keys/:key/archive", act("archived"));
  const rename = ({ body }: { body: { name: string } }) => (current = { ...current, name: body.name });
  on("PATCH", KEY, rename);
  on("PATCH", "me/keys/:key", rename);
}

describe("KeySheet", () => {
  it("shows who a key is for, its access, dates and id", async () => {
    signedIn();
    projectData({ keys: [apiKey()] });
    keyApi(apiKey({ last_used_at: "2026-10-15T11:00:00Z", expires_at: "2099-01-01T00:00:00Z", access: "both" }));
    await renderApp(projectPath("keys?key=key_web"));

    const dialog = await sheet();
    expect(dialog).toHaveTextContent("sk-kso-AbC123…wxyz");
    expect(dialog).toHaveTextContent("Ada Okafor (you)");
    expect(dialog).toHaveTextContent(/by Ada Okafor \(you\)/);
    expect(dialog).toHaveTextContent(/1 Jan 2099 \(expires in [\d,]+ days\)/);
    // Sentences wrap on a narrow sheet instead of ending in an ellipsis.
    expect(within(dialog).getByText(/by Ada Okafor \(you\)/)).not.toHaveClass("truncate");
    expect(within(dialog).getByText(/1 Jan 2099/)).not.toHaveClass("truncate");
    expect(dialog).toHaveTextContent("Models and Platform API");
    expect(dialog).toHaveTextContent("key_web");
    expect(within(dialog).getByText("Limits")).toBeInTheDocument();
    expect(within(dialog).getByText("Models")).toBeInTheDocument();
    expect(requests("GET", "orgs/:org/projects/:project/limits").some((r) => r.query.get("key") === "key_web")).toBe(true);
  });

  it("shows that a key may call tools, and which ones", async () => {
    signedIn();
    projectData({ keys: [apiKey()] });
    keyApi(apiKey({ tools: true }));
    on("GET", PROJECT_TOOLS, page([projectTool()]));
    on("GET", TOOL_ACCESS, { all: false, tools: ["tool_get_me"], effective: ["tool_get_me"] });
    await renderApp(projectPath("keys?key=key_web"));
    const dialog = await sheet();
    expect(dialog).toHaveTextContent("Models and Tools");
    expect(await within(dialog).findByText("x__get_me")).toBeInTheDocument();
  });

  it("shows the other key's own details when another row opens in the sheet", async () => {
    signedIn();
    const batch = apiKey({ id: "key_batch", name: "nightly-batch", access: "both" });
    projectData({ keys: [apiKey(), batch] });
    on("GET", KEY, ({ params }: { params: Record<string, string> }) => (params.key === "key_batch" ? batch : apiKey()));
    const { user } = await renderApp(projectPath("keys?key=key_web"));

    const first = await sheet();
    expect(first).toHaveTextContent("key_web");
    await user.click(screen.getByRole("gridcell", { name: /nightly-batch/ }));
    const second = await sheet("nightly-batch");
    await waitFor(() => expect(second).toHaveTextContent("key_batch"));
    expect(second).toHaveTextContent("Models and Platform API");
    expect(second).not.toHaveTextContent("key_web");
  });

  it("keeps the key it shows until all of the next one is there, and never leaves its title or a section empty in between", async () => {
    signedIn();
    const batch = apiKey({ id: "key_batch", name: "nightly-batch" });
    projectData({ keys: [apiKey(), batch] });
    let arrive = () => {};
    const limits = new Promise<void>((resolve) => (arrive = resolve));
    on("GET", KEY, ({ params }: { params: Record<string, string> }) => (params.key === "key_batch" ? batch : apiKey()));
    on("GET", "orgs/:org/projects/:project/limits", async ({ query }: { query: URLSearchParams }) => {
      if (query.get("key") === "key_batch") await limits;
      return page([]);
    });
    const { user } = await renderApp(projectPath("keys?key=key_web"));
    const dialog = await sheet();
    await within(dialog).findByText(/^No limits on this key/);

    await user.click(screen.getByRole("gridcell", { name: /nightly-batch/ }));
    await waitFor(() => expect(requests("GET", "orgs/:org/projects/:project/limits").some((r) => r.query.get("key") === "key_batch")).toBe(true));
    // An answer just behind any short deadline would make the sheet blink.
    await new Promise((resolve) => setTimeout(resolve, 400));
    expect(dialog).toHaveAccessibleName("checkout-web");
    expect(dialog).toHaveTextContent("key_web");
    expect(within(dialog).queryByRole("status")).toBeNull();
    arrive();
    const next = await sheet("nightly-batch");
    expect(next).toHaveTextContent("key_batch");
    expect(within(next).getByText(/^No limits on this key/)).toBeInTheDocument();
  });

  it("shows that a key is on its way when it takes long, instead of the one before it", async () => {
    signedIn();
    const batch = apiKey({ id: "key_batch", name: "nightly-batch" });
    projectData({ keys: [apiKey(), batch] });
    on("GET", KEY, ({ params }: { params: Record<string, string> }) => (params.key === "key_batch" ? new Promise(() => {}) : apiKey()));
    const { user } = await renderApp(projectPath("keys?key=key_web"));
    const dialog = await sheet();
    await user.click(screen.getByRole("gridcell", { name: /nightly-batch/ }));
    expect(dialog).toHaveTextContent("key_web");
    await waitFor(() => expect(dialog).toHaveAccessibleName("Key"), { timeout: 5000 });
    expect(dialog).not.toHaveTextContent("key_web");
  });

  it("names a service account's key and says when it expired", async () => {
    signedIn();
    projectData({ keys: [apiKey()], accounts: [serviceAccount()], members: [projectMember()] });
    keyApi(
      apiKey({
        name: "deploy-bot",
        principal: { kind: "service_account", id: "sa_deploy" },
        created_by: { kind: "user", id: "usr_grace" },
        expires_at: "2026-01-01T00:00:00Z",
        state: "expired",
      }),
    );
    await renderApp(projectPath("keys?key=key_web"));

    const dialog = await sheet("deploy-bot");
    expect(await within(dialog).findByText("ci-deploy")).toBeInTheDocument();
    expect(dialog).toHaveTextContent("by Grace Hopper");
    expect(dialog).toHaveTextContent("1 Jan 2026 (expired)");
    const head = (await screen.findByRole("button", { name: "Key actions" })).closest<HTMLElement>("[data-sheet-header]");
    expect(head, "beside the way out, with the key and its state under the name").toHaveTextContent(/^deploy-bot.*sk-.*Expired$/);
  });

  it("disables a key and undoes it from the toast", async () => {
    signedIn();
    projectData({ keys: [apiKey()] });
    keyApi(apiKey());
    const { user } = await renderApp(projectPath("keys?key=key_web"));

    await sheet();
    await user.click(await screen.findByRole("button", { name: "Key actions" }));
    await user.click(await screen.findByRole("menuitem", { name: "Disable" }));
    expect(await notifications().findByText("Key disabled")).toBeInTheDocument();
    expect(requests("POST", `${KEY}/disable`)).toHaveLength(1);
    await user.click(within(screen.getByRole("region", { name: "Notifications" })).getByRole("button", { name: "Undo" }));
    expect(await notifications().findByText("Key enabled")).toBeInTheDocument();
    expect(requests("POST", `${KEY}/enable`)).toHaveLength(1);
  });

  it("enables a disabled key", async () => {
    signedIn();
    projectData({ keys: [apiKey({ state: "disabled" })] });
    keyApi(apiKey({ state: "disabled" }));
    const { user } = await renderApp(projectPath("keys?key=key_web"));

    await sheet();
    await user.click(await screen.findByRole("button", { name: "Key actions" }));
    expect(screen.queryByRole("menuitem", { name: "Disable" })).not.toBeInTheDocument();
    await user.click(await screen.findByRole("menuitem", { name: "Enable" }));
    expect(await notifications().findByText("Key enabled")).toBeInTheDocument();
    expect(requests("POST", `${KEY}/enable`)).toHaveLength(1);
  });

  it("undoes enabling a key from the toast", async () => {
    signedIn();
    projectData({ keys: [apiKey({ state: "disabled" })] });
    keyApi(apiKey({ state: "disabled" }));
    const { user } = await renderApp(projectPath("keys?key=key_web"));

    await sheet();
    await user.click(await screen.findByRole("button", { name: "Key actions" }));
    await user.click(await screen.findByRole("menuitem", { name: "Enable" }));
    expect(await notifications().findByText("Key enabled")).toBeInTheDocument();
    await user.click(within(screen.getByRole("region", { name: "Notifications" })).getByRole("button", { name: "Undo" }));
    expect(await notifications().findByText("Key disabled")).toBeInTheDocument();
    expect(requests("POST", `${KEY}/disable`)).toHaveLength(1);
  });

  it("names the parties it doesn't know and still reads the key's limits", async () => {
    signedIn();
    projectData({ keys: [apiKey()] });
    keyApi(apiKey({ principal: { kind: "user", id: null }, created_by: { kind: "migration", id: null } }));
    await renderApp(projectPath("keys?key=key_web"));

    const dialog = await sheet();
    expect(dialog).toHaveTextContent("A member");
    expect(dialog).toHaveTextContent(/by migration/);
    expect(within(dialog).getByText("Limits")).toBeInTheDocument();
    await waitFor(() => expect(requests("GET", "orgs/:org/projects/:project/limits").some((r) => r.query.get("key") === "key_web")).toBe(true));
  });

  it("says the key's limits couldn't load instead of claiming it has none, and loads them again", async () => {
    signedIn();
    projectData({ keys: [apiKey()] });
    keyApi(apiKey());
    let failing = true;
    on("GET", "orgs/:org/projects/:project/limits", () =>
      failing ? apiError(503, "unavailable", "Kaeso can't reach its database right now; try again shortly.") : page([]),
    );
    const { user } = await renderApp(projectPath("keys?key=key_web"));

    const dialog = await sheet();
    const failed = await within(dialog).findByText("The limits couldn't load");
    const alert = failed.closest("[role=alert]") as HTMLElement;
    expect(alert).toHaveTextContent("Kaeso can't reach its database right now; try again shortly.");
    expect(dialog).not.toHaveTextContent("No limits on this key");
    failing = false;
    await user.click(within(alert).getByRole("button", { name: "Try again" }));
    expect(await within(dialog).findByText("No limits on this key; its owner's and the project's limits apply.")).toBeInTheDocument();
    expect(within(dialog).queryByText("The limits couldn't load")).not.toBeInTheDocument();
  });

  it("names a party of a kind it doesn't know by its id", async () => {
    signedIn();
    projectData({ keys: [apiKey()] });
    keyApi(apiKey({ created_by: { kind: "migration", id: "mig_2026" } }));
    await renderApp(projectPath("keys?key=key_web"));

    expect(await sheet()).toHaveTextContent(/by mig_2026/);
  });

  it("keeps the key's state when disabling it fails", async () => {
    signedIn();
    projectData({ keys: [apiKey()] });
    keyApi(apiKey());
    on("POST", `${KEY}/disable`, apiError(409, "conflict", "This key is in use by a deploy; try again later."));
    const { user } = await renderApp(projectPath("keys?key=key_web"));

    await sheet();
    await user.click(await screen.findByRole("button", { name: "Key actions" }));
    await user.click(await screen.findByRole("menuitem", { name: "Disable" }));
    expect((await notifications().findAllByText("This key is in use by a deploy; try again later.")).length).toBeGreaterThan(0);
    await user.click(await screen.findByRole("button", { name: "Key actions" }));
    expect(await screen.findByRole("menuitem", { name: "Disable" })).toBeInTheDocument();
    expect(screen.queryByRole("menuitem", { name: "Enable" })).not.toBeInTheDocument();
  });

  it("archives a key after confirming and closes the sheet", async () => {
    signedIn();
    projectData({ keys: [apiKey()] });
    keyApi(apiKey());
    const { user, router } = await renderApp(projectPath("keys?key=key_web"));

    await sheet();
    await user.click(await screen.findByRole("button", { name: "Key actions" }));
    await user.click(await screen.findByRole("menuitem", { name: "Archive" }));
    const confirm = await screen.findByRole("alertdialog", { name: "Archive key?" });
    expect(confirm).toHaveTextContent(
      "No use of checkout-web is recorded yet; apps that use it stop working at once. This can't be undone; its history stays.",
    );
    await user.click(within(confirm).getByRole("button", { name: "Archive key" }));
    expect(await notifications().findByText("Key archived")).toBeInTheDocument();
    expect(requests("POST", `${KEY}/archive`)).toHaveLength(1);
    await waitFor(() => expect(router.state.location.search).toEqual({}));
  });

  it("says before archiving a key whether something still uses it", async () => {
    signedIn();
    const used = apiKey({ last_used_at: new Date(Date.now() - 2 * 3_600_000).toISOString() });
    projectData({ keys: [used] });
    keyApi(used);
    const { user } = await renderApp(projectPath("keys?key=key_web"));

    await sheet();
    await user.click(await screen.findByRole("button", { name: "Key actions" }));
    await user.click(await screen.findByRole("menuitem", { name: "Archive" }));
    const confirm = await screen.findByRole("alertdialog", { name: "Archive key?" });
    expect(confirm).toHaveTextContent(/checkout-web was used 2 .*ago; apps that use it stop working at once\. This can't be undone; its history stays\./);
  });

  it.each([
    [0, /stop working at once\. This can't be undone; its history stays\.$/],
    [1, /at once\. Its limit goes with it\. This can't be undone; its history stays\.$/],
    [2, /at once\. Its 2 limits go with it\. This can't be undone; its history stays\.$/],
  ])("says how many limits of its own go with a key: %i", async (count, said) => {
    signedIn();
    const own = Array.from({ length: count }, (_, i) => limit({ id: `lim_${i}`, level: "key", subject: { type: "key", id: "key_web" } }));
    projectData({ keys: [apiKey()], limits: [...own, limit({ id: "lim_next", level: "key", subject: { type: "key", id: "key_next" } })] });
    keyApi(apiKey());
    const { user } = await renderApp(projectPath("keys?key=key_web"));

    await sheet();
    await user.click(await screen.findByRole("button", { name: "Key actions" }));
    await user.click(await screen.findByRole("menuitem", { name: "Archive" }));
    const confirm = await screen.findByRole("alertdialog", { name: "Archive key?" });
    await waitFor(() => expect(within(confirm).getByText(/history stays/)).toHaveTextContent(said));
  });

  it("says that a key's limits go with it to someone who can't see them", async () => {
    signedIn({ projectRights: without("limits.view") });
    projectData({ keys: [apiKey()] });
    keyApi(apiKey());
    const { user } = await renderApp(projectPath("keys?key=key_web"));

    await sheet();
    await user.click(await screen.findByRole("button", { name: "Key actions" }));
    await user.click(await screen.findByRole("menuitem", { name: "Archive" }));
    expect(await screen.findByRole("alertdialog", { name: "Archive key?" })).toHaveTextContent("Its limits go with it.");
    expect(requests("GET", "orgs/:org/projects/:project/limits")).toHaveLength(0);
  });

  it("renames a key, through the person's own endpoint for their own key", async () => {
    signedIn();
    projectData({ keys: [apiKey()] });
    keyApi(apiKey());
    const { user } = await renderApp(projectPath("keys?key=key_web"));

    await sheet();
    await user.click(await screen.findByRole("button", { name: "Key actions" }));
    await user.click(await screen.findByRole("menuitem", { name: "Rename" }));
    const dialog = await screen.findByRole("dialog", { name: "Rename key" });
    expect(dialog).toHaveTextContent("The secret stays the same, so apps keep working.");
    const save = within(dialog).getByRole("button", { name: "Rename" });
    await hoverReason(user, save, "Enter a new name");
    const name = within(dialog).getByRole("textbox", { name: "Name" });
    await user.clear(name);
    await hoverReason(user, save, "Give the key a name");
    await user.type(name, "  support-bot ");
    await user.click(save);
    expect(await notifications().findByText("Renamed to support-bot")).toBeInTheDocument();
    expect(requests("PATCH", KEY).map((r) => r.body)).toEqual([{ name: "support-bot" }]);
    expect(await sheet("support-bot")).toBeInTheDocument();
  });

  it("renames an own key through /me when the person may manage only their own keys", async () => {
    signedIn({ projectRights: without("keys.all.manage") });
    projectData({ keys: [apiKey()] });
    keyApi(apiKey());
    const { user } = await renderApp(projectPath("keys?key=key_web"));

    await sheet();
    await user.click(await screen.findByRole("button", { name: "Key actions" }));
    await user.click(await screen.findByRole("menuitem", { name: "Rename" }));
    const dialog = await screen.findByRole("dialog", { name: "Rename key" });
    const name = within(dialog).getByRole("textbox", { name: "Name" });
    await user.clear(name);
    await user.type(name, "mine{Enter}");
    expect(await notifications().findByText("Renamed to mine")).toBeInTheDocument();
    expect(requests("PATCH", "me/keys/:key").map((r) => r.body)).toEqual([{ name: "mine" }]);
    expect(requests("PATCH", KEY)).toHaveLength(0);
  });

  it("manages an own key through the person's own endpoints", async () => {
    signedIn({ projectRights: without("keys.all.manage") });
    projectData({ keys: [apiKey()] });
    keyApi(apiKey());
    const { user } = await renderApp(projectPath("keys?key=key_web"));

    await sheet();
    await user.click(await screen.findByRole("button", { name: "Key actions" }));
    await user.click(await screen.findByRole("menuitem", { name: "Disable" }));
    expect(await notifications().findByText("Key disabled")).toBeInTheDocument();
    expect(requests("POST", "me/keys/:key/disable")).toHaveLength(1);
    expect(requests("POST", `${KEY}/disable`)).toHaveLength(0);

    await user.click(await screen.findByRole("button", { name: "Key actions" }));
    await user.click(await screen.findByRole("menuitem", { name: "Enable" }));
    expect(await notifications().findByText("Key enabled")).toBeInTheDocument();
    expect(requests("POST", "me/keys/:key/enable")).toHaveLength(1);

    await user.click(await screen.findByRole("button", { name: "Key actions" }));
    await user.click(await screen.findByRole("menuitem", { name: "Archive" }));
    await user.click(within(await screen.findByRole("alertdialog", { name: "Archive key?" })).getByRole("button", { name: "Archive key" }));
    expect(await notifications().findByText("Key archived")).toBeInTheDocument();
    expect(requests("POST", "me/keys/:key/archive")).toHaveLength(1);
  });

  it("offers no actions on someone else's key without the right", async () => {
    signedIn({ projectRights: without("keys.all.manage", "limits.view") });
    projectData({ keys: [apiKey()], members: [projectMember()] });
    keyApi(apiKey({ principal: { kind: "user", id: "usr_grace" } }));
    await renderApp(projectPath("keys?key=key_web"));

    const dialog = await sheet();
    expect(await within(dialog).findByText("Grace Hopper")).toBeInTheDocument();
    expect(within(dialog).queryByRole("button", { name: "Key actions" })).not.toBeInTheDocument();
    expect(within(dialog).queryByText("Limits")).not.toBeInTheDocument();
    expect(requests("GET", "orgs/:org/projects/:project/keys/:key/models")).toHaveLength(0);
  });

  it("offers no actions on your own key when you can't manage it", async () => {
    signedIn({ projectRights: without("keys.all.manage", "keys.own.manage", "limits.view") });
    projectData({ keys: [apiKey()] });
    keyApi(apiKey());
    await renderApp(projectPath("keys?key=key_web"));

    const dialog = await sheet();
    expect(dialog).toHaveTextContent("sk-kso-AbC123…wxyz");
    expect(within(dialog).queryByRole("button", { name: "Key actions" })).not.toBeInTheDocument();
  });

  it("offers no actions on an archived key", async () => {
    signedIn();
    projectData({ keys: [] });
    keyApi(apiKey({ state: "archived" }));
    await renderApp(projectPath("keys?key=key_web"));

    const dialog = await sheet();
    expect(dialog).toHaveTextContent("sk-kso-AbC123…wxyz");
    expect(within(dialog).queryByRole("button", { name: "Key actions" })).not.toBeInTheDocument();
  });

  it("says when a key is gone and goes back to the keys", async () => {
    signedIn();
    projectData();
    on("GET", KEY, apiError(404, "not_found", "No such key."));
    const { user, router } = await renderApp(projectPath("keys?key=key_gone"));

    const dialog = await screen.findByRole("dialog", { name: "Key" });
    expect(await within(dialog).findByText("This key doesn't exist or was removed.")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Back to keys" }));
    await waitFor(() => expect(router.state.location.search).toEqual({}));
  });

  it("says when a key couldn't load", async () => {
    signedIn();
    projectData();
    on("GET", KEY, apiError(403, "permission_denied", "You can't see this key."));
    await renderApp(projectPath("keys?key=key_web"));

    const dialog = await screen.findByRole("dialog", { name: "Key" });
    expect(await within(dialog).findByText("Couldn't load this key.")).toBeInTheDocument();
  });

  it("opens a key from the list", async () => {
    signedIn();
    projectData({ keys: [apiKey()] });
    keyApi(apiKey());
    const { user, router } = await renderApp(projectPath("keys"));

    await user.click(await screen.findByRole("gridcell", { name: /checkout-web/ }));
    await waitFor(() => expect(router.state.location.search).toEqual({ key: "key_web" }));
    expect(await sheet()).toBeInTheDocument();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(router.state.location.search).toEqual({}));
  });

  it("rotates your key with the grace period you choose and shows the new key once", async () => {
    signedIn();
    projectData({ keys: [apiKey()] });
    keyApi(apiKey());
    on("POST", `${KEY}/rotate`, createdKey({ id: "key_next", name: "checkout-web", rotated_from: "key_web" }));
    const { user } = await renderApp(projectPath("keys?key=key_web"));

    await sheet();
    await user.click(await screen.findByRole("button", { name: "Key actions" }));
    await user.click(await screen.findByRole("menuitem", { name: "Rotate" }));
    const dialog = await screen.findByRole("dialog", { name: /Rotate key/ });
    expect(within(dialog).getByRole("combobox", { name: "The old key stops" })).toHaveTextContent("After 24 hours");
    await user.click(within(dialog).getByRole("combobox", { name: "The old key stops" }));
    await user.click(await screen.findByRole("option", { name: "After 1 hour" }));
    expect(within(dialog).getByRole("combobox", { name: "The new key expires" })).toHaveTextContent("In 90 days");
    await user.click(within(dialog).getByRole("button", { name: "Rotate key" }));

    const reveal = await screen.findByRole("dialog", { name: "Key rotated" });
    expect(within(reveal).getByText("The old key stops in 1 hour.")).toBeInTheDocument();
    expect(within(reveal).getByRole("textbox", { name: /^Key for/ })).toHaveTextContent(createdKey().secret);
    expect(requests("POST", `${KEY}/rotate`).map((r) => r.body)).toEqual([{ grace_hours: 1, expires_in_days: 90 }]);
    await user.click(within(reveal).getByRole("button", { name: "Done" }));
    await user.click(within(await screen.findByRole("alertdialog", { name: "Did you copy the key?" })).getByRole("button", { name: "Close without copying" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Key rotated" })).not.toBeInTheDocument());
  });

  it("closes the rotation without rotating, and asks before closing the new key", async () => {
    signedIn({ projectRights: without("limits.view") });
    projectData({ keys: [apiKey()] });
    keyApi(apiKey());
    on("POST", `${KEY}/rotate`, createdKey());
    const { user } = await renderApp(projectPath("keys?key=key_web"));

    await sheet();
    await user.click(await screen.findByRole("button", { name: "Key actions" }));
    await user.click(await screen.findByRole("menuitem", { name: "Rotate" }));
    await screen.findByRole("dialog", { name: /Rotate key/ });
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: /Rotate key/ })).not.toBeInTheDocument());
    expect(requests("POST", `${KEY}/rotate`)).toHaveLength(0);

    await user.click(await screen.findByRole("button", { name: "Key actions" }));
    await user.click(await screen.findByRole("menuitem", { name: "Rotate" }));
    const dialog = await screen.findByRole("dialog", { name: /Rotate key/ });
    await user.click(within(dialog).getByRole("combobox", { name: "The old key stops" }));
    await user.click(await screen.findByRole("option", { name: "Immediately" }));
    await user.click([...document.querySelectorAll("[data-backdrop]")].at(-1) as Element);
    const ask = await screen.findByRole("alertdialog", { name: "Close without saving?" });
    await user.click(within(ask).getByRole("button", { name: "Go back" }));
    await user.click(await within(dialog).findByRole("combobox", { name: "The new key expires" }));
    await user.click(await screen.findByRole("option", { name: "On a date" }));
    await hoverReason(user, within(dialog).getByRole("button", { name: "Rotate key" }), "Pick the day it expires");
    await user.click(await within(dialog).findByRole("combobox", { name: "The new key expires" }));
    await user.click(await screen.findByRole("option", { name: "Never" }));
    await user.click(within(dialog).getByRole("button", { name: "Rotate key" }));
    expect(await screen.findByRole("dialog", { name: "Key rotated" })).toBeInTheDocument();
    expect(requests("POST", `${KEY}/rotate`).map((r) => r.body)).toEqual([{ grace_hours: 0 }]);
    await user.keyboard("{Escape}");
    expect(await screen.findByRole("alertdialog", { name: "Did you copy the key?" })).toBeInTheDocument();
  });

  it("says the old key stopped when it rotates without a grace period", async () => {
    signedIn();
    projectData({ keys: [apiKey()] });
    keyApi(apiKey());
    on("POST", `${KEY}/rotate`, createdKey({ rotated_from: "key_web" }));
    const { user } = await renderApp(projectPath("keys?key=key_web"));

    await sheet();
    await user.click(await screen.findByRole("button", { name: "Key actions" }));
    await user.click(await screen.findByRole("menuitem", { name: "Rotate" }));
    const dialog = await screen.findByRole("dialog", { name: /Rotate key/ });
    await user.click(within(dialog).getByRole("combobox", { name: "The old key stops" }));
    await user.click(await screen.findByRole("option", { name: /Immediately/ }));
    await user.click(await within(dialog).findByRole("button", { name: "Rotate key" }));
    const reveal = await screen.findByRole("dialog", { name: "Key rotated" });
    expect(within(reveal).getByText("The old key has stopped working.")).toBeInTheDocument();
    expect(requests("POST", `${KEY}/rotate`).map((r) => r.body)).toEqual([{ grace_hours: 0, expires_in_days: 90 }]);
  });

  it("rotates a service account's key through the service account", async () => {
    signedIn();
    projectData({ keys: [apiKey()], accounts: [serviceAccount()] });
    keyApi(apiKey({ name: "deploy-bot", principal: { kind: "service_account", id: "sa_deploy" } }));
    on("POST", "orgs/:org/projects/:project/service-accounts/:account/keys/:key/rotate", createdKey({ name: "deploy-bot" }));
    const { user } = await renderApp(projectPath("keys?key=key_web"));

    await sheet("deploy-bot");
    await user.click(await screen.findByRole("button", { name: "Key actions" }));
    await user.click(await screen.findByRole("menuitem", { name: "Rotate" }));
    const dialog = await screen.findByRole("dialog", { name: /Rotate key/ });
    await user.click(await within(dialog).findByRole("button", { name: "Rotate key" }));
    expect(await screen.findByRole("dialog", { name: "Key rotated" })).toBeInTheDocument();
    const sent = requests("POST", "orgs/:org/projects/:project/service-accounts/:account/keys/:key/rotate");
    expect(sent.map((r) => [r.params.account, r.params.key, r.body])).toEqual([["sa_deploy", "key_web", { grace_hours: 24, expires_in_days: 90 }]]);
  });

  it("links a replaced key to its replacement and offers no second rotation", async () => {
    signedIn();
    const replacement = apiKey({ id: "key_next", redacted: "sk-kso-NeW456…abcd", rotated_from: "key_web" });
    projectData({ keys: [apiKey(), replacement] });
    on("GET", KEY, ({ params }: { params: Record<string, string> }) =>
      params.key === "key_next" ? replacement : apiKey({ replaced_by: "key_next", expires_at: "2099-01-01T00:00:00Z" }),
    );
    const { user } = await renderApp(projectPath("keys?key=key_web"));

    const dialog = await sheet();
    const link = await within(dialog).findByRole("link", { name: "sk-kso-NeW456…abcd" });
    expect(link).toHaveAttribute("href", expect.stringContaining("keys?key=key_next"));
    expect(dialog).toHaveTextContent("Replaced by");
    await user.click(within(dialog).getByRole("button", { name: "Key actions" }));
    expect(await screen.findByRole("menuitem", { name: "Disable" })).toBeInTheDocument();
    expect(screen.queryByRole("menuitem", { name: "Rotate" })).not.toBeInTheDocument();
  });

  it("shows which key a rotated key came from", async () => {
    signedIn();
    projectData({ keys: [apiKey()] });
    on("GET", KEY, ({ params }: { params: Record<string, string> }) =>
      params.key === "key_old" ? apiKey({ id: "key_old", redacted: "sk-kso-OlD789…efgh", replaced_by: "key_web" }) : apiKey({ rotated_from: "key_old" }),
    );
    await renderApp(projectPath("keys?key=key_web"));

    const dialog = await sheet();
    expect(dialog).toHaveTextContent("Rotated from");
    expect(await within(dialog).findByRole("link", { name: "sk-kso-OlD789…efgh" })).toBeInTheDocument();
  });

  it("offers no rotation without the right to create keys", async () => {
    signedIn({ projectRights: without("keys.own.create") });
    projectData({ keys: [apiKey()] });
    keyApi(apiKey());
    const { user } = await renderApp(projectPath("keys?key=key_web"));

    await sheet();
    await user.click(await screen.findByRole("button", { name: "Key actions" }));
    await screen.findByRole("menuitem", { name: "Rename" });
    expect(screen.queryByRole("menuitem", { name: /Rotate/ })).not.toBeInTheDocument();
  });

  it("asks to enable a disabled key before rotating it", async () => {
    signedIn();
    projectData({ keys: [apiKey({ state: "disabled" })] });
    keyApi(apiKey({ state: "disabled" }));
    const { user } = await renderApp(projectPath("keys?key=key_web"));

    await sheet();
    await user.click(await screen.findByRole("button", { name: "Key actions" }));
    const rotate = await screen.findByRole("menuitem", { name: /Rotate/ });
    expect(rotate).toHaveAttribute("aria-disabled", "true");
    expect(rotate).toHaveTextContent("Enable the key before you rotate it.");
    expect(screen.getByRole("menuitem", { name: "Enable" })).toBeInTheDocument();
  });

  it("doesn't offer rotating someone else's key", async () => {
    signedIn();
    projectData({ keys: [apiKey()], members: [projectMember()] });
    keyApi(apiKey({ principal: { kind: "user", id: "usr_grace" } }));
    const { user } = await renderApp(projectPath("keys?key=key_web"));

    await sheet();
    await user.click(await screen.findByRole("button", { name: "Key actions" }));
    expect(await screen.findByRole("menuitem", { name: "Disable" })).toBeInTheDocument();
    expect(screen.queryByRole("menuitem", { name: /Rotate/ })).not.toBeInTheDocument();
  });

  it.each([
    [{ kind: "system" }, "by System"],
    [{ kind: "org_platform_key", id: "opk_terraform" }, "by Platform key opk_terraform"],
    [{ kind: "org_platform_key" }, "by Platform key"],
    [{ kind: "api_key", id: "key_ci" }, "by API key key_ci"],
    [{ kind: "api_key" }, "by API key"],
    [{ kind: "user" }, "by A member"],
    [{ kind: "service_account" }, "by A service account"],
    [{ kind: "user", id: "usr_left" }, "by usr_left"],
  ] as const)("names the creator %o", async (createdBy, text) => {
    signedIn();
    projectData({ keys: [apiKey()] });
    keyApi(apiKey({ created_by: createdBy as KeyView["created_by"] }));
    await renderApp(projectPath("keys?key=key_web"));
    const dialog = await sheet();
    await waitFor(() => expect(dialog).toHaveTextContent(text));
  });

  it("opens the key's requests and its history, for someone who may read them", async () => {
    signedIn();
    projectData({ keys: [apiKey()] });
    keyApi(apiKey());
    const { user, router } = await renderApp(projectPath("keys?key=key_web"));
    const dialog = await sheet();
    expect(within(dialog).getByRole("link", { name: "History" })).toHaveAttribute("href", `/orgs/${ORG}/projects/${PROJECT}/audit-log?target=key_web`);
    await user.click(within(dialog).getByRole("link", { name: "See requests" }));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${PROJECT}/logs`));
    expect(router.state.location.search).toEqual({ key: "key_web" });
  });

  it("offers neither link without the rights, nor the requests on an install without a request log", async () => {
    signedIn({ projectRights: without("logs.metadata.view", "project.audit_log.view") });
    projectData({ keys: [apiKey()] });
    keyApi(apiKey());
    await renderApp(projectPath("keys?key=key_web"));
    const dialog = await sheet();
    expect(within(dialog).queryByRole("link", { name: "See requests" })).not.toBeInTheDocument();
    expect(within(dialog).queryByRole("link", { name: "History" })).not.toBeInTheDocument();
  });

  it("offers only the history on an install that keeps no request log", async () => {
    signedIn({ session: whoAmI({ request_logs: false }) });
    projectData({ keys: [apiKey()] });
    keyApi(apiKey());
    await renderApp(projectPath("keys?key=key_web"));
    const dialog = await sheet();
    expect(within(dialog).getByRole("link", { name: "History" })).toBeInTheDocument();
    expect(within(dialog).queryByRole("link", { name: "See requests" })).not.toBeInTheDocument();
  });
});

describe("a key's allowed networks", () => {
  const PUT = `${KEY}/allowed-networks`;

  it("saves the key's own list", async () => {
    signedIn();
    projectData();
    keyApi(apiKey());
    on("PUT", PUT, apiKey({ allowed_networks: ["2001:db8::/32"] }));
    const { user } = await renderApp(projectPath("keys?key=key_web"));
    const dialog = await sheet();
    expect(await within(dialog).findByText("No list of its own; the project's and the organization's networks apply.")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Edit allowed networks" }));
    await user.type(within(dialog).getByRole("textbox", { name: "Networks" }), "2001:db8::/32");
    await user.click(within(dialog).getByRole("button", { name: "Save" }));
    expect(await notifications().findByText("Allowed networks saved")).toBeInTheDocument();
    expect(requests("PUT", PUT).map((r) => r.body)).toEqual([{ allowed_networks: ["2001:db8::/32"] }]);
    expect(requests("GET", "me/address")).toHaveLength(0);
  });

  it("lists the key's networks, refuses more than 50 and is busy until the gateway answers", async () => {
    signedIn();
    projectData();
    keyApi(apiKey({ allowed_networks: ["203.0.113.0/24", "2001:db8::/32"] }));
    let answer = () => {};
    on("PUT", PUT, () => new Promise((resolve) => (answer = () => resolve(apiKey({ allowed_networks: ["203.0.113.0/24"] })))));
    const { user } = await renderApp(projectPath("keys?key=key_web"));
    const dialog = await sheet();
    expect(await within(dialog).findByText("203.0.113.0/24")).toBeInTheDocument();
    expect(within(dialog).getByText("2001:db8::/32")).toBeInTheDocument();

    await user.click(within(dialog).getByRole("button", { name: "Edit allowed networks" }));
    const field = within(dialog).getByRole("textbox", { name: "Networks" });
    expect(field).toHaveValue("203.0.113.0/24\n2001:db8::/32");
    await user.clear(field);
    await user.click(field);
    await user.paste(Array.from({ length: 51 }, (_, i) => `198.51.100.${i}`).join("\n"));
    expect(within(dialog).getByText("A list takes at most 50 networks.")).toBeInTheDocument();
    expect(within(dialog).getByRole("button", { name: "Save" })).toBeDisabled();

    await user.click(within(dialog).getByRole("button", { name: "Cancel" }));
    expect(within(dialog).queryByRole("textbox", { name: "Networks" })).not.toBeInTheDocument();
    expect(within(dialog).getByText("2001:db8::/32")).toBeInTheDocument();

    await user.click(within(dialog).getByRole("button", { name: "Edit allowed networks" }));
    await user.clear(within(dialog).getByRole("textbox", { name: "Networks" }));
    await user.type(within(dialog).getByRole("textbox", { name: "Networks" }), "203.0.113.0/24");
    const save = within(dialog).getByRole("button", { name: "Save" });
    await user.click(save);
    await waitFor(() => expect(save).toHaveAttribute("aria-busy", "true"));
    answer();
    expect(await notifications().findByText("Allowed networks saved")).toBeInTheDocument();
    expect(requests("PUT", PUT).map((r) => r.body)).toEqual([{ allowed_networks: ["203.0.113.0/24"] }]);
  });
});
