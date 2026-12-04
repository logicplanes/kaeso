import { screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { exchangeRates, myMembership, ORG, PROJECT, signedIn, without } from "~/test/fixtures";
import { hoverReason, notifications } from "~/test/fixtures/org";
import { alias, catalogueModel, modelsApi, projectData, projectPath } from "~/test/fixtures/project";
import { apiError, on, page, requests } from "~/test/network";
import { playgroundModel } from "~/test/fixtures/project-logs";
import { renderApp } from "~/test/render";
import { queryClient } from "~/query";

const ONE_MODEL = "orgs/:org/projects/:project/models/:model";
const PLAYGROUND_MODELS = ["orgs", ORG, "projects", PROJECT, "playground", "models"];

const sonnet = () =>
  catalogueModel({
    aliases: ["fast", "default"],
    overrides: { display_name: "Sonnet", input_price: "2.5" },
    effective: {
      ...catalogueModel().effective,
      display_name: "Sonnet",
      input_price: "2.5",
      cache_read_price: "0.3",
      efforts: ["low", "high"],
      timeout_seconds: 120,
      adaptive_thinking: true,
      egress_dialect: null,
    },
  });

function setUp(models = [sonnet()], rights?: string[], currency = "USD") {
  signedIn({ ...(rights ? { projectRights: rights } : {}), memberships: [myMembership({ org_currency: currency })] });
  projectData();
  modelsApi({ models });
}

const sheet = (name: string | RegExp) => screen.findByRole("dialog", { name });

describe("ModelSheet", () => {
  afterEach(() => vi.unstubAllGlobals());

  it("shows the model's details and where each value in use comes from", async () => {
    setUp();
    await renderApp(projectPath("models?model=cm_sonnet"));

    const s = await sheet("Sonnet");
    expect(await within(s).findByRole("heading", { name: "Values in use" })).toBeInTheDocument();
    expect(within(s).getAllByText("Sonnet", { exact: true })).toHaveLength(2);
    expect(within(s).getAllByText("claude-sonnet-4-5")[0]).toBeInTheDocument();
    expect(within(s).getByText("Overridden 2")).toBeInTheDocument();
    expect(s).toHaveTextContent("Aliasesfast, default");
    expect(s).toHaveTextContent("Added15 Oct 2026 by Ada Okafor (you)");
    expect(s).toHaveTextContent("Display nameSonnetoverrideReset to KPMR");
    expect(s).toHaveTextContent("Input price$2.50 / M tokensoverrideReset to KPMR");
    expect(s).toHaveTextContent(
      "Cache write price—1-hour cache write price—Long-context prices—Image input price—Image output price—Image cache read price—Audio input price—Audio output price—Reasoning price—Prices per unit—Sends as",
    );
    expect(s).toHaveTextContent("Sends asAnthropic MessagesKaeso");
    expect(s).toHaveTextContent("Structured outputNoKPMR");
    expect(s).toHaveTextContent("Effortslow, highKPMR");
    expect(s).toHaveTextContent("Timeout120 sKPMR");
    expect(s).toHaveTextContent("Released29 Sep 2025KPMR");
  });

  it("on a phone, puts each value in use under its label so long prices stay readable", async () => {
    vi.stubGlobal("matchMedia", (query: string) => ({ matches: query === "(max-width: 639px)", addEventListener() {}, removeEventListener() {} }));
    setUp();
    await renderApp(projectPath("models?model=cm_sonnet"));

    const s = await sheet("Sonnet");
    await within(s).findByRole("heading", { name: "Values in use" });
    const label = within(s).getByText("Long-context prices");
    expect(label.parentElement).toHaveClass("flex-col");
    expect(within(s).getByText("Provider").parentElement).not.toHaveClass("flex-col");
  });

  it("tries a model the Playground can call there, and offers nothing for one it can't", async () => {
    setUp([sonnet(), catalogueModel({ id: "cm_embed", model_id: "text-embedding-3", effective: { ...catalogueModel().effective, display_name: "Embed" } })]);
    on(
      "GET",
      "orgs/:org/projects/:project/playground/models",
      page([playgroundModel({ id: "cm_sonnet", provider: "anthropic", model_id: "claude-sonnet-4-5" })]),
    );
    const { user, router } = await renderApp(projectPath("models?model=cm_embed"));
    await within(await sheet("Embed")).findByText("Values in use");
    expect(screen.queryByRole("link", { name: "Try in Playground" })).not.toBeInTheDocument();

    await router.navigate({ to: "/orgs/$org/projects/$project/models", params: { org: ORG, project: PROJECT }, search: { model: "cm_sonnet" } });
    const tryIt = await within(await sheet("Sonnet")).findByRole("link", { name: "Try in Playground" });
    await user.click(tryIt);
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${PROJECT}/playground`));
    expect(router.state.location.search).toEqual({ models: "anthropic/claude-sonnet-4-5" });
  });

  it("offers no Playground without the right to use it", async () => {
    setUp([sonnet()], without("playground.use"));
    await renderApp(projectPath("models?model=cm_sonnet"));
    await within(await sheet("Sonnet")).findByText("Values in use");
    expect(screen.queryByRole("link", { name: "Try in Playground" })).not.toBeInTheDocument();
    expect(requests("GET", "orgs/:org/projects/:project/playground/models")).toHaveLength(0);
  });

  it("shows an image model's image token prices and its prices per unit, estimates marked", async () => {
    setUp([
      catalogueModel({
        effective: {
          ...catalogueModel().effective,
          output_image_price: "30",
          unit_prices: [
            { per: "image", of: "output", usd: "0.04", quality: "low" },
            { per: "megapixel", of: "output", usd: "0.08", estimate: true },
          ],
        },
      }),
    ]);
    await renderApp(projectPath("models?model=cm_sonnet"));
    const s = await sheet("Claude Sonnet 4.5");
    await within(s).findByText("Values in use");
    expect(s).toHaveTextContent("Image output price$30.00 / M tokensKPMR");
    expect(s).toHaveTextContent("Prices per unit$0.04 per image of output (low)$0.08 per megapixel of output, estimatedKPMR");
  });

  it("shows KPMR's long-context prices, a price a tier leaves out at the model's own", async () => {
    const tiered = catalogueModel({
      effective: {
        ...catalogueModel().effective,
        price_tiers: [
          { context_above: 200_000, input_price: "6", output_price: "22.5" },
          { context_above: 500_000, input_price: "12" },
        ],
      },
    });
    setUp([
      tiered,
      catalogueModel({
        id: "cm_flat",
        overrides: { input_price: "2", price_tiers: [] },
        effective: { ...catalogueModel().effective, input_price: "2", price_tiers: [] },
      }),
      catalogueModel({
        id: "cm_own",
        overrides: { price_tiers: [{ context_above: 128_000, input_price: "4", output_price: "20" }] },
        effective: { ...catalogueModel().effective, price_tiers: [{ context_above: 128_000, input_price: "4", output_price: "20" }] },
      }),
    ]);
    const { router } = await renderApp(projectPath("models?model=cm_sonnet"));

    const s = await sheet("Claude Sonnet 4.5");
    await within(s).findByText("Values in use");
    expect(s).toHaveTextContent("Long-context pricesAbove 200K: $6.00 / $22.50Above 500K: $12.00 / $15.00KPMRImage input price");
    await router.navigate({ to: projectPath("models"), search: { model: "cm_flat" } });
    const flat = await sheet("Claude Sonnet 4.5");
    await waitFor(() => expect(flat).toHaveTextContent("Long-context prices—overrideReset to KPMR"));
    await router.navigate({ to: projectPath("models"), search: { model: "cm_own" } });
    const own = await sheet("Claude Sonnet 4.5");
    await waitFor(() => expect(own).toHaveTextContent("Long-context pricesAbove 128K: $4.00 / $20.00overrideReset to KPMR"));
  });

  it("shows what a decision model answers and its limits", async () => {
    setUp([
      catalogueModel({
        model_id: "gemini-decision-1",
        provider: "google",
        effective: {
          ...catalogueModel().effective,
          display_name: "Gemini Decision 1",
          output_modalities: [],
          decisions: { only: true, max_questions: 1000, max_options: 255 },
        },
      }),
    ]);
    await renderApp(projectPath("models?model=cm_sonnet"));
    const s = await sheet("Gemini Decision 1");
    expect(await within(s).findByText("Decisions only")).toBeInTheDocument();
    expect(s).toHaveTextContent("Yes/no, Choice, Score");
    expect(s).toHaveTextContent("At most 1,000 questions");
    expect(s).toHaveTextContent("At most 255 options per choice");
  });

  it("marks a model KPMR no longer lists", async () => {
    setUp([catalogueModel({ listed: false, delisted_at: "2026-09-01T00:00:00Z" }), catalogueModel({ id: "cm_old", model_id: "claude-2", listed: false })]);
    const { router } = await renderApp(projectPath("models?model=cm_sonnet"));

    const s = await sheet("Claude Sonnet 4.5");
    expect(await within(s).findByText("No longer listed since 1 Sep 2026")).toBeInTheDocument();
    expect(within(s).getByText("KPMR stopped listing it; it keeps its last known values.")).toBeInTheDocument();
    expect(within(s).queryByText(/^Overridden/)).not.toBeInTheDocument();
    await router.navigate({ to: projectPath("models"), search: { model: "cm_old" } });
    expect(await within(await sheet("Claude Sonnet 4.5")).findByText("No longer listed")).toBeInTheDocument();
  });

  it("says whether the provider serves the model and whether it is deprecated", async () => {
    setUp([
      catalogueModel({ availability: "unavailable", availability_checked_at: "2026-10-16T08:00:00Z", deprecated: true }),
      catalogueModel({ id: "cm_ok", model_id: "claude-haiku-4-5", availability: "available", availability_checked_at: "2026-10-16T08:00:00Z" }),
      catalogueModel({ id: "cm_new", model_id: "claude-opus-4-1" }),
      catalogueModel({ id: "cm_quiet", model_id: "claude-3-opus", availability: "unavailable" }),
      catalogueModel({ id: "cm_seen", model_id: "claude-3-5-haiku", availability: "available" }),
    ]);
    const { router } = await renderApp(projectPath("models?model=cm_sonnet"));

    const s = await sheet("Claude Sonnet 4.5");
    expect(await within(s).findByText("Unavailable")).toBeInTheDocument();
    expect(within(s).getByText("Deprecated")).toBeInTheDocument();
    expect(within(s).getByText("Anthropic doesn't serve it to this project's provider key; check the key's access or remove the model.")).toBeInTheDocument();
    expect(within(s).getByText("KPMR marks it deprecated; plan a move to a newer model.")).toBeInTheDocument();
    expect(s).toHaveTextContent("AvailabilityUnavailable since 16 Oct 2026");
    for (const [id, text] of [
      ["cm_ok", "AvailabilityAvailable, checked 16 Oct 2026"],
      ["cm_new", "AvailabilityNot checked"],
      ["cm_quiet", "AvailabilityUnavailableAdded"],
      ["cm_seen", "AvailabilityAvailableAdded"],
    ] as const) {
      await router.navigate({ to: projectPath("models"), search: { model: id } });
      await waitFor(() => expect(screen.getByRole("dialog")).toHaveTextContent(text));
    }
    expect(within(screen.getByRole("dialog")).queryByText("Deprecated")).not.toBeInTheDocument();
  });

  it("shows a custom model's values as set here, without resets", async () => {
    setUp([catalogueModel({ custom: true, listed: false, overrides: { display_name: "Claude Sonnet 4.5" } })]);
    await renderApp(projectPath("models?model=cm_sonnet"));

    const s = await sheet("Claude Sonnet 4.5");
    expect(await within(s).findByText("Custom")).toBeInTheDocument();
    expect(s).toHaveTextContent("Display nameClaude Sonnet 4.5set here");
    expect(within(s).queryByText("No longer listed")).not.toBeInTheDocument();
    expect(within(s).queryByRole("button", { name: "Reset to KPMR" })).not.toBeInTheDocument();
  });

  it("says when the model doesn't exist and goes back to the models", async () => {
    setUp();
    const { user, router } = await renderApp(projectPath("models?model=cm_missing"));

    const s = await sheet("Model");
    expect(await within(s).findByText("This model doesn't exist or was removed.")).toBeInTheDocument();
    await user.click(within(s).getByRole("button", { name: "Back to models" }));
    await waitFor(() => expect(router.state.location.search).toEqual({}));
  });

  it("says when the model couldn't load", async () => {
    setUp();
    on("GET", ONE_MODEL, apiError(403, "permission_denied", "You can't see this model."));
    await renderApp(projectPath("models?model=cm_sonnet"));

    expect(await within(await sheet("Model")).findByText("Couldn't load this model.")).toBeInTheDocument();
    expect((await notifications().findAllByText("You can't see this model.")).length).toBeGreaterThan(0);
  });

  it("saves only the overrides that changed", async () => {
    setUp();
    on("PATCH", ONE_MODEL, sonnet());
    const { user } = await renderApp(projectPath("models?model=cm_sonnet"));

    const s = await sheet("Sonnet");
    await user.click(await within(s).findByRole("button", { name: "Edit overrides" }));
    expect(within(s).getByRole("button", { name: "Save overrides" })).toBeDisabled();
    const name = within(s).getByRole("textbox", { name: "Display name" });
    await user.clear(name);
    await user.type(name, "Sonnet fast");
    await user.click(within(s).getByRole("switch", { name: "Structured output" }));
    await user.click(within(s).getByRole("checkbox", { name: "PDF" }));
    await user.click(within(s).getByRole("switch", { name: "Reasoning" }));
    await user.click(within(s).getByRole("switch", { name: "Accepts temperature" }));
    await user.click(within(s).getByRole("button", { name: "Save overrides" }));

    expect(await notifications().findByText("Overrides saved")).toBeInTheDocument();
    expect(requests("PATCH", ONE_MODEL).map((r) => r.headers.get("if-match"))).toEqual(['"1"']);
    expect(requests("PATCH", ONE_MODEL).map((r) => r.body)).toEqual([
      { overrides: { display_name: "Sonnet fast", input_modalities: ["text", "image", "pdf"], reasoning: false, structured_output: true, temperature: false } },
    ]);
    expect(await within(s).findByText("Values in use")).toBeInTheDocument();
  });

  it("shows prices entered in euros in the organization's dollars, and edits them in euros", async () => {
    const euros = catalogueModel({
      overrides: { currency: "EUR", input_price: "2.5" },
      effective: { ...catalogueModel().effective, display_name: "Sonnet", input_price: "2.777777778" },
    });
    setUp([euros]);
    on("PATCH", ONE_MODEL, euros);
    const { user } = await renderApp(projectPath("models?model=cm_sonnet"));

    const s = await sheet("Sonnet");
    await within(s).findByText("Values in use");
    expect(s).toHaveTextContent("Input price$2.78 / M tokensoverrideReset to KPMR");
    expect(s).toHaveTextContent("Output price$15.00 / M tokensKPMR");
    await user.click(within(s).getByRole("button", { name: "Edit overrides" }));
    expect(within(s).getByRole("combobox", { name: "Currency" })).toHaveTextContent("EUR");
    expect(within(s).getByRole("spinbutton", { name: "Input price" })).toHaveValue("2.5");
    expect(s).toHaveTextContent("≈ $2.777778 at the ECB rate of 13 Nov 2026");
    await user.type(within(s).getByRole("spinbutton", { name: "Output price" }), "10");
    await user.click(within(s).getByRole("button", { name: "Save overrides" }));

    expect(await notifications().findByText("Overrides saved")).toBeInTheDocument();
    expect(requests("PATCH", ONE_MODEL).map((r) => r.body)).toEqual([{ overrides: { output_price: "10" } }]);
  });

  it("shows every price in the organization's currency, and starts editing in it without pinning KPMR's prices", async () => {
    setUp([sonnet()], undefined, "EUR");
    on("PATCH", ONE_MODEL, sonnet());
    const { user } = await renderApp(projectPath("models?model=cm_sonnet"));

    const s = await sheet("Sonnet");
    await within(s).findByText("Values in use");
    expect(s).toHaveTextContent("Input price€2.25 / M tokens");
    expect(s).toHaveTextContent("Output price€13.50 / M tokensKPMR");
    expect(s).not.toHaveTextContent("$");
    await user.click(within(s).getByRole("button", { name: "Edit overrides" }));
    expect(within(s).getByRole("combobox", { name: "Currency" })).toHaveTextContent("EUR");
    expect(within(s).getByRole("spinbutton", { name: "Output price" })).toHaveValue("13.5");
    expect(s).not.toHaveTextContent("≈");
    await user.clear(within(s).getByRole("textbox", { name: "Display name" }));
    await user.type(within(s).getByRole("textbox", { name: "Display name" }), "Sonnet fast");
    await user.click(within(s).getByRole("button", { name: "Save overrides" }));

    expect(await notifications().findByText("Overrides saved")).toBeInTheDocument();
    expect(requests("PATCH", ONE_MODEL).map((r) => r.body)).toEqual([{ overrides: { display_name: "Sonnet fast" } }]);
  });

  it("says when prices entered in a currency have no exchange rate", async () => {
    const francs = catalogueModel({
      overrides: { currency: "CHF", input_price: "2" },
      effective: { ...catalogueModel().effective, display_name: "Sonnet", input_price: null },
    });
    setUp([francs]);
    await renderApp(projectPath("models?model=cm_sonnet"));

    const s = await sheet("Sonnet");
    await within(s).findByText("Values in use");
    expect(s).toHaveTextContent("Input priceCHF 2.00 / M tokens (no exchange rate)override");
  });

  it("turns the prices into the currency picked, and saves them all in it", async () => {
    setUp();
    on("PATCH", ONE_MODEL, sonnet());
    const { user } = await renderApp(projectPath("models?model=cm_sonnet"));

    const s = await sheet("Sonnet");
    await user.click(await within(s).findByRole("button", { name: "Edit overrides" }));
    await user.click(within(s).getByRole("combobox", { name: "Currency" }));
    await user.click(await screen.findByRole("option", { name: /^GBP/ }));
    expect(within(s).getByRole("spinbutton", { name: "Input price" })).toHaveValue("1.875");
    await user.click(within(s).getByRole("button", { name: "Save overrides" }));

    expect(await notifications().findByText("Overrides saved")).toBeInTheDocument();
    expect(requests("PATCH", ONE_MODEL).map((r) => r.body)).toEqual([
      {
        overrides: {
          currency: "GBP",
          input_price: "1.875",
          output_price: "11.25",
          cache_read_price: "0.225",
          cache_write_price: null,
          cache_write_1h_price: null,
        },
      },
    ]);
  });

  it("offers only dollars for prices on an install without exchange rates", async () => {
    setUp();
    on("GET", "me/exchange-rates", exchangeRates({}, true));
    const { user } = await renderApp(projectPath("models?model=cm_sonnet"));

    const s = await sheet("Sonnet");
    await user.click(await within(s).findByRole("button", { name: "Edit overrides" }));
    expect(within(s).getByRole("spinbutton", { name: "Input price" })).toBeInTheDocument();
    expect(within(s).queryByRole("combobox", { name: "Currency" })).not.toBeInTheDocument();
  });

  it("shows and changes whether the model accepts a forced tool choice", async () => {
    const opus = catalogueModel({ effective: { ...catalogueModel().effective, forced_tool_choice: false } });
    setUp([opus]);
    on("PATCH", ONE_MODEL, opus);
    const { user } = await renderApp(projectPath("models?model=cm_sonnet"));

    const s = await sheet("Claude Sonnet 4.5");
    expect(await within(s).findByText("Values in use")).toBeInTheDocument();
    expect(s).toHaveTextContent("Forced tool choiceNoKPMR");
    await user.click(within(s).getByRole("button", { name: "Edit overrides" }));
    const forced = within(s).getByRole("switch", { name: "Accepts a forced tool choice" });
    expect(forced).not.toBeChecked();
    await user.click(forced);
    await user.click(within(s).getByRole("button", { name: "Save overrides" }));

    expect(await notifications().findByText("Overrides saved")).toBeInTheDocument();
    expect(requests("PATCH", ONE_MODEL).map((r) => r.body)).toEqual([{ overrides: { forced_tool_choice: true } }]);
  });

  it("shows and changes whether an Anthropic model checks where replayed thinking came from", async () => {
    const opus = catalogueModel({ effective: { ...catalogueModel().effective, thinking_binding: true } });
    setUp([opus]);
    on("PATCH", ONE_MODEL, opus);
    const { user } = await renderApp(projectPath("models?model=cm_sonnet"));

    const s = await sheet("Claude Sonnet 4.5");
    expect(await within(s).findByText("Values in use")).toBeInTheDocument();
    expect(s).toHaveTextContent("Thinking bindingYesKPMR");
    await user.click(within(s).getByRole("button", { name: "Edit overrides" }));
    const binding = within(s).getByRole("switch", { name: "Thinking binding" });
    expect(binding).toBeChecked();
    await user.click(binding);
    await user.click(within(s).getByRole("button", { name: "Save overrides" }));

    expect(await notifications().findByText("Overrides saved")).toBeInTheDocument();
    expect(requests("PATCH", ONE_MODEL).map((r) => r.body)).toEqual([{ overrides: { thinking_binding: false } }]);
  });

  it("sends a deployment's name as the provider model ID, without spaces", async () => {
    setUp();
    on("PATCH", ONE_MODEL, sonnet());
    const { user } = await renderApp(projectPath("models?model=cm_sonnet"));

    const s = await sheet("Sonnet");
    await user.click(await within(s).findByRole("button", { name: "Edit overrides" }));
    const id = within(s).getByRole("textbox", { name: "Provider model ID" });
    await user.type(id, "sonnet prod");
    await hoverReason(user, within(s).getByRole("button", { name: "Save overrides" }), "The provider model ID can't contain spaces.");
    await user.clear(id);
    await user.type(id, "sonnet-prod");
    await user.click(within(s).getByRole("button", { name: "Save overrides" }));

    expect(await notifications().findByText("Overrides saved")).toBeInTheDocument();
    expect(requests("PATCH", ONE_MODEL).map((r) => r.body)).toEqual([{ overrides: { upstream_model: "sonnet-prod" } }]);
  });

  it("explains values that can't be saved and cancels the edit", async () => {
    setUp();
    const { user } = await renderApp(projectPath("models?model=cm_sonnet"));

    const s = await sheet("Sonnet");
    await user.click(await within(s).findByRole("button", { name: "Edit overrides" }));
    const context = within(s).getByRole("spinbutton", { name: "Context" });
    await user.clear(context);
    await user.type(context, "1.5");
    await hoverReason(user, within(s).getByRole("button", { name: "Save overrides" }), "Limits and the timeout are whole numbers.");
    await user.clear(context);
    const price = within(s).getByRole("spinbutton", { name: "Output price" });
    await user.clear(price);
    await user.type(price, "2.");
    await hoverReason(user, within(s).getByRole("button", { name: "Save overrides" }), "Prices are decimal amounts, like 3.00.");
    await user.click(within(s).getByRole("button", { name: "Cancel" }));
    expect(await within(s).findByText("Values in use")).toBeInTheDocument();
    expect(requests("PATCH", ONE_MODEL)).toHaveLength(0);
  });

  it("resets one field to KPMR", async () => {
    setUp();
    on("PATCH", ONE_MODEL, catalogueModel());
    const { user } = await renderApp(projectPath("models?model=cm_sonnet"));

    const s = await sheet("Sonnet");
    await within(s).findByText("Values in use");
    await user.click(within(s).getAllByRole("button", { name: "Reset to KPMR" })[1] as HTMLElement);
    expect(await notifications().findByText("Input price reset to KPMR")).toBeInTheDocument();
    expect(requests("PATCH", ONE_MODEL).map((r) => r.body)).toEqual([{ overrides: { input_price: null } }]);
  });

  it("shows only the reset in flight as busy", async () => {
    setUp();
    let answer: (m: unknown) => void = () => undefined;
    on("PATCH", ONE_MODEL, () => new Promise((resolve) => (answer = resolve)));
    const { user } = await renderApp(projectPath("models?model=cm_sonnet"));

    const s = await sheet("Sonnet");
    await within(s).findByText("Values in use");
    const [name, price] = within(s).getAllByRole("button", { name: "Reset to KPMR" });
    await user.click(price as HTMLElement);
    await waitFor(() => expect(price).toHaveAttribute("aria-busy", "true"));
    expect(name).not.toHaveAttribute("aria-busy");
    answer(catalogueModel());
    expect(await notifications().findByText("Input price reset to KPMR")).toBeInTheDocument();
  });

  it("shows a model of another provider by its id, with only the format the gateway sends it as", async () => {
    setUp([
      catalogueModel({
        id: "cm_acme",
        provider: "acme",
        model_id: "acme-large",
        egress_dialect: "openai_chat",
        effective: { ...catalogueModel().effective, display_name: null, input_modalities: ["text", "file"] },
      }),
    ]);
    const { user } = await renderApp(projectPath("models?model=cm_acme"));

    const s = await sheet("acme-large");
    expect(await within(s).findByText("Values in use")).toBeInTheDocument();
    expect(s).toHaveTextContent("Text, file");
    await user.click(within(s).getByRole("button", { name: "Edit overrides" }));
    await user.click(within(s).getByRole("combobox", { name: "Sends as" }));
    expect((await screen.findAllByRole("option")).map((o) => o.textContent)).toEqual(["OpenAI Chat Completions"]);
  });

  it("keeps the thinking setting of another provider's model that the gateway sends as Anthropic Messages", async () => {
    const model = catalogueModel({
      id: "cm_acme",
      provider: "acme",
      model_id: "acme-claude",
      egress_dialect: "anthropic_messages",
      effective: { ...catalogueModel().effective, display_name: null, adaptive_thinking: true, egress_dialect: null },
    });
    setUp([model]);
    on("PATCH", ONE_MODEL, model);
    const { user } = await renderApp(projectPath("models?model=cm_acme"));

    const s = await sheet("acme-claude");
    await user.click(await within(s).findByRole("button", { name: "Edit overrides" }));
    expect(within(s).getByRole("switch", { name: "Adaptive thinking" })).toBeChecked();
    await user.type(within(s).getByRole("textbox", { name: "Display name" }), "Acme Claude");
    await user.click(within(s).getByRole("button", { name: "Save overrides" }));

    expect(await notifications().findByText("Overrides saved")).toBeInTheDocument();
    expect(requests("PATCH", ONE_MODEL).map((r) => r.body)).toEqual([{ overrides: { display_name: "Acme Claude" } }]);
  });

  it("offers a Mistral model only the formats Mistral speaks", async () => {
    setUp([
      catalogueModel({
        id: "cm_small",
        provider: "mistral",
        model_id: "mistral-small-latest",
        egress_dialect: "openai_chat",
        effective: { ...catalogueModel().effective, display_name: null },
      }),
    ]);
    const { user } = await renderApp(projectPath("models?model=cm_small"));

    const s = await sheet("mistral-small-latest");
    expect(await within(s).findByText("Values in use")).toBeInTheDocument();
    await user.click(within(s).getByRole("button", { name: "Edit overrides" }));
    await user.click(within(s).getByRole("combobox", { name: "Sends as" }));
    expect((await screen.findAllByRole("option")).map((o) => o.textContent)).toEqual(["OpenAI Chat Completions", "OpenAI Embeddings"]);
  });

  it("names a media model's format in the editor and leaves it alone when nothing changed", async () => {
    const model = catalogueModel({
      id: "cm_tts",
      provider: "openai",
      model_id: "tts-1",
      egress_dialect: "openai_speech",
      effective: { ...catalogueModel().effective, display_name: "TTS-1", input_modalities: ["text"], output_modalities: ["audio"], egress_dialect: null },
    });
    setUp([model]);
    on("PATCH", ONE_MODEL, model);
    const { user } = await renderApp(projectPath("models?model=cm_tts"));

    const s = await sheet("TTS-1");
    expect(await within(s).findByText("Values in use")).toBeInTheDocument();
    expect(s).toHaveTextContent("Sends asOpenAI SpeechKaeso");
    await user.click(within(s).getByRole("button", { name: "Edit overrides" }));
    expect(within(s).getByRole("combobox", { name: "Sends as" })).toHaveTextContent("OpenAI Speech");
    await user.type(within(s).getByRole("textbox", { name: "Display name" }), " HD");
    await user.click(within(s).getByRole("button", { name: "Save overrides" }));
    expect(await notifications().findByText("Overrides saved")).toBeInTheDocument();
    expect(requests("PATCH", ONE_MODEL).map((r) => r.body)).toEqual([{ overrides: { display_name: "TTS-1 HD" } }]);
  });

  it("says when someone else changed the model meanwhile, and reloads it", async () => {
    setUp();
    on("PATCH", ONE_MODEL, apiError(412, "conflict", "This catalogue model was changed since you loaded it; reload it and try again."));
    const { user } = await renderApp(projectPath("models?model=cm_sonnet"));

    const s = await sheet("Sonnet");
    await user.click(await within(s).findByRole("button", { name: "Edit overrides" }));
    const name = within(s).getByRole("textbox", { name: "Display name" });
    await user.clear(name);
    await user.type(name, "Sonnet fast");
    const loads = requests("GET", ONE_MODEL).length;
    await user.click(within(s).getByRole("button", { name: "Save overrides" }));

    const toasts = notifications();
    expect(await toasts.findByText("This catalogue model was changed since you loaded it; reload it and try again.")).toBeInTheDocument();
    expect(toasts.getByText("The latest version is loaded now.")).toBeInTheDocument();
    await waitFor(() => expect(requests("GET", ONE_MODEL).length).toBeGreaterThan(loads));
    expect(await within(s).findByRole("button", { name: "Edit overrides" })).toBeInTheDocument();
    expect(within(s).queryByRole("button", { name: "Save overrides" })).not.toBeInTheDocument();
  });

  it("keeps the edit and the removal open when they are refused for another reason", async () => {
    setUp();
    on("PATCH", ONE_MODEL, apiError(400, "invalid_request", "`overrides.display_name` is too long.", { param: "overrides.display_name" }));
    on("DELETE", ONE_MODEL, apiError(409, "conflict", "An alias still names this model; remove the alias first."));
    const { user } = await renderApp(projectPath("models?model=cm_sonnet"));

    const s = await sheet("Sonnet");
    await user.click(await within(s).findByRole("button", { name: "Edit overrides" }));
    const name = within(s).getByRole("textbox", { name: "Display name" });
    await user.clear(name);
    await user.type(name, "Sonnet fast");
    await user.click(within(s).getByRole("button", { name: "Save overrides" }));
    expect((await notifications().findByText("overrides.display_name", { selector: "code" })).parentElement).toHaveTextContent(
      /^overrides\.display_name is too long\.$/,
    );
    expect(within(s).getByRole("button", { name: "Save overrides" })).toBeInTheDocument();
    await user.click(within(s).getByRole("button", { name: "Cancel" }));

    await user.click(await within(s).findByRole("button", { name: "Model actions" }));
    await user.click(await screen.findByRole("menuitem", { name: "Remove from catalogue" }));
    const confirm = await screen.findByRole("alertdialog", { name: "Remove Sonnet?" });
    await user.click(within(confirm).getByRole("button", { name: "Remove from catalogue" }));
    expect(await notifications().findByText("An alias still names this model; remove the alias first.")).toBeInTheDocument();
    expect(screen.getByRole("alertdialog", { name: "Remove Sonnet?" })).toBe(confirm);
    await user.click(within(confirm).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("alertdialog", { name: "Remove Sonnet?" })).not.toBeInTheDocument());
    expect(screen.getByRole("dialog", { name: "Sonnet" })).toBeInTheDocument();
  });

  it("closes the removal when the model changed meanwhile", async () => {
    setUp();
    on("DELETE", ONE_MODEL, apiError(412, "conflict", "This catalogue model was changed since you loaded it; reload it and try again."));
    const { user } = await renderApp(projectPath("models?model=cm_sonnet"));

    const s = await sheet("Sonnet");
    await user.click(await within(s).findByRole("button", { name: "Model actions" }));
    await user.click(await screen.findByRole("menuitem", { name: "Remove from catalogue" }));
    const confirm = await screen.findByRole("alertdialog", { name: "Remove Sonnet?" });
    await user.click(within(confirm).getByRole("button", { name: "Remove from catalogue" }));
    expect(await notifications().findByText("This catalogue model was changed since you loaded it; reload it and try again.")).toBeInTheDocument();
    await waitFor(() => expect(screen.queryByRole("alertdialog", { name: "Remove Sonnet?" })).not.toBeInTheDocument());
    expect(screen.getByRole("dialog", { name: "Sonnet" })).toBeInTheDocument();
  });

  it("removes the model from the catalogue", async () => {
    setUp();
    queryClient.setQueryData(PLAYGROUND_MODELS, []);
    on("DELETE", ONE_MODEL, () => undefined);
    const { user, router } = await renderApp(projectPath("models?model=cm_sonnet"));

    const s = await sheet("Sonnet");
    await user.click(await within(s).findByRole("button", { name: "Model actions" }));
    await user.click(await screen.findByRole("menuitem", { name: "Remove from catalogue" }));
    const confirm = await screen.findByRole("alertdialog", { name: "Remove Sonnet?" });
    expect(within(confirm).getByText("Requests naming it are refused, and aliases and model lists that name it lose it.")).toBeInTheDocument();
    await user.click(within(confirm).getByRole("button", { name: "Remove from catalogue" }));
    expect(await notifications().findByText("Model removed from the catalogue")).toBeInTheDocument();
    expect(requests("DELETE", ONE_MODEL).map((r) => [r.params.model, r.headers.get("if-match")])).toEqual([["cm_sonnet", '"1"']]);
    await waitFor(() => expect(router.state.location.search).toEqual({}));
    expect(queryClient.getQueryState(PLAYGROUND_MODELS)?.isInvalidated).toBe(true);
  });

  it("locks the overrides and removal without Manage models", async () => {
    setUp([sonnet()], without("models.manage"));
    const { user } = await renderApp(projectPath("models?model=cm_sonnet"));

    const s = await sheet("Sonnet");
    const edit = await within(s).findByRole("button", { name: "Edit overrides" });
    expect(edit).toHaveAttribute("aria-disabled", "true");
    await hoverReason(user, edit, /You need Manage models/);
    expect(within(s).getByRole("button", { name: "Model actions" })).toHaveAttribute("aria-disabled", "true");
    expect(within(s).queryByRole("button", { name: "Reset to KPMR" })).not.toBeInTheDocument();
  });

  it("opens the model's requests and history, and each alias's route editor", async () => {
    signedIn();
    projectData({ aliases: [alias({ id: "al_fast", name: "fast" })] });
    modelsApi({ models: [sonnet()] });
    const { user, router } = await renderApp(projectPath("models?model=cm_sonnet"));
    const s = await sheet("Sonnet");
    const base = `/orgs/${ORG}/projects/${PROJECT}`;
    expect(await within(s).findByRole("link", { name: "fast" })).toHaveAttribute("href", `${base}/models/aliases/al_fast`);
    expect(within(s).queryByRole("link", { name: "default" })).not.toBeInTheDocument();
    expect(s).toHaveTextContent("Aliasesfast, default");
    expect(within(s).getByRole("link", { name: "History" })).toHaveAttribute("href", `${base}/audit-log?target=cm_sonnet`);
    await user.click(within(s).getByRole("link", { name: "See requests" }));
    await waitFor(() => expect(router.state.location.pathname).toBe(`${base}/logs`));
    expect(router.state.location.search).toEqual({ model: "claude-sonnet-4-5", provider: "anthropic" });
  });
});
