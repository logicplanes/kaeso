import type { Page } from "@playwright/test";
import { expect, test, signInToProject } from "./support";

test.describe.configure({ mode: "serial" });

const orgOf = (page: Page) => /\/orgs\/([^/]+)/.exec(new URL(page.url()).pathname)?.[1] ?? "";
const row = (page: Page, text: string, grid = "Models") =>
  page
    .getByRole("grid", { name: grid, exact: true })
    .getByRole("gridcell")
    .filter({ has: page.getByText(text, { exact: true }) });
const hit = (page: Page, model: string) =>
  page
    .getByRole("grid", { name: "Models in KPMR" })
    .getByRole("row")
    .filter({ has: page.getByText(model, { exact: true }) });

async function pick(page: Page, model: string) {
  await expect(async () => {
    await hit(page, model)
      .getByRole("checkbox", { name: `Select ${model}` })
      .check({ timeout: 2000 });
  }).toPass({ timeout: 10_000 });
}

// The search is debounced: a row ticked before its answer arrives can move under the next click.
async function searchFor(page: Page, query: string) {
  const answered = page.waitForResponse((r) => r.url().includes("/models/search") && new URL(r.url()).searchParams.get("q") === query && r.ok());
  await page.getByRole("dialog").getByRole("searchbox", { name: "Search models" }).fill(query);
  await answered;
}

async function openModels(page: Page) {
  await signInToProject(page);
  await page.getByRole("navigation", { name: "Console" }).getByRole("link", { name: "Models" }).click();
  await expect(page).toHaveTitle(/^Models · /);
}

test("an empty catalogue explains itself; models are added from KPMR in a batch", async ({ page }) => {
  await openModels(page);
  await expect(page.getByText("No models yet")).toBeVisible();
  await page.getByRole("button", { name: "Add models" }).first().click();
  const dialog = page.getByRole("dialog", { name: "Add models" });
  await searchFor(page, "gpt-5.6");
  await pick(page, "gpt-5.6");
  await searchFor(page, "gpt-5.4-mini");
  await pick(page, "gpt-5.4-mini");
  await expect(dialog.getByRole("button", { name: "Add 2 models" })).toBeEnabled();
  await expect(page.getByRole("region", { name: "Selection" })).toHaveCount(0);
  await dialog.getByRole("button", { name: "Add 2 models" }).click();
  await expect(page.getByText("Added 2 models")).toBeVisible();
  await expect(row(page, "gpt-5.6")).toBeVisible();
  await expect(row(page, "gpt-5.4-mini")).toBeVisible();
});

test("every current model of a provider is added at once, and models already there can't be chosen", async ({ page }) => {
  await openModels(page);
  await page.getByRole("button", { name: "Add models" }).first().click();
  const dialog = page.getByRole("dialog");
  await searchFor(page, "gpt-5.6");
  await expect(hit(page, "gpt-5.6").getByRole("img", { name: "In catalogue" })).toBeVisible();
  await expect(hit(page, "gpt-5.6").getByRole("checkbox", { name: "Select gpt-5.6" })).toHaveAttribute("aria-disabled", "true");
  await dialog.getByRole("button", { description: "Provider" }).click();
  await page.getByRole("option", { name: /^Anthropic/ }).click();
  await expect(dialog.getByRole("button", { description: "Provider" })).toHaveText(/Anthropic/);
  await dialog.getByRole("button", { name: "Add every current Anthropic model" }).click();
  await expect(dialog.getByText(/skips ones already here/)).toBeVisible();
  await dialog.getByRole("button", { name: "Add every current Anthropic model" }).click();
  await expect(page.getByText(/^Added \d+ models?$/)).toBeVisible();
  await expect(page.getByRole("grid", { name: "Models", exact: true }).getByRole("button", { name: /^Anthropic/ })).toBeVisible();
});

