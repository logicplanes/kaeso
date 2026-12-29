import { act, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { ORG, PROJECT, exchangeRates, signedIn, withRights } from "~/test/fixtures";
import { credential, fill, hoverReason, notifications } from "~/test/fixtures/org";
import { catalogueModel, modelsApi, preview, projectData, projectPath, searchHit } from "~/test/fixtures/project";
import { apiError, on, requests } from "~/test/network";
import { renderApp } from "~/test/render";
import { remember } from "~/shell/session-memory";
import { queryClient } from "~/query";

const hits = () => [
  searchHit(),
  searchHit({ model_id: "gpt-5-mini", name: "GPT-5 mini", family: "gpt-mini", release_date: null }),
  searchHit({ model_id: "gpt-4o", name: "gpt-4o", family: null, catalogue_model_id: "cm_4o" }),
  searchHit({ model_id: "gpt-3.5-turbo", name: "GPT-3.5 Turbo", deprecated: true }),
  searchHit({ provider: "anthropic", model_id: "claude-opus-4-1", name: "Claude Opus 4.1", family: "claude-opus" }),
];

function setUp(previews = [preview()]) {
  signedIn();
  projectData();
  modelsApi({ models: [catalogueModel()], hits: hits(), previews });
}

const open = async () => {
  const view = await renderApp(projectPath("models?add=true"));
  const dialog = await screen.findByRole("dialog", { name: /Add models/ });
  return { ...view, dialog };
};

/** The dialog, once it shows the step with this heading. */
const findStep = async (name: RegExp) => (await screen.findByRole("region", { name })).closest("[role=dialog]") as HTMLElement;

async function pickProvider(user: Awaited<ReturnType<typeof open>>["user"], dialog: HTMLElement, name: string) {
  await user.click(within(dialog).getByRole("button", { description: "Provider" }));
  expect((await screen.findAllByRole("option"))[0]).toHaveAttribute("aria-posinset", "1");
  await user.keyboard(name);
  await user.click(await screen.findByRole("option", { name: new RegExp(`^${name}`) }));
}

const BATCH = "orgs/:org/projects/:project/models/batch";
const PLAYGROUND_MODELS = ["orgs", ORG, "projects", PROJECT, "playground", "models"];
const MODELS = "orgs/:org/projects/:project/models";
const SEARCH = "orgs/:org/projects/:project/models/search";
const searches = () => requests("GET", SEARCH).map((r) => Object.fromEntries(r.query));

const rowOf = (dialog: HTMLElement, model: string) =>
  within(dialog)
    .getByRole("checkbox", { name: `Select ${model}` })
    .closest("[role=row]") as HTMLElement;

describe("AddModelsDialog", () => {
  it("adds the chosen models from KPMR and says which were already there", async () => {
    setUp();
    on("POST", BATCH, { added: [catalogueModel({ id: "cm_gpt5", model_id: "gpt-5" })], skipped: ["gpt-5-mini"] });
    queryClient.setQueryData(PLAYGROUND_MODELS, []);
    const { user, dialog } = await open();

    expect(await within(dialog).findByText("gpt-5-mini")).toBeInTheDocument();
    expect(searches()).toContainEqual({ provider: "openai", include_deprecated: "false", limit: "50" });
    expect(within(rowOf(dialog, "gpt-4o")).getByRole("img", { name: "In catalogue" })).toBeInTheDocument();
    expect(within(dialog).getByRole("checkbox", { name: "Select gpt-4o" })).toHaveAttribute("aria-disabled", "true");
    expect(within(dialog).queryByRole("button", { name: "Review gpt-4o" })).not.toBeInTheDocument();
    expect(rowOf(dialog, "gpt-5")).toHaveTextContent(/GPT-5gpt-5400K\$1\.25 \/ \$10Aug 2025/);
    expect(within(dialog).queryByRole("img", { name: "OpenAI" })).not.toBeInTheDocument();
    expect(within(dialog).queryByText("Showing", { exact: false })).not.toBeInTheDocument();
    expect(within(dialog).queryByText("gpt-3.5-turbo")).not.toBeInTheDocument();
    expect(within(dialog).getByRole("button", { name: "Add models" })).toHaveAttribute("aria-disabled", "true");
    await hoverReason(user, within(dialog).getByRole("button", { name: "Add models" }), "Choose the models to add first.");
    await user.click(within(dialog).getByRole("checkbox", { name: "Select gpt-5" }));
    expect(within(dialog).getByRole("button", { name: "Review values" })).toBeInTheDocument();
    await user.click(within(dialog).getByText("GPT-5 mini"));
    expect(within(dialog).queryByRole("button", { name: "Review values" })).not.toBeInTheDocument();
    expect(within(dialog).getByRole("button", { name: "Clear selection" })).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Add 2 models" }));

    expect(await notifications().findByText("Added 1 model")).toBeInTheDocument();
    expect(notifications().getByText("1 already in the catalogue")).toBeInTheDocument();
    expect(requests("POST", BATCH).map((r) => r.body)).toEqual([{ provider: "openai", model_ids: ["gpt-5", "gpt-5-mini"] }]);
    await waitFor(() => expect(screen.queryByRole("dialog", { name: /Add models/ })).not.toBeInTheDocument());
    expect(queryClient.getQueryState(PLAYGROUND_MODELS)?.isInvalidated).toBe(true);
  });

  it("starts on the first provider the gateway lists when the remembered one is gone", async () => {
    setUp();
    remember(["add-models", "provider"], "acme");
    const { dialog } = await open();

    expect(await within(dialog).findByText("gpt-5-mini")).toBeInTheDocument();
    expect(searches().map((q) => q.provider)).not.toContain("acme");
    expect(searches()).toContainEqual({ provider: "openai", include_deprecated: "false", limit: "50" });
    expect(within(dialog).getByRole("button", { description: "Provider" })).toHaveTextContent("OpenAI");
  });

  it("starts on the first provider the organization has a key for when none is remembered", async () => {
    setUp();
    on("GET", "orgs/:org/credentials", { data: [credential({ provider: "anthropic" })] });
    const { dialog } = await open();

    expect(await within(dialog).findByText("claude-opus-4-1")).toBeInTheDocument();
    expect(within(dialog).getByRole("button", { description: "Provider" })).toHaveTextContent("Anthropic");
    expect(within(dialog).queryByText(/fail until someone adds/)).not.toBeInTheDocument();
  });

  it("starts in the search box; Space selects rows and ⌘Enter adds them", async () => {
    setUp();
    on("POST", BATCH, { added: [catalogueModel({ id: "cm_gpt5", model_id: "gpt-5" })], skipped: [] });
    const { user, dialog } = await open();

    await within(dialog).findByText("gpt-5-mini");
    expect(within(dialog).getByRole("searchbox", { name: "Search models" })).toHaveFocus();
    await user.keyboard("{Meta>}{Enter}{/Meta}");
    expect(requests("POST", BATCH)).toEqual([]);
    act(() => rowOf(dialog, "gpt-5").focus());
    await user.keyboard(" ");
    expect(within(dialog).getByRole("button", { name: "Add 1 model" })).toBeInTheDocument();
    await user.keyboard("{ArrowDown} ");
    expect(within(dialog).getByRole("button", { name: "Add 2 models" })).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Clear selection" }));
    expect(within(dialog).queryByRole("button", { name: "Clear selection" })).not.toBeInTheDocument();
    act(() => rowOf(dialog, "gpt-5").focus());
    await user.keyboard(" ");
    expect(within(dialog).getByRole("button", { name: "Add 1 model" })).toBeInTheDocument();
    await user.keyboard("{Meta>}{Enter}{/Meta}");

    expect(await notifications().findByText("Added 1 model")).toBeInTheDocument();
    expect(requests("POST", BATCH).map((r) => r.body)).toEqual([{ provider: "openai", model_ids: ["gpt-5"] }]);
  });

  it("searches on Enter in the search box without adding the ticked models", async () => {
    setUp();
    const { user, dialog } = await open();

    await user.click(await within(dialog).findByRole("checkbox", { name: "Select gpt-5" }));
    await user.type(within(dialog).getByRole("searchbox", { name: "Search models" }), "mini{Enter}");
    expect(await within(dialog).findByText("gpt-5-mini")).toBeInTheDocument();
    expect(within(dialog).getByRole("button", { name: "Add 1 model" })).toBeInTheDocument();
    expect(requests("POST", BATCH)).toEqual([]);
  });

  it("opens a model's values from its row, and Back returns to the search", async () => {
    setUp();
    on("POST", MODELS, catalogueModel({ id: "cm_gpt5", model_id: "gpt-5" }));
    const { user, dialog } = await open();

    await within(dialog).findByText("gpt-5-mini");
    await user.click(within(dialog).getByRole("button", { name: "Review gpt-5" }));
    const reviewing = await findStep(/Review gpt-5/);
    expect(within(reviewing).getByRole("textbox", { name: "Display name" })).toHaveFocus();
    expect(requests("POST", BATCH)).toEqual([]);
    await user.click(screen.getByRole("button", { name: "Back" }));
    expect(await within(dialog).findByRole("button", { name: "Add models" })).toHaveAttribute("aria-disabled", "true");
    expect(within(dialog).getByRole("button", { name: "Review gpt-5" })).toHaveFocus();

    await user.click(within(dialog).getByRole("button", { name: "Review gpt-5" }));
    const review = await findStep(/Review gpt-5/);
    expect(within(review).getByRole("textbox", { name: "Display name" })).toHaveFocus();
    await user.keyboard("{Meta>}{Enter}{/Meta}");
    expect(await notifications().findByText("Added gpt-5")).toBeInTheDocument();
    expect(requests("POST", MODELS).map((r) => r.body)).toEqual([{ provider: "openai", model_id: "gpt-5", custom: false, overrides: {} }]);
  });

  it("goes back to the search from the custom model and every-model steps", async () => {
    setUp();
    const { user, dialog } = await open();

    await user.click(await within(dialog).findByRole("button", { name: "Add a custom model" }));
    expect(await findStep(/Add a custom model/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Back" }));
    await user.click(await screen.findByRole("button", { name: "Add every current OpenAI model" }));
    expect(await screen.findByText("Models that KPMR adds later aren't added here on their own.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Back" }));
    expect(await screen.findByRole("dialog", { name: /Add models/ })).toBeInTheDocument();
    expect(screen.getByRole("searchbox", { name: "Search models" })).toBeInTheDocument();
  });

  it("opens on an empty search with nothing chosen after a cancelled one", async () => {
    setUp();
    const { user, dialog } = await open();

    await within(dialog).findByText("gpt-5-mini");
    await user.click(within(dialog).getByRole("checkbox", { name: "Select gpt-5" }));
    await user.type(within(dialog).getByRole("searchbox", { name: "Search models" }), "mini");
    await user.click(within(dialog).getByRole("button", { name: "Add a custom model" }));
    const custom = await findStep(/Add a custom model/);
    await user.type(within(custom).getByRole("textbox", { name: "Model id" }), "acme-internal-1");
    await user.keyboard("{Escape}");
    await user.click(within(await screen.findByRole("alertdialog", { name: "Close without saving?" })).getByRole("button", { name: "Close without saving" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());

    await user.click(screen.getAllByRole("button", { name: "Add models" })[0] as HTMLElement);
    const again = await screen.findByRole("dialog", { name: /Add models/ });
    expect(within(again).getByRole("searchbox", { name: "Search models" })).toHaveValue("");
    expect(await within(again).findByRole("checkbox", { name: "Select gpt-5" })).not.toBeChecked();
    expect(within(again).getByRole("button", { name: "Add models" })).toHaveAttribute("aria-disabled", "true");
    expect(within(again).queryByRole("button", { name: "Back" })).not.toBeInTheDocument();
    expect(screen.queryByDisplayValue("acme-internal-1")).not.toBeInTheDocument();
  });

  it("asks before values changed in a review are lost, and not while they are as KPMR has them", async () => {
    setUp();
    const { user, dialog } = await open();
    await user.click(await within(dialog).findByRole("button", { name: "Review gpt-5" }));
    const review = await findStep(/Review gpt-5/);
    await user.type(within(review).getByRole("textbox", { name: "Display name" }), " for support");
    await user.keyboard("{Escape}");
    const question = await screen.findByRole("alertdialog", { name: "Close without saving?" });
    await user.click(within(question).getByRole("button", { name: "Go back" }));
    expect(within(review).getByRole("textbox", { name: "Display name" })).toHaveValue("GPT-5 for support");
    await user.clear(within(review).getByRole("textbox", { name: "Display name" }));
    await user.type(within(review).getByRole("textbox", { name: "Display name" }), "GPT-5");
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  });

  it("keeps the ticked models while another one is added on its own, and adds them next", async () => {
    setUp();
    on("POST", MODELS, catalogueModel({ id: "cm_gpt5", model_id: "gpt-5" }));
    on("POST", BATCH, { added: [catalogueModel({ id: "cm_mini", model_id: "gpt-5-mini" })], skipped: [] });
    const { user, dialog } = await open();
    await within(dialog).findByText("gpt-5-mini");
    await user.click(within(dialog).getByRole("checkbox", { name: "Select gpt-5-mini" }));
    await user.click(within(dialog).getByRole("checkbox", { name: "Select gpt-5" }));
    await user.click(within(dialog).getByRole("button", { name: "Review gpt-5" }));
    await user.click(within(await findStep(/Review gpt-5/)).getByRole("button", { name: "Add model" }));
    expect(await notifications().findByText("Added gpt-5")).toBeInTheDocument();
    const again = await screen.findByRole("dialog", { name: /Add models/ });
    expect(await within(again).findByRole("checkbox", { name: "Select gpt-5-mini" })).toBeChecked();
    await user.click(within(again).getByRole("button", { name: "Add 1 model" }));
    await waitFor(() => expect(requests("POST", BATCH).map((r) => r.body)).toEqual([{ provider: "openai", model_ids: ["gpt-5-mini"] }]));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: /Add models/ })).not.toBeInTheDocument());
  });

  describe("with models of several providers ticked", () => {
    const added = (model_id: string) => ({ added: [catalogueModel({ id: `cm_${model_id}`, model_id })], skipped: [] });
    const sent = () => requests("POST", BATCH).map((r) => r.body);

    async function twoProviders() {
      setUp();
      const view = await open();
      const { user, dialog } = view;
      await within(dialog).findByText("gpt-5-mini");
      await user.click(within(dialog).getByRole("checkbox", { name: "Select gpt-5" }));
      expect(within(dialog).getByRole("button", { name: "Review values" })).toBeInTheDocument();
      await pickProvider(user, dialog, "Anthropic");
      await user.click(await within(dialog).findByRole("checkbox", { name: "Select claude-opus-4-1" }));
      return view;
    }

    it("keeps each provider's ticks, says those that are out of sight and adds them all with one press", async () => {
      const { user, dialog } = await twoProviders();
      expect(within(dialog).getByText("Also ticked: 1 from OpenAI")).toBeInTheDocument();
      expect(within(dialog).queryByRole("button", { name: "Review values" })).not.toBeInTheDocument();
      await pickProvider(user, dialog, "OpenAI");
      expect(await within(dialog).findByRole("checkbox", { name: "Select gpt-5" })).toBeChecked();
      expect(within(dialog).getByText("Also ticked: 1 from Anthropic")).toBeInTheDocument();
      on("POST", BATCH, ({ body }: { body: { model_ids: string[] } }) => added(body.model_ids[0] ?? ""));
      await user.click(within(dialog).getByRole("button", { name: "Add 2 models" }));
      expect(await notifications().findByText("Added 2 models")).toBeInTheDocument();
      expect(sent()).toEqual([
        { provider: "openai", model_ids: ["gpt-5"] },
        { provider: "anthropic", model_ids: ["claude-opus-4-1"] },
      ]);
      await waitFor(() => expect(screen.queryByRole("dialog", { name: /Add models/ })).not.toBeInTheDocument());
    });

    it("says what was added when a later provider is refused, and tries only the rest again", async () => {
      const { user, dialog } = await twoProviders();
      let refuse = true;
      on("POST", BATCH, ({ body }: { body: { provider: string; model_ids: string[] } }) =>
        body.provider === "anthropic" && refuse ? apiError(403, "permission", "You can't add models here.") : added(body.model_ids[0] ?? ""),
      );
      const before = searches().length;
      await user.click(within(dialog).getByRole("button", { name: "Add 2 models" }));
      expect((await notifications().findAllByText("You can't add models here.")).length).toBeGreaterThan(0);
      expect(notifications().getByText("Added 1 model")).toBeInTheDocument();
      expect(within(dialog).getByRole("checkbox", { name: "Select claude-opus-4-1" })).toBeChecked();
      expect(within(dialog).queryByText(/^Also ticked/)).not.toBeInTheDocument();
      await waitFor(() => expect(searches().length).toBeGreaterThan(before));
      refuse = false;
      await user.click(within(dialog).getByRole("button", { name: "Add 1 model" }));
      await waitFor(() => expect(sent().slice(2)).toEqual([{ provider: "anthropic", model_ids: ["claude-opus-4-1"] }]));
      await waitFor(() => expect(screen.queryByRole("dialog", { name: /Add models/ })).not.toBeInTheDocument());
    });

    it("clears them all at once, and asks before they are lost by closing", async () => {
      const { user, dialog } = await twoProviders();
      await user.click(within(dialog).getByRole("checkbox", { name: "Select claude-opus-4-1" }));
      await user.keyboard("{Escape}");
      await user.click(within(await screen.findByRole("alertdialog", { name: "Close without saving?" })).getByRole("button", { name: "Go back" }));
      await user.click(within(dialog).getByRole("button", { name: "Clear selection" }));
      expect(within(dialog).queryByText(/^Also ticked/)).not.toBeInTheDocument();
      expect(within(dialog).getByRole("button", { name: "Add models" })).toHaveAttribute("aria-disabled", "true");
    });

    it("keeps the other provider's ticks when every current model of one is added", async () => {
      const { user, dialog } = await twoProviders();
      on("POST", BATCH, added("claude-opus-4-1"));
      await user.click(within(dialog).getByRole("button", { name: "Add every current Anthropic model" }));
      await user.click(within(await findStep(/Add every current/)).getByRole("button", { name: "Add every current Anthropic model" }));
      expect(await screen.findByText("Also ticked: 1 from OpenAI")).toBeInTheDocument();
      expect(sent()).toEqual([{ provider: "anthropic", all_current: true }]);
      expect(screen.getByRole("button", { name: "Add 1 model" })).toBeInTheDocument();
    });
  });

  it("searches by name, includes deprecated models and switches provider", async () => {
    setUp();
    const { user, dialog } = await open();

    await within(dialog).findByText("gpt-5-mini");
    await user.click(within(dialog).getByRole("button", { name: "Include deprecated" }));
    expect(await within(dialog).findByText("Deprecated")).toBeInTheDocument();
    await user.type(within(dialog).getByRole("searchbox", { name: "Search models" }), "mini");
    await waitFor(() => expect(searches()).toContainEqual({ q: "mini", provider: "openai", include_deprecated: "true", limit: "50" }));
    await waitFor(() => expect(within(dialog).queryByText("gpt-4o")).not.toBeInTheDocument());
    await user.type(within(dialog).getByRole("searchbox", { name: "Search models" }), "zzz");
    expect(await within(dialog).findByText("No models found")).toBeInTheDocument();
    expect(within(dialog).getByText("Try another name, or include deprecated models.")).toBeInTheDocument();
    await user.clear(within(dialog).getByRole("searchbox", { name: "Search models" }));
    await pickProvider(user, dialog, "Anthropic");
    expect(await within(dialog).findByText("claude-opus-4-1")).toBeInTheDocument();
    expect(within(dialog).getByRole("button", { name: "Add every current Anthropic model" })).toBeInTheDocument();
    expect(within(dialog).getByRole("button", { description: "Provider" })).toHaveTextContent("Anthropic");

    await user.click(within(dialog).getByRole("button", { name: "Close" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: /Add models/ })).not.toBeInTheDocument());
    await user.click(screen.getByRole("button", { name: "Add models" }));
    const again = await screen.findByRole("dialog", { name: /Add models/ });
    expect(within(again).getByRole("button", { description: "Provider" })).toHaveTextContent("Anthropic");
  });

  it("marks a router, a model that picks another model for each request", async () => {
    signedIn();
    projectData();
    modelsApi({
      hits: [searchHit({ model_id: "openrouter/auto", name: "Auto Router", release_date: null, router: true }), searchHit({ model_id: "gpt-5-mini" })],
    });
    const { dialog } = await open();

    expect(await within(dialog).findByText("openrouter/auto")).toBeInTheDocument();
    expect(rowOf(dialog, "openrouter/auto")).toHaveTextContent("Router");
    expect(rowOf(dialog, "gpt-5-mini")).not.toHaveTextContent("Router");
  });

  it("marks a decision model and shows its input price alone", async () => {
    signedIn();
    projectData();
    modelsApi({
      hits: [
        searchHit({ model_id: "gpt-6-luna", decisions: true, input_price: "0.1", output_price: "0" }),
        searchHit({ model_id: "gpt-5-mini", output_price: null }),
      ],
    });
    const { dialog } = await open();

    expect(await within(dialog).findByText("gpt-6-luna")).toBeInTheDocument();
    expect(rowOf(dialog, "gpt-6-luna")).toHaveTextContent("Decisions");
    expect(rowOf(dialog, "gpt-6-luna")).toHaveTextContent("$0.10");
    expect(rowOf(dialog, "gpt-5-mini")).not.toHaveTextContent("Decisions");
  });

  it("says when KPMR lists no models for the provider", async () => {
    signedIn();
    projectData();
    modelsApi();
    const { dialog } = await open();

    expect(await within(dialog).findByText("No models found")).toBeInTheDocument();
    expect(within(dialog).getByText("KPMR lists no OpenAI models.")).toBeInTheDocument();
  });

  it("reviews one model's values and saves the changes as overrides", async () => {
    setUp();
    on("POST", MODELS, catalogueModel({ id: "cm_gpt5", model_id: "gpt-5" }));
    const { user, dialog } = await open();

    await user.click(await within(dialog).findByRole("checkbox", { name: "Select gpt-5" }));
    await user.click(within(dialog).getByRole("button", { name: "Review values" }));
    const review = await findStep(/Review gpt-5/);
    expect(within(review).getByRole("textbox", { name: "Display name" })).toHaveValue("GPT-5");
    expect(within(review).queryByRole("switch", { name: "Adaptive thinking" })).not.toBeInTheDocument();
    const output = within(review).getByRole("spinbutton", { name: "Output price" });
    await user.clear(output);
    await user.type(output, "12");
    await user.type(within(review).getByRole("spinbutton", { name: "Timeout" }), "1.5");
    await hoverReason(user, within(review).getByRole("button", { name: "Add model" }), "Limits and the timeout are whole numbers.");
    await user.click(within(review).getByRole("spinbutton", { name: "Timeout" }));
    await user.keyboard("{Meta>}{Enter}{/Meta}");
    expect(requests("POST", MODELS)).toEqual([]);
    await user.clear(within(review).getByRole("spinbutton", { name: "Timeout" }));
    await user.click(within(review).getByRole("switch", { name: "Tool calling" }));
    await user.click(within(review).getByRole("button", { name: "Add model" }));

    expect(await notifications().findByText("Added gpt-5")).toBeInTheDocument();
    expect(requests("POST", MODELS).map((r) => r.body)).toEqual([
      { provider: "openai", model_id: "gpt-5", custom: false, overrides: { output_price: "12", tool_call: false } },
    ]);
  });

  it("reviews prices in dollars alone while the exchange rates load, then in any currency with a rate", async () => {
    setUp();
    const held: ((v: unknown) => void)[] = [];
    on("GET", "me/exchange-rates", () => new Promise((r) => held.push(r)));
    const { user, dialog } = await open();
    await user.click(await within(dialog).findByRole("checkbox", { name: "Select gpt-5" }));
    await user.click(within(dialog).getByRole("button", { name: "Review values" }));
    const review = await findStep(/Review gpt-5/);
    expect(within(review).getByRole("spinbutton", { name: "Output price" })).toBeInTheDocument();
    expect(within(review).queryByRole("combobox", { name: "Currency" })).not.toBeInTheDocument();
    await waitFor(() => expect(held.length).toBeGreaterThan(0));
    act(() => held.splice(0).forEach((r) => r(exchangeRates())));
    expect(await within(review).findByRole("combobox", { name: "Currency" })).toHaveTextContent("USD");
  });

  it("says when KPMR no longer lists the model under review", async () => {
    setUp([]);
    const { user, dialog } = await open();

    await user.click(await within(dialog).findByRole("checkbox", { name: "Select gpt-5" }));
    await user.click(within(dialog).getByRole("button", { name: "Review values" }));
    expect((await notifications().findAllByText("KPMR doesn't list gpt-5 any more.")).length).toBeGreaterThan(0);
    expect(within(dialog).getByRole("button", { name: "Add 1 model" })).toBeInTheDocument();
  });

  it("shows the API's message when the review can't load", async () => {
    setUp();
    on("GET", "orgs/:org/projects/:project/models/preview", apiError(400, "invalid_request", "That provider is unknown."));
    const { user, dialog } = await open();

    await user.click(await within(dialog).findByRole("checkbox", { name: "Select gpt-5" }));
    await user.click(within(dialog).getByRole("button", { name: "Review values" }));
    expect((await notifications().findAllByText("That provider is unknown.")).length).toBeGreaterThan(0);
  });

  it("adds a custom model KPMR doesn't list once its required values are in", async () => {
    setUp();
    on("POST", MODELS, catalogueModel({ id: "cm_mine", provider: "openai", model_id: "my-model", custom: true }));
    const { user, dialog } = await open();

    await user.click(await within(dialog).findByRole("button", { name: "Add a custom model" }));
    const custom = await findStep(/Add a custom model/);
    expect(within(custom).getByRole("textbox", { name: "Model id" })).toHaveFocus();
    const continueButton = within(custom).getByRole("button", { name: "Continue" });
    expect(continueButton).toHaveAttribute("aria-disabled", "true");
    await hoverReason(user, continueButton, "Enter the model id first.");
    await fill(user, within(custom).getByRole("textbox", { name: "Model id" }), " my-model ");
    await user.click(within(custom).getByRole("button", { name: "Continue" }));
    expect(
      await within(custom).findByText("KPMR doesn't list it. Inputs, outputs, limits, input and output prices and the format are required."),
    ).toBeInTheDocument();

    const add = () => within(custom).getByRole("button", { name: "Add model" });
    await hoverReason(user, add(), "A custom model needs its inputs and outputs.");
    await user.click(within(custom).getByRole("textbox", { name: "Model id" }));
    await user.keyboard("{Meta>}{Enter}{/Meta}");
    expect(requests("POST", MODELS)).toEqual([]);
    await user.click(within(custom).getAllByRole("checkbox", { name: "Text" })[0] as HTMLElement);
    await user.click(within(custom).getAllByRole("checkbox", { name: "Text" })[1] as HTMLElement);
    await hoverReason(user, add(), "A custom model needs its context and output limits.");
    await fill(user, within(custom).getByRole("spinbutton", { name: "Context" }), "32000");
    await fill(user, within(custom).getByRole("spinbutton", { name: "Output limit" }), "4000");
    await hoverReason(user, add(), "A custom model needs its input and output prices.");
    await fill(user, within(custom).getByRole("spinbutton", { name: "Input price" }), "0.5");
    await fill(user, within(custom).getByRole("spinbutton", { name: "Output price" }), "1.5");
    await hoverReason(user, add(), "A custom model needs the format Kaeso sends it.");
    await user.click(within(custom).getByRole("combobox", { name: "Sends as" }));
    await user.click(await screen.findByRole("option", { name: "OpenAI Chat Completions" }));
    await user.click(within(custom).getByRole("combobox", { name: "Effort levels" }));
    await user.click(await screen.findByRole("option", { name: "low" }));
    await user.keyboard("{Escape}");
    await fill(user, within(custom).getByRole("spinbutton", { name: "Timeout" }), "60");
    await user.click(add());

    expect(await notifications().findByText("Added my-model")).toBeInTheDocument();
    expect(requests("POST", MODELS).map((r) => r.body)).toEqual([
      {
        provider: "openai",
        model_id: "my-model",
        custom: true,
        overrides: {
          input_modalities: ["text"],
          output_modalities: ["text"],
          context_limit: 32000,
          output_limit: 4000,
          input_price: "0.5",
          output_price: "1.5",
          egress_dialect: "openai_chat",
          tool_call: false,
          reasoning: false,
          structured_output: false,
          temperature: false,
          efforts: ["low"],
          timeout_seconds: 60,
        },
      },
    ]);
  });

  it("takes a custom model's prices in the currency its provider bills in", async () => {
    setUp();
    on("GET", "me/exchange-rates", exchangeRates());
    const { user, dialog } = await open();
    await user.click(await within(dialog).findByRole("button", { name: "Add a custom model" }));
    const custom = await findStep(/Add a custom model/);
    await fill(user, within(custom).getByRole("textbox", { name: "Model id" }), "my-model");
    await user.click(within(custom).getByRole("button", { name: "Continue" }));
    const currency = await within(custom).findByRole("combobox", { name: "Currency" });
    expect(currency).toHaveTextContent("USD");
    await fill(user, within(custom).getByRole("spinbutton", { name: "Input price" }), "1");
    await user.click(currency);
    await user.click(await screen.findByRole("option", { name: /EUR/ }));
    expect(currency).toHaveTextContent("EUR");
    // The price typed in dollars stays the same money.
    const eur = Number(exchangeRates().rates.find((r) => r.currency === "EUR")?.per_usd);
    expect(Number((within(custom).getByRole("spinbutton", { name: "Input price" }) as HTMLInputElement).value)).toBeCloseTo(eur, 4);
  });

  it("offers a custom model only the formats its provider serves", async () => {
    setUp();
    const { user, dialog } = await open();

    await pickProvider(user, dialog, "Together AI");
    await user.click(await within(dialog).findByRole("button", { name: "Add a custom model" }));
    const custom = await findStep(/Add a custom model/);
    await fill(user, within(custom).getByRole("textbox", { name: "Model id" }), "Qwen/Qwen3.5-9B");
    await user.click(within(custom).getByRole("button", { name: "Continue" }));
    await user.click(await within(custom).findByRole("combobox", { name: "Sends as" }));
    expect((await screen.findAllByRole("option")).map((o) => o.textContent)).toEqual(["OpenAI Chat Completions", "OpenAI Embeddings"]);
  });

  it("sends a custom model in the format its provider's routes name for its id", async () => {
    setUp();
    on("GET", "orgs/:org/projects/:project/models/preview", apiError(404, "not_found", "The model is not in KPMR."));
    const { user, dialog } = await open();

    await pickProvider(user, dialog, "Gemini Enterprise Agent Platform");
    await user.click(await within(dialog).findByRole("button", { name: "Add a custom model" }));
    const custom = await findStep(/Add a custom model/);
    await user.type(within(custom).getByRole("textbox", { name: "Model id" }), "claude-new-9@default{Enter}");
    expect(await within(custom).findByRole("combobox", { name: "Sends as" })).toHaveTextContent("Anthropic Messages");
    await user.clear(within(custom).getByRole("textbox", { name: "Model id" }));
    await user.type(within(custom).getByRole("textbox", { name: "Model id" }), "acme/new-model-maas{Enter}");
    await waitFor(() => expect(within(custom).getByRole("combobox", { name: "Sends as" })).toHaveTextContent("OpenAI Chat Completions"));
  });

  it("treats a custom model as unlisted when KPMR can't be asked", async () => {
    setUp();
    on("GET", "orgs/:org/projects/:project/models/preview", apiError(400, "invalid_request", "That provider is unknown."));
    const { user, dialog } = await open();

    await user.click(await within(dialog).findByRole("button", { name: "Add a custom model" }));
    const custom = await findStep(/Add a custom model/);
    await user.type(within(custom).getByRole("textbox", { name: "Model id" }), "my-model{Enter}");
    expect(
      await within(custom).findByText("KPMR doesn't list it. Inputs, outputs, limits, input and output prices and the format are required."),
    ).toBeInTheDocument();
  });

  it("fills a custom model's values in when KPMR lists it", async () => {
    setUp([
      preview({
        provider: "anthropic",
        model_id: "claude-opus-4-1",
        egress_dialect: "anthropic_messages",
        fields: { ...preview().fields, display_name: "Claude Opus 4.1" },
      }),
    ]);
    on("POST", MODELS, catalogueModel({ id: "cm_opus", model_id: "claude-opus-4-1" }));
    const { user, dialog } = await open();

    await pickProvider(user, dialog, "Anthropic");
    await user.click(await within(dialog).findByRole("button", { name: "Add a custom model" }));
    const custom = await findStep(/Add a custom model/);
    expect(custom).toHaveTextContent("The id Anthropic uses, sent as model.");
    await user.type(within(custom).getByRole("textbox", { name: "Model id" }), "claude-opus-4-1{Enter}");
    expect(await within(custom).findByText("KPMR lists claude-opus-4-1: its values are filled in.")).toBeInTheDocument();
    expect(within(custom).getByRole("textbox", { name: "Display name" })).toHaveValue("Claude Opus 4.1");
    await user.click(within(custom).getByRole("switch", { name: "Adaptive thinking" }));
    await user.click(within(custom).getByRole("button", { name: "Add model" }));

    expect(await notifications().findByText("Added claude-opus-4-1")).toBeInTheDocument();
    expect(requests("POST", MODELS).map((r) => r.body)).toEqual([
      { provider: "anthropic", model_id: "claude-opus-4-1", custom: false, overrides: { adaptive_thinking: true } },
    ]);
  });

  it("never keeps the values KPMR filled in for one id when another id is typed", async () => {
    setUp([preview({ fields: { ...preview().fields, display_name: "GPT-5", input_price: "1.25", output_price: "10" } })]);
    const { user, dialog } = await open();

    await user.click(await within(dialog).findByRole("button", { name: "Add a custom model" }));
    const custom = await findStep(/Add a custom model/);
    const modelId = within(custom).getByRole("textbox", { name: "Model id" });
    await user.type(modelId, `${preview().model_id}{Enter}`);
    expect(await within(custom).findByText(/its values are filled in\./)).toBeInTheDocument();
    expect(within(custom).getByRole("spinbutton", { name: "Input price" })).toHaveValue("1.25");

    await user.clear(modelId);
    await user.type(modelId, "my-model{Enter}");
    expect(await within(custom).findByText(/KPMR doesn't list it\./)).toBeInTheDocument();
    expect(within(custom).getByRole("textbox", { name: "Display name" })).toHaveValue("");
    expect(within(custom).getByRole("spinbutton", { name: "Input price" })).toHaveValue("");
    expect(within(custom).getByRole("spinbutton", { name: "Output price" })).toHaveValue("");
  });

  it("unticks a model from its row, and lists one whose limits and price KPMR doesn't know", async () => {
    setUp();
    modelsApi({
      models: [catalogueModel()],
      hits: [...hits(), searchHit({ model_id: "gpt-next", name: "GPT Next", context_limit: null, input_price: null, output_price: null })],
    });
    const { user, dialog } = await open();

    expect(await within(dialog).findByText("gpt-next")).toBeInTheDocument();
    expect(rowOf(dialog, "gpt-next")).not.toHaveTextContent("$");
    await user.click(within(dialog).getByText("GPT-5 mini"));
    expect(within(dialog).getByRole("checkbox", { name: "Select gpt-5-mini" })).toBeChecked();
    await user.click(within(dialog).getByText("GPT-5 mini"));
    expect(within(dialog).getByRole("checkbox", { name: "Select gpt-5-mini" })).not.toBeChecked();
    expect(within(dialog).getByRole("button", { name: "Add models" })).toHaveAttribute("aria-disabled", "true");
  });

  it("adds every current model of the provider", async () => {
    setUp();
    on("POST", BATCH, { added: [catalogueModel()], skipped: [] });
    const { user, dialog } = await open();

    await user.click(await within(dialog).findByRole("button", { name: "Add every current OpenAI model" }));
    const all = await findStep(/Add every current OpenAI model/);
    expect(within(all).getByText("Adds each current OpenAI text or embedding model from KPMR and skips ones already here.")).toBeInTheDocument();
    expect(within(all).getByText("Models that KPMR adds later aren't added here on their own.")).toBeInTheDocument();
    expect(within(all).queryByText(/models at once/)).not.toBeInTheDocument();
    await user.click(within(all).getByRole("button", { name: "Add every current OpenAI model" }));

    expect(await notifications().findByText("Added 1 model")).toBeInTheDocument();
    expect(notifications().queryByText(/already in the catalogue/)).not.toBeInTheDocument();
    expect(requests("POST", BATCH).map((r) => r.body)).toEqual([{ provider: "openai", all_current: true }]);
  });

  it("says exactly how many models adding every current one adds, and warns when there are many", async () => {
    signedIn();
    projectData();
    const many = (n: number) => Array.from({ length: n }, (_, i) => searchHit({ provider: "deepseek", model_id: `vendor/model-${i}`, name: `Model ${i}` }));
    modelsApi({ hits: [...many(260), searchHit({ provider: "deepseek", model_id: "old", deprecated: true })] });
    const { user, dialog } = await open();
    await pickProvider(user, dialog, "DeepSeek");
    expect(await within(dialog).findByText("Showing 50 of 260 DeepSeek models; search to narrow them down.")).toBeInTheDocument();
    await user.click(await within(dialog).findByRole("button", { name: "Add every current DeepSeek model" }));
    const all = await findStep(/Add every current DeepSeek model/);
    expect(await within(all).findByText("This adds 260 models at once; adding the ones you need keeps the catalogue short.")).toBeInTheDocument();
    expect(requests("GET", "orgs/:org/projects/:project/models/search").map((r) => Object.fromEntries(r.query))).toContainEqual({
      provider: "deepseek",
      current: "true",
      limit: "1",
    });
  });

  it("says how many current models are left to add when they are few", async () => {
    signedIn();
    projectData();
    modelsApi({
      hits: [
        searchHit({ provider: "deepseek", model_id: "deepseek-chat" }),
        searchHit({ provider: "deepseek", model_id: "deepseek-reasoner", catalogue_model_id: "cm_r" }),
      ],
    });
    const { user, dialog } = await open();
    await pickProvider(user, dialog, "DeepSeek");
    await user.click(await within(dialog).findByRole("button", { name: "Add every current DeepSeek model" }));
    const all = await findStep(/Add every current DeepSeek model/);
    expect(await within(all).findByText("1 current model isn't in the catalogue yet.")).toBeInTheDocument();
  });

  it("says when every current model is in the catalogue already", async () => {
    signedIn();
    projectData();
    modelsApi({ hits: [searchHit({ provider: "groq", model_id: "llama-3.1-8b-instant", catalogue_model_id: "cm_l" })] });
    const { user, dialog } = await open();
    await pickProvider(user, dialog, "Groq");
    await user.click(await within(dialog).findByRole("button", { name: "Add every current Groq model" }));
    const none = await findStep(/Add every current Groq model/);
    expect(await within(none).findByText("Every current Groq model is in the catalogue already.")).toBeInTheDocument();
    const addAll = within(none).getByRole("button", { name: "Add every current Groq model" });
    expect(addAll).toHaveAttribute("aria-disabled", "true");
    // The reason is the sentence the layer already shows, so it's read from the button rather than found on screen twice.
    expect(addAll).toHaveAccessibleDescription("Every current Groq model is in the catalogue already.");
  });

  it("says when the organization has no key for the chosen provider", async () => {
    setUp();
    on("GET", "orgs/:org/credentials", { data: [credential({ provider: "openai" })] });
    const { user, dialog } = await open();
    await within(dialog).findByText("gpt-5-mini");
    expect(within(dialog).queryByText(/fail until someone adds/)).not.toBeInTheDocument();
    await pickProvider(user, dialog, "Anthropic");
    const notice = await within(dialog).findByText("Requests to these models fail until someone adds a key for Anthropic on the Providers page.");
    expect(notice).toBeInTheDocument();
    expect(within(dialog).getByRole("link", { name: "Open providers" })).toHaveAttribute("href", expect.stringMatching(/\/orgs\/[^/]+\/providers$/));
  });

  it("says nothing about provider keys to people who can't see them", async () => {
    withRights(["org.view"]);
    projectData();
    modelsApi({ models: [catalogueModel()], hits: hits() });
    on("GET", "orgs/:org/credentials", { data: [] });
    const { dialog } = await open();
    await within(dialog).findByText("gpt-5-mini");
    expect(within(dialog).queryByText(/fail until someone adds/)).not.toBeInTheDocument();
    expect(requests("GET", "orgs/:org/credentials")).toHaveLength(0);
  });

  it("keeps the dialog open with the API's message when adding fails", async () => {
    setUp();
    on("POST", BATCH, apiError(403, "permission", "You can't add models here."));
    const { user, dialog } = await open();

    await user.click(await within(dialog).findByRole("checkbox", { name: "Select gpt-5" }));
    await user.click(within(dialog).getByRole("button", { name: "Add 1 model" }));
    expect((await notifications().findAllByText("You can't add models here.")).length).toBeGreaterThan(0);
    expect(screen.getByRole("dialog", { name: /Add models/ })).toBeInTheDocument();
  });
});
