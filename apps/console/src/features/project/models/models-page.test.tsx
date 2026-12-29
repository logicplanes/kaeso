import { act, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { ORG, PROJECT, signedIn, without } from "~/test/fixtures";
import { hoverReason, notifications } from "~/test/fixtures/org";
import { alias, catalogueModel, modelsApi, projectData, projectPath } from "~/test/fixtures/project";
import { apiError, on, requests } from "~/test/network";
import { asPhone } from "~/test/phone";
import { renderApp } from "~/test/render";
import { queryClient } from "~/query";

const cells = () => screen.getAllByRole("gridcell").map((c) => c.textContent);

const catalogue = () => [
  catalogueModel({ aliases: ["fast", "default", "cheap"], overrides: { input_price: "2.5", output_price: null, timeout_seconds: 60 } }),
  catalogueModel({
    id: "cm_haiku",
    model_id: "claude-haiku-4-5",
    listed: false,
    delisted_at: "2026-09-01T00:00:00Z",
    effective: {
      display_name: "claude-haiku-4-5",
      input_modalities: ["text", "pdf"],
      output_modalities: ["text"],
      context_limit: 1_500_000,
      output_limit: 8000,
      input_price: "1",
      output_price: "5",
      cache_read_price: "0.1",
      cache_write_price: "1.25",
      tool_call: false,
      reasoning: false,
      release_date: "2025-10-15",
    },
  }),
  catalogueModel({
    id: "cm_embed",
    provider: "openai",
    model_id: "text-embedding-3",
    egress_dialect: "openai_embeddings",
    custom: true,
    effective: {
      display_name: null,
      input_modalities: ["text"],
      output_modalities: ["embedding"],
      context_limit: null,
      input_price: "0.13",
      output_price: "0",
      cache_read_price: "0.01",
    },
  }),
  catalogueModel({
    id: "cm_gpt",
    provider: "openai",
    model_id: "gpt-5",
    egress_dialect: "openai_responses",
    effective: { display_name: "GPT-5", structured_output: true, input_price: null, output_price: null, cache_write_price: "2", release_date: "2025-08-07" },
  }),
];

function setUp(rights?: string[]) {
  signedIn(rights ? { projectRights: rights } : {});
  projectData({ aliases: [alias()] });
  modelsApi({ models: catalogue() });
}

const rowsOf = (group: string) => {
  const all = cells();
  const start = all.findIndex((c) => c?.startsWith(group));
  const rest = all.slice(start + 1);
  const end = rest.findIndex((c) => /^(Anthropic|OpenAI)\d+$/.test(c ?? ""));
  return (end < 0 ? rest : rest.slice(0, end)).map((c) => c?.split(/No longer|Overridden|Custom|200K|1\.5M|—|\$/)[0]);
};

describe("ModelsPage", () => {
  it("groups the catalogue by provider with each model's flags, aliases, context and price", async () => {
    setUp();
    await renderApp(projectPath("models"));

    expect(await screen.findByText("gpt-5")).toBeInTheDocument();
    expect(cells()).toEqual([
      "Anthropic2",
      "claude-haiku-4-5No longer listed1.5M$1 / $5Oct 2025",
      "Claude Sonnet 4.5claude-sonnet-4-5Overridden 1200K$3 / $15Sep 2025",
      "OpenAI2",
      "GPT-5gpt-5——Aug 2025",
      "text-embedding-3Custom—$0.13—",
    ]);
    expect(screen.getByRole("tab", { name: /Catalogue/ })).toHaveTextContent("4");
    expect(await screen.findByRole("tab", { name: /Aliases/ })).toHaveTextContent("1");
  });

  it("shows a missing price as a dash", async () => {
    signedIn();
    projectData();
    const base = catalogueModel().effective;
    modelsApi({
      models: [
        catalogueModel({ effective: { ...base, display_name: null, input_price: null, output_price: "5", release_date: null } }),
        catalogueModel({
          id: "cm_opus",
          model_id: "claude-opus-4-1",
          egress_dialect: "bedrock_invoke",
          effective: { ...base, display_name: null, release_date: null },
        }),
      ],
    });
    await renderApp(projectPath("models"));

    await screen.findByText("claude-opus-4-1");
    expect(cells()).toEqual(["Anthropic2", "claude-opus-4-1200K$3 / $15—", "claude-sonnet-4-5200K— / $5—"]);
  });

  it("explains each price with its cache prices", async () => {
    setUp();
    const { user } = await renderApp(projectPath("models"));

    await hoverReason(user, await screen.findByText("$3 / $15"), "Per million input / output tokens");
    await hoverReason(user, screen.getByText("$1 / $5"), /^Per million input \/ output tokens; cache read \$0\.10, cache write \$1\.25$/);
    await hoverReason(user, screen.getByText("$0.13"), /^Per million input tokens; cache read \$0\.01$/);
    const gpt = screen.getByRole("gridcell", { name: /gpt-5/ });
    await hoverReason(user, within(gpt).getAllByText("—")[1] as HTMLElement, /cache write \$2\.00$/);
  });

  it("names each context size as the context window, in tokens", async () => {
    setUp();
    const { user } = await renderApp(projectPath("models"));

    await hoverReason(user, (await screen.findAllByText("200K"))[0] as HTMLElement, "Context window: 200,000 tokens");
  });

  it("sorts each provider's models by price or newest release", async () => {
    setUp();
    const { user, router } = await renderApp(projectPath("models?sort=price"));

    await screen.findByText("gpt-5");
    expect(rowsOf("OpenAI")).toEqual(["text-embedding-3", "GPT-5gpt-5"]);
    await user.click(screen.getByRole("combobox", { name: "Sort" }));
    await user.click(await screen.findByRole("option", { name: "Newest release" }));
    await waitFor(() => expect(router.state.location.search).toEqual({ sort: "release" }));
    expect(rowsOf("OpenAI")).toEqual(["GPT-5gpt-5", "text-embedding-3"]);
    expect(rowsOf("Anthropic")).toEqual(["claude-haiku-4-5", "Claude Sonnet 4.5claude-sonnet-4-5"]);
    await user.click(screen.getByRole("combobox", { name: "Sort" }));
    await user.click(await screen.findByRole("option", { name: "Model id" }));
    await waitFor(() => expect(router.state.location.search).toEqual({}));
  });

  it("orders models with the same price or release by their id, and models without a price or a release last", async () => {
    signedIn();
    projectData();
    const model = (id: string, release: string | null, price?: null) =>
      catalogueModel({
        id: `cm_${id}`,
        model_id: id,
        effective: { ...catalogueModel().effective, display_name: null, release_date: release, ...(price === null ? { input_price: null } : {}) },
      });
    modelsApi({
      models: [
        model("claude-3-haiku", "2024-03-07", null),
        model("claude-sonnet-4-5", "2025-09-29"),
        model("claude-haiku-4-5", null),
        model("claude-opus-4-1", "2025-09-29"),
      ],
    });
    const { user } = await renderApp(projectPath("models?sort=price"));

    await screen.findByText("claude-opus-4-1");
    expect(rowsOf("Anthropic")).toEqual(["claude-haiku-4-5", "claude-opus-4-1", "claude-sonnet-4-5", "claude-3-haiku"]);
    await user.click(screen.getByRole("combobox", { name: "Sort" }));
    await user.click(await screen.findByRole("option", { name: "Newest release" }));
    await waitFor(() => expect(rowsOf("Anthropic")).toEqual(["claude-opus-4-1", "claude-sonnet-4-5", "claude-3-haiku", "claude-haiku-4-5"]));
  });

  it("on a phone, says when a model came out where the list is ordered by it", async () => {
    asPhone();
    setUp();
    await renderApp(projectPath("models?sort=release"));
    expect(await screen.findByText("Aug 2025")).toBeInTheDocument();
  });

  it("on a phone, gathers the filters under one Filters button that counts them, and shows those set as chips a tap takes away", async () => {
    asPhone();
    setUp();
    const { user, router } = await renderApp(projectPath("models"));

    await screen.findByRole("gridcell", { name: /claude-haiku-4-5/ });
    expect(screen.queryByRole("combobox", { name: "Provider" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Filters" }));
    const panel = await screen.findByRole("dialog", { name: "Filters" });
    await user.click(within(panel).getByRole("button", { name: "Only overridden" }));
    await waitFor(() => expect(router.state.location.search).toEqual({ overridden: true }));
    await user.click(within(panel).getByRole("combobox", { name: "Status" }));
    await user.click(await screen.findByRole("option", { name: "Deprecated" }));
    await waitFor(() => expect(router.state.location.search).toEqual({ overridden: true, status: "deprecated" }));
    expect(within(panel).getByRole("combobox", { name: "Provider" })).toHaveTextContent("All providers");
    // The order hides nothing, so it isn't counted.
    await user.click(within(panel).getByRole("combobox", { name: "Sort" }));
    await user.click(await screen.findByRole("option", { name: "Input price" }));
    await waitFor(() => expect(router.state.location.search).toMatchObject({ sort: "price" }));
    await user.keyboard("{Escape}");
    expect(await screen.findByRole("button", { name: "Filters · 2" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Remove the Status filter" }));
    await user.click(screen.getByRole("button", { name: "Remove the Only overridden filter" }));
    await waitFor(() => expect(router.state.location.search).toEqual({ sort: "price" }));
    expect(screen.getByRole("button", { name: "Filters" })).toBeInTheDocument();
  });

  it("on a phone, takes away a provider and a capability from the address too", async () => {
    asPhone();
    setUp();
    const { user, router } = await renderApp(projectPath("models?provider=anthropic&cap=tools"));
    await user.click(await screen.findByRole("button", { name: "Remove the Provider filter" }));
    await user.click(screen.getByRole("button", { name: "Remove the Capability filter" }));
    await waitFor(() => expect(router.state.location.search).toEqual({}));
  });

  it("on a phone, checks the models' availability from the bar, where the one thing to do has its own button", async () => {
    asPhone();
    setUp();
    on("POST", "orgs/:org/projects/:project/models/check", { checked: 0, unavailable: 0, failed: [] });
    const { user } = await renderApp(projectPath("models"));
    await screen.findByRole("gridcell", { name: /claude-haiku-4-5/ });
    expect(screen.queryByRole("button", { name: "More actions" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Check availability" }));
    await waitFor(() => expect(requests("POST", "orgs/:org/projects/:project/models/check")).toHaveLength(1));
  });

  it("filters by provider, capability and overrides in the URL", async () => {
    setUp();
    const { user, router } = await renderApp(projectPath("models"));

    await screen.findByText("gpt-5");
    const provider = screen.getByRole("combobox", { name: "Provider" });
    expect(provider).toHaveTextContent("All providers");
    await user.click(provider);
    await user.click(await screen.findByRole("option", { name: /^OpenAI/ }));
    await waitFor(() => expect(router.state.location.search).toEqual({ provider: "openai" }));
    expect(screen.queryByText("claude-haiku-4-5")).not.toBeInTheDocument();
    expect(provider).toHaveTextContent("OpenAI");
    await user.click(provider);
    await user.click(await screen.findByRole("option", { name: "All providers" }));
    await waitFor(() => expect(router.state.location.search).toEqual({}));

    await user.click(screen.getByRole("combobox", { name: "Capability" }));
    await user.click(await screen.findByRole("option", { name: "PDF input" }));
    await waitFor(() => expect(router.state.location.search).toEqual({ cap: "pdf" }));
    expect(rowsOf("Anthropic")).toEqual(["claude-haiku-4-5"]);
    await user.click(screen.getByRole("combobox", { name: "Capability" }));
    await user.click(await screen.findByRole("option", { name: "Any capability" }));
    await waitFor(() => expect(router.state.location.search).toEqual({}));

    await user.click(screen.getByRole("button", { name: "Only overridden" }));
    await waitFor(() => expect(router.state.location.search).toEqual({ overridden: true }));
    expect(cells()).toHaveLength(2);
    expect(screen.getByText("claude-sonnet-4-5")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Only overridden" }));
    await waitFor(() => expect(router.state.location.search).toEqual({}));
  });

  it("narrows the catalogue to the models with each badge", async () => {
    signedIn();
    projectData();
    modelsApi({
      models: [
        catalogueModel({ availability: "unavailable" }),
        catalogueModel({ id: "cm_old", model_id: "claude-3-haiku", deprecated: true }),
        catalogueModel({ id: "cm_gone", model_id: "claude-2", listed: false }),
        catalogueModel({ id: "cm_own", model_id: "house-model", listed: false, custom: true }),
      ],
    });
    const { user, router } = await renderApp(projectPath("models"));

    await screen.findByText("claude-2");
    const status = screen.getByRole("combobox", { name: "Status" });
    for (const [option, value, models] of [
      ["Unavailable", "unavailable", ["claude-sonnet-4-5"]],
      ["Deprecated", "deprecated", ["claude-3-haiku"]],
      ["No longer listed", "delisted", ["claude-2"]],
    ] as const) {
      await user.click(status);
      await user.click(await screen.findByRole("option", { name: option }));
      await waitFor(() => expect(router.state.location.search).toEqual({ status: value }));
      await waitFor(() => expect(["claude-sonnet-4-5", "claude-3-haiku", "claude-2"].filter((m) => screen.queryByText(m))).toEqual(models));
    }
    expect(screen.queryByText("house-model"), "a custom model is never no longer listed").not.toBeInTheDocument();
    await user.click(status);
    await user.click(await screen.findByRole("option", { name: "Any status" }));
    await waitFor(() => expect(router.state.location.search).toEqual({}));
  });

  it("says when no model matches the filters and clears them", async () => {
    setUp();
    const { user, router } = await renderApp(projectPath("models?provider=openai&cap=vision&status=deprecated&overridden=true"));

    expect(await screen.findByText("No models match these filters")).toBeInTheDocument();
    expect(screen.getByText("Clear the filters to see the whole catalogue.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Clear filters" }));
    await waitFor(() => expect(router.state.location.search).toEqual({}));
    expect(await screen.findByText("gpt-5")).toBeInTheDocument();
  });

  it("says the catalogue couldn't load instead of calling it empty", async () => {
    signedIn();
    projectData();
    modelsApi();
    on("GET", "orgs/:org/projects/:project/models", apiError(503, "unavailable", "Kaeso can't reach its database right now; try again shortly."));
    await renderApp(projectPath("models"));

    expect(await screen.findByText("The catalogue couldn't load")).toBeInTheDocument();
    expect(screen.queryByText("No models yet")).not.toBeInTheDocument();
  });

  it("offers to add the first models to an empty catalogue", async () => {
    signedIn();
    projectData();
    modelsApi();
    const { user } = await renderApp(projectPath("models"));

    expect(await screen.findByText("No models yet")).toBeInTheDocument();
    expect(screen.getByText("Apps may call only the models listed here, each with its provider and price.")).toBeInTheDocument();
    const add = screen.getAllByRole("button", { name: "Add models" });
    expect(add).toHaveLength(1);
    await user.click(add[0] as HTMLElement);
    expect(await screen.findByRole("dialog", { name: /Add models/ })).toBeInTheDocument();
  });

  it("opens the add dialog from the header and from ?add=true", async () => {
    setUp();
    const { user } = await renderApp(projectPath("models?add=true"));

    const dialog = await screen.findByRole("dialog", { name: /Add models/ });
    await user.click(within(dialog).getByRole("button", { name: "Close" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: /Add models/ })).not.toBeInTheDocument());
    await user.click(screen.getByRole("button", { name: "Add models" }));
    expect(await screen.findByRole("dialog", { name: /Add models/ })).toBeInTheDocument();
  });

  it("opens a model's sheet from its row and closes it", async () => {
    setUp();
    const { user, router } = await renderApp(projectPath("models"));

    await user.click(await screen.findByRole("gridcell", { name: /claude-sonnet-4-5/ }));
    await waitFor(() => expect(router.state.location.search).toEqual({ model: "cm_sonnet" }));
    const sheet = await screen.findByRole("dialog", { name: "Claude Sonnet 4.5" });
    await user.click(within(sheet).getByRole("button", { name: "Close" }));
    await waitFor(() => expect(router.state.location.search).toEqual({}));
  });

  it("switches to the aliases tab and back", async () => {
    setUp();
    const { user, router } = await renderApp(projectPath("models?provider=openai"));

    await screen.findByText("gpt-5");
    await user.click(screen.getByRole("tab", { name: /Aliases/ }));
    await waitFor(() => expect(router.state.location.search).toEqual({ tab: "aliases", provider: "openai" }));
    expect(await screen.findByRole("button", { name: "Create alias" })).toBeInTheDocument();
    await user.click(screen.getByRole("tab", { name: /Catalogue/ }));
    await waitFor(() => expect(router.state.location.search).toEqual({ provider: "openai" }));
  });

  it("marks models the provider doesn't serve and KPMR deprecates", async () => {
    signedIn();
    projectData();
    modelsApi({
      models: [
        catalogueModel({ availability: "unavailable", availability_checked_at: "2026-10-17T08:00:00Z" }),
        catalogueModel({ id: "cm_old", model_id: "claude-3-haiku", deprecated: true, availability: "available" }),
      ],
    });
    await renderApp(projectPath("models"));

    await screen.findByText("claude-3-haiku");
    expect(cells()).toEqual([
      "Anthropic2",
      "Claude Sonnet 4.5claude-3-haikuDeprecated200K$3 / $15Sep 2025",
      "Claude Sonnet 4.5claude-sonnet-4-5Unavailable200K$3 / $15Sep 2025",
    ]);
  });

  it("on a phone, says a model's name over its id at the left and at the right what needs attention, else its price, or its release where that is the order", async () => {
    asPhone();
    signedIn();
    projectData();
    modelsApi({
      models: [
        catalogueModel(),
        catalogueModel({ id: "cm_old", model_id: "claude-3-haiku", deprecated: true }),
        catalogueModel({ id: "cm_gone", model_id: "claude-2", availability: "unavailable", availability_checked_at: "2026-10-17T08:00:00Z" }),
      ],
    });
    await renderApp(projectPath("models"));

    await screen.findByText("claude-3-haiku");
    expect(screen.getByRole("gridcell", { name: /claude-3-haiku/ })).toHaveTextContent("Deprecated");
    expect(screen.getByRole("gridcell", { name: /claude-2/ })).toHaveTextContent("Unavailable");
    expect(screen.getByRole("gridcell", { name: /claude-sonnet-4-5/ })).toHaveTextContent(/^Claude Sonnet 4\.5claude-sonnet-4-5.*\$3 \/ \$15 per 1M$/);
    vi.unstubAllGlobals();
  });

  it("on a phone, says that a free model is free instead of two zeros", async () => {
    asPhone();
    signedIn();
    projectData();
    const effective = { ...catalogueModel().effective, input_price: "0", output_price: "0", cache_read_price: null, cache_write_price: null };
    modelsApi({ models: [catalogueModel({ model_id: "glm-flash-free", effective })] });
    await renderApp(projectPath("models"));
    expect(await screen.findByRole("gridcell", { name: /glm-flash-free/ })).toHaveTextContent(/Free$/);
    vi.unstubAllGlobals();
  });

  it("shows a model without a name of its own in the ids' typeface, on a phone and in its sheet too", async () => {
    asPhone();
    signedIn();
    projectData();
    const nameless = catalogueModel({ id: "cm_tts", model_id: "tts-1", effective: { ...catalogueModel().effective, display_name: null } });
    modelsApi({ models: [catalogueModel(), nameless] });
    on("GET", "orgs/:org/projects/:project/models/:model", nameless);
    const { user } = await renderApp(projectPath("models"));

    const id = await screen.findByText("tts-1");
    expect(id).toHaveClass("mono");
    expect(screen.getByText("Claude Sonnet 4.5")).not.toHaveClass("mono");
    await user.click(id);
    const heading = within(await screen.findByRole("dialog")).findByRole("heading", { name: "tts-1" });
    expect((await heading).querySelector(".mono")).toHaveTextContent("tts-1");
  });

  it("keeps the release column for a model without a release date, so the rows line up", async () => {
    signedIn();
    projectData();
    modelsApi({
      models: [
        catalogueModel(),
        catalogueModel({ id: "cm_tts", model_id: "tts-1", effective: { ...catalogueModel().effective, display_name: null, release_date: null } }),
      ],
    });
    await renderApp(projectPath("models"));

    const undated = await screen.findByRole("gridcell", { name: /tts-1/ });
    const dated = screen.getByRole("gridcell", { name: /claude-sonnet-4-5/ });
    expect(undated.lastElementChild?.className).toBe(dated.lastElementChild?.className);
    expect(undated.lastElementChild).toHaveTextContent(/^—$/);
    expect(dated.lastElementChild).toHaveTextContent("Sep 2025");
  });

  it("checks every model's availability and says what it found", async () => {
    setUp();
    const CHECK = "orgs/:org/projects/:project/models/check";
    const found = catalogue().map((m, i) => ({ ...m, availability: i === 0 ? ("unavailable" as const) : ("available" as const) }));
    on("POST", CHECK, { models: found, failed: [] });
    const playground = ["orgs", ORG, "projects", PROJECT, "playground", "models"];
    queryClient.setQueryData(playground, []);
    const { user, router } = await renderApp(projectPath("models"));

    await screen.findByText("gpt-5");
    await user.click(screen.getByRole("button", { name: "Check availability" }));
    expect(await notifications().findByText("Checked 4 models; 1 unavailable")).toBeInTheDocument();
    expect(requests("POST", CHECK)).toHaveLength(1);
    await user.click(notifications().getByRole("button", { name: "Show them" }));
    await waitFor(() => expect(router.state.location.search).toEqual({ status: "unavailable" }));
    expect(queryClient.getQueryState(playground)?.isInvalidated).toBe(true);

    on("POST", CHECK, { models: found.map((m) => ({ ...m, availability: "available" })), failed: [] });
    await user.click(screen.getByRole("button", { name: "Check availability" }));
    expect(await notifications().findByText("Checked 4 models; all available")).toBeInTheDocument();
  });

  it("names why models could not be checked", async () => {
    setUp();
    const CHECK = "orgs/:org/projects/:project/models/check";
    const failure = (reason: string, provider = "anthropic") => ({
      catalogue_model_id: "cm_sonnet",
      provider,
      model_id: "claude-sonnet-4-5",
      reason,
      message: "Anthropic refused the project's provider key; an org admin can replace it.",
    });
    const { user } = await renderApp(projectPath("models"));
    await screen.findByText("gpt-5");
    for (const [failed, title] of [
      [[failure("key_refused"), failure("key_refused")], "Anthropic refused the project's provider key"],
      [[failure("no_key", "openai")], "No OpenAI key is set up for this project"],
      [[failure("provider_error")], "Anthropic didn't answer; try again shortly"],
      [[failure("inconclusive", "openai")], "OpenAI can't confirm whether it serves the model"],
      [[failure("key_changed")], "The Anthropic key changed during the check; check again"],
    ] as const) {
      on("POST", CHECK, { models: catalogue(), failed });
      await user.click(screen.getByRole("button", { name: "Check availability" }));
      expect(await notifications().findByText(title)).toBeInTheDocument();
    }
    expect(notifications().getByText("2 models could not be checked.")).toBeInTheDocument();
  });

  it("offers no availability check without Manage models", async () => {
    setUp(without("models.manage"));
    await renderApp(projectPath("models"));

    await screen.findByText("gpt-5");
    expect(screen.queryByRole("button", { name: "Check availability" })).not.toBeInTheDocument();
  });

  it("explains why an empty catalogue has nothing to check", async () => {
    signedIn();
    projectData();
    modelsApi();
    const { user } = await renderApp(projectPath("models"));

    expect(await screen.findByText("No models yet")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Check availability" })).not.toBeInTheDocument();
    expect(screen.queryByRole("toolbar", { name: "Filter models" })).not.toBeInTheDocument();
    expect(screen.getByRole("link", { name: /^Read about models/ })).toHaveAttribute("href", "https://docs.kaeso.app/console/models-and-aliases");
    void user;
  });

  it("opens the form when a link asks for it from another tab of the page", async () => {
    signedIn();
    projectData();
    modelsApi();
    const { router } = await renderApp(projectPath("models?tab=aliases"));
    await screen.findByRole("tab", { name: /^Aliases/, selected: true });
    await act(() => router.navigate({ href: projectPath("models?add=true") }));
    expect(await screen.findByRole("dialog", { name: "Add models" })).toBeInTheDocument();
  });

  it("offers no adding without Manage models", async () => {
    signedIn({ projectRights: without("models.manage") });
    projectData();
    modelsApi();
    await renderApp(projectPath("models"));

    expect(await screen.findByText("No models yet")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Add models" })).not.toBeInTheDocument();
  });
});