test("one model's values are reviewed before adding; a changed value becomes an override, a changed price the project's price", async ({ page }) => {
  await openModels(page);
  await page.getByRole("button", { name: "Add models" }).first().click();
  const dialog = page.getByRole("dialog");
  await searchFor(page, "gpt-6-sol");
  await pick(page, "gpt-6-sol");
  await dialog.getByRole("button", { name: "Review values" }).click();
  await expect(dialog.getByRole("heading", { name: "Review gpt-6-sol" })).toBeVisible();
  await dialog.getByLabel("Display name").fill("Sol");
  await dialog.getByLabel("Input price").fill("0.25");
  await dialog.getByRole("button", { name: "Add model" }).click();
  await expect(page.getByText("Added gpt-6-sol")).toBeVisible();
  // The price is the project's, which isn't an override.
  await expect(row(page, "gpt-6-sol").getByText("Overridden 1")).toBeVisible();
});

test("models are picked from the keyboard: Space selects, a row's review button opens its values, ⌘Enter adds", async ({ page }) => {
  await openModels(page);
  await page.getByRole("button", { name: "Add models" }).first().click();
  const dialog = page.getByRole("dialog", { name: "Add models" });
  const search = dialog.getByRole("searchbox", { name: "Search models" });
  await expect(search).toBeFocused();
  await page.keyboard.type("gpt-5.5");
  const hits = dialog.getByRole("grid", { name: "Models in KPMR" }).getByRole("rowgroup").last().getByRole("row");
  // gpt-5.5 and gpt-5.5-pro first, then their dated snapshots, which have no release date of their own.
  await expect(hits).toHaveCount(4);
  await expect(dialog.getByText("Requests to these models fail until someone adds a key for OpenAI on the Providers page.")).toBeVisible();
  // A Tab pressed as the dialog's resize animation ends can drop focus to the first field.
  await expect(dialog).not.toHaveAttribute("data-resizing");
  for (const control of [
    dialog.getByRole("button", { name: "Clear search" }),
    dialog.getByRole("button", { name: "Include deprecated" }),
    dialog.getByRole("link", { name: "Open providers" }),
  ]) {
    await page.keyboard.press("Tab");
    await expect(control).toBeFocused();
  }
  await page.keyboard.press("Tab");
  await expect(hit(page, "gpt-5.5")).toBeFocused();
  await page.keyboard.press("ArrowUp");
  await expect(dialog.getByRole("checkbox", { name: "Select all rows" })).toBeFocused();
  for (const column of ["Model", "Context", "Per 1M in / out", "Released"]) {
    await page.keyboard.press("ArrowRight");
    await expect(dialog.getByRole("columnheader", { name: column }).getByRole("button")).toBeFocused();
  }
  await page.keyboard.press("ArrowDown");
  await expect(hit(page, "gpt-5.5")).toBeFocused();
  await page.keyboard.press("Space");
  await expect(dialog.getByRole("button", { name: "Add 1 model" })).toBeVisible();
  await page.keyboard.press("ArrowDown");
  await expect(hit(page, "gpt-5.5-pro")).toBeFocused();
  await page.keyboard.press("Space");
  await expect(dialog.getByRole("button", { name: "Add 2 models" })).toBeVisible();
  await page.keyboard.press("Space");
  await expect(dialog.getByRole("button", { name: "Add 1 model" })).toBeVisible();
  await page.keyboard.press("ControlOrMeta+Enter");
  await expect(page.getByText("Added 1 model")).toBeVisible();
  await expect(row(page, "gpt-5.5")).toBeVisible();

  await page.getByRole("button", { name: "Add models" }).first().click();
  await expect(search).toBeFocused();
  await page.keyboard.press("ControlOrMeta+a");
  await page.keyboard.type("gpt-5.5-pro");
  await expect(hits).toHaveCount(2);
  const review = hit(page, "gpt-5.5-pro").getByRole("button", { name: "Review gpt-5.5-pro" });
  for (let i = 0; i < 16; i++) {
    const focused = await expect(hit(page, "gpt-5.5-pro"))
      .toBeFocused({ timeout: 200 })
      .then(
        () => true,
        () => false,
      );
    if (focused) break;
    await page.keyboard.press("Tab");
  }
  await page.keyboard.press("ArrowRight");
  await expect(review).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("dialog").getByRole("heading", { name: "Review gpt-5.5-pro" })).toBeVisible();
  await page.keyboard.press("ControlOrMeta+Enter");
  await expect(page.getByText("Added gpt-5.5-pro")).toBeVisible();
  await expect(row(page, "gpt-5.5-pro")).toBeVisible();
});

test("a model KPMR doesn't list is added as a custom model with its required fields", async ({ page }) => {
  await openModels(page);
  await page.getByRole("button", { name: "Add models" }).first().click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("button", { name: "Add a custom model" }).click();
  await dialog.getByLabel("Model id").fill("acme-internal-1");
  await dialog.getByLabel("Model id").press("Enter");
  await expect(dialog.getByText("KPMR doesn't list it")).toBeVisible();
  await expect(dialog.getByRole("button", { name: "Add model" })).toBeDisabled();
  await dialog.getByRole("group", { name: "Inputs" }).getByRole("checkbox", { name: "Text" }).click();
  await dialog.getByRole("group", { name: "Outputs" }).getByRole("checkbox", { name: "Text" }).click();
  await dialog.getByLabel("Context").fill("128000");
  await dialog.getByLabel("Output limit").fill("8000");
  await dialog.getByLabel("Input price").fill("1");
  await dialog.getByLabel("Output price").fill("2");
  await dialog.getByRole("combobox", { name: "Sends as" }).click();
  await page.getByRole("option", { name: "OpenAI Chat Completions" }).click();
  await dialog.getByRole("button", { name: "Add model" }).click();
  await expect(page.getByText("Added acme-internal-1")).toBeVisible();
  await expect(row(page, "acme-internal-1").getByText("Custom")).toBeVisible();
});

test("the model sheet shows where values come from, resets an override, ends the project's price and edits overrides", async ({ page }) => {
  await openModels(page);
  await row(page, "gpt-6-sol").click();
  const named = page.getByRole("dialog", { name: "Sol" });
  await expect(named.getByText("override", { exact: true })).toHaveCount(1);
  await expect(named.getByText("project price", { exact: true })).toHaveCount(1);
  await expect(named.getByRole("button", { name: "Reset to KPMR" })).toHaveCount(1);
  await named.getByRole("button", { name: "Reset to KPMR" }).click();
  await expect(page.getByText("Display name reset to KPMR")).toBeVisible();
  const sheet = page.getByRole("dialog", { name: "GPT-6 Sol" });
  await expect(sheet.getByText("override", { exact: true })).toHaveCount(0);
  await expect(sheet.getByText("project price", { exact: true })).toHaveCount(1);

  // The project's price ends under Prices; from then on the model costs KPMR's.
  await sheet.getByRole("button", { name: "Close" }).click();
  await page.getByRole("tab", { name: "Prices" }).click();
  await row(page, "gpt-6-sol", "Prices").click();
  const price = page.getByRole("dialog", { name: "gpt-6-sol" });
  await expect(price.getByText("Prices now")).toBeVisible();
  await price.getByRole("button", { name: "Remove price" }).click();
  const remove = page.getByRole("dialog", { name: "Remove the project's price?" });
  await remove.getByRole("button", { name: "Remove price" }).click();
  await expect(page.getByText("Price removed")).toBeVisible();
  await page.getByRole("tab", { name: /Catalogue/ }).click();
  await row(page, "gpt-6-sol").click();
  await expect(page.getByRole("dialog", { name: "GPT-6 Sol" }).getByText("project price", { exact: true })).toHaveCount(0);

  await page.goto(page.url().replace(/\?.*$/, ""));
  await row(page, "gpt-5.6").click();
  const other = page.getByRole("dialog", { name: "GPT-5.6" });
  await other.getByRole("button", { name: "Edit overrides" }).click();
  await other.getByLabel("Timeout").fill("30");
  await other.getByRole("button", { name: "Save overrides" }).click();
  await expect(page.getByText("Overrides saved")).toBeVisible();
  await expect(other.getByText("30 s")).toBeVisible();
});

test("aliases: build a route with a fallback, warn about a shadowed model, rename, delete", async ({ page }) => {
  await openModels(page);
  await page.getByRole("tab", { name: /Aliases/ }).click();
  await expect(page.getByText("No aliases yet")).toBeVisible();
  await page.getByRole("button", { name: "Create alias" }).first().click();
  await expect(page.getByRole("heading", { name: "New alias" })).toBeVisible();
  await page.getByLabel("Name").fill("fast");
  const steps = page.getByRole("tree", { name: "Route of fast" });
  await steps.getByRole("treeitem", { name: /^Model.*No model yet/ }).click();
  const panel = page.getByRole("complementary", { name: "Step settings" });
  await panel.getByRole("button", { name: /^Model/ }).click();
  await page.getByRole("option", { name: /^GPT-5\.4 mini/ }).click();
  await steps.getByRole("treeitem", { name: /^Add a fallback to/ }).click();
  await page.getByRole("menuitem", { name: "Fall back to a model" }).click();
  await panel.getByRole("button", { name: /^Model/ }).click();
  await page.getByRole("option", { name: /^GPT-5\.6/ }).click();
  await page.getByRole("button", { name: "Create alias" }).click();
  await expect(page.getByText("Alias fast created")).toBeVisible();
  await expect(page.getByRole("heading", { name: "fast" })).toBeVisible();
  await page.getByRole("tab", { name: "Test" }).click();
  await expect(panel.getByRole("heading", { name: "Test a request" })).toBeVisible();
  await expect(steps.getByRole("treeitem", { name: /Try 2/ })).toBeVisible();
  await panel.getByRole("button", { name: "Send" }).click();
  await expect(panel.getByText("Steps it took")).toBeVisible();
  await expect(panel.getByRole("listitem").filter({ hasText: "GPT-5.4 mini" })).toContainText("fell back");
  await expect(panel.getByRole("listitem").filter({ hasText: "GPT-5.6" })).toBeVisible();
  await expect(panel.getByRole("button", { name: "Open in request log" })).toBeVisible();
  await panel.getByRole("radio", { name: "Preview" }).click();
  await expect(panel.getByText("Try 1; tried first")).toBeVisible();
  await expect(panel.getByText("Try 2; tried when try 1 fails")).toBeVisible();
  await page.getByRole("tab", { name: "Editor" }).click();

  await page.getByRole("button", { name: "Back to aliases" }).click();
  await expect(row(page, "fast", "Aliases")).toContainText("GPT-5.4 mini → GPT-5.6");
  await page.getByRole("button", { name: "Create alias" }).first().click();
  await page.getByLabel("Name").fill("gpt-6-sol");
  await expect(page.getByText("Apps that send `gpt-6-sol` get this alias, not the model with the same name.")).toBeVisible();
  await page.getByRole("treeitem", { name: /^Model.*No model yet/ }).click();
  await page
    .getByRole("complementary", { name: "Step settings" })
    .getByRole("button", { name: /^Model/ })
    .click();
  await page.getByRole("option", { name: /^GPT-5\.6/ }).click();
  await page.getByRole("button", { name: "Create alias" }).click();
  await expect(page.getByText("Alias gpt-6-sol created")).toBeVisible();
  await page.getByRole("button", { name: "Back to aliases" }).click();
  await expect(row(page, "gpt-6-sol", "Aliases").getByText("Shadows a model")).toBeVisible();

  await row(page, "fast", "Aliases").click();
  await page.getByRole("treeitem", { name: /^Start/ }).click();
  await page.getByLabel("Name").fill("quick");
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByText("Alias quick saved")).toBeVisible();
  await page.getByRole("tab", { name: "Audit log" }).click();
  const audit = page.getByRole("grid", { name: "Audit log" });
  await expect(audit.getByText("Alias changed")).toBeVisible();
  await audit.getByText("Alias created").click();
  await page
    .getByRole("dialog", { name: /Alias created/ })
    .getByRole("button", { name: "Restore this version" })
    .click();
  await expect(page.getByText("Version restored; save to make it live")).toBeVisible();
  await expect(page.getByRole("tab", { name: "Editor" })).toHaveAttribute("aria-selected", "true");
  await expect(page.getByLabel("Name")).toHaveValue("fast");
  await page.getByRole("button", { name: "Delete alias" }).click();
  await page.getByRole("alertdialog").getByRole("button", { name: "Delete alias" }).click();
  await expect(page.getByText("Alias quick deleted")).toBeVisible();
  await expect(row(page, "quick", "Aliases")).toHaveCount(0);
});

test("aliases: sort requests by difficulty with a decision model, see each label and find it in the request log", async ({ page }) => {
  // A project of its own: the test's requests cost money, which the limits suite would otherwise see.
  await signInToProject(page);
  const org = orgOf(page);
  const headers = { origin: new URL(page.url()).origin };
  const created = await page.request.post(`/platform/v1/orgs/${org}/projects`, { headers, data: { name: "Triage" } });
  expect(created.ok()).toBe(true);
  const project = ((await created.json()) as { id: string }).id;
  const api = `/platform/v1/orgs/${org}/projects/${project}`;
  const models = await page.request.post(`${api}/models/batch`, {
    headers,
    data: { provider: "openai", model_ids: ["gpt-5.4-mini", "gpt-5.6", "gpt-6-luna"] },
  });
  expect(models.ok()).toBe(true);
  const key = await page.request.post(`/platform/v1/orgs/${org}/credentials`, {
    headers,
    data: { provider: "openai", name: "Classify test", secret: "sk-proj-mock-2222222222222classify" },
  });
  expect(key.ok()).toBe(true);
  const credential = ((await key.json()) as { id: string }).id;

  await page.goto(`/orgs/${org}/projects/${project}/models`);
  await page.getByRole("tab", { name: /Aliases/ }).click();
  await page.getByRole("button", { name: "Create alias" }).first().click();
  await page.getByLabel("Name").fill("smart");
  await page.getByRole("combobox", { name: "Start from" }).click();
  await page.getByRole("option", { name: /^By difficulty/ }).click();
  const steps = page.getByRole("tree", { name: "Route of smart" });
  const classify = steps.getByRole("treeitem", { name: /^Classify.*simple or complex/ });
  await expect(classify).toContainText("Asks GPT-6 Luna");
  await classify.click();
  const panel = page.getByRole("complementary", { name: "Step settings" });
  await expect(panel.getByRole("button", { name: /^Decision model/ })).toContainText("GPT-6 Luna");
  await expect(panel.getByText("Label 1: ")).toBeVisible();
  await page.getByRole("button", { name: "Create alias" }).click();
  await expect(page.getByText("Alias smart created")).toBeVisible();

  await page.getByRole("tab", { name: "Test" }).click();
  await panel.getByRole("button", { name: "Send" }).click();
  await expect(panel.getByText(/^Labelled simple, 70% sure, in \d/)).toBeVisible();
  // The log writes requests in batches, so the reply can arrive before its entry does.
  await expect.poll(async () => ((await (await page.request.get(`${api}/logs?route_label=simple`)).json()) as { data: unknown[] }).data.length).toBe(1);
  await panel.getByRole("button", { name: "Open in request log" }).click();
  const sheet = page.getByRole("dialog", { name: /^200/ });
  await expect(sheet.getByText("Route label")).toBeVisible();
  await expect(sheet.getByText("openai/gpt-6-luna, 70% sure", { exact: false })).toBeVisible();
  await sheet.getByRole("link", { name: "Open the decision request" }).click();
  await expect(page.getByRole("dialog", { name: /^200/ }).getByRole("link", { name: "A route labelling another request" })).toBeVisible();
  await page.goBack();
  await page.goBack();

  await page.getByRole("tab", { name: "Test" }).click();
  await panel.getByRole("radio", { name: "Preview" }).click();
  await expect(panel.getByText("Labelled simple; takes its branch")).toBeVisible();
  await panel.getByRole("combobox", { name: "Label from simple or complex" }).click();
  await page.getByRole("option", { name: /^complex/ }).click();
  await expect(panel.getByText("Labelled complex; takes its branch")).toBeVisible();

  expect((await page.request.post(`${api}/archive`, { headers })).ok()).toBe(true);
  expect((await page.request.delete(`/platform/v1/orgs/${org}/credentials/${credential}`, { headers })).ok()).toBe(true);
});

test("a model is removed from the catalogue after saying what happens", async ({ page }) => {
  await openModels(page);
  await row(page, "acme-internal-1").click();
  const sheet = page.getByRole("dialog", { name: "acme-internal-1" });
  await sheet.getByRole("button", { name: "Model actions" }).click();
  await page.getByRole("menuitem", { name: "Remove from catalogue" }).click();
  const confirm = page.getByRole("alertdialog");
  await expect(confirm.getByText("Requests naming it are refused")).toBeVisible();
  await confirm.getByRole("button", { name: "Remove from catalogue" }).click();
  await expect(page.getByText("Model removed from the catalogue")).toBeVisible();
  await expect(row(page, "acme-internal-1")).toHaveCount(0);
});
