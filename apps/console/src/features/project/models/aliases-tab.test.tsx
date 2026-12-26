import { act, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { ORG, OTHER_PROJECT, PROJECT, signedIn, without } from "~/test/fixtures";
import { notifications } from "~/test/fixtures/org";
import type { AliasView } from "~/api/generated/types";
import { alias, catalogueModel, modelRoute, modelsApi, projectData, projectPath } from "~/test/fixtures/project";
import { apiError, on, page, requests } from "~/test/network";
import { renderApp } from "~/test/render";
import { queryClient } from "~/query";
import { asPhone } from "~/test/phone";

const ALIASES = "orgs/:org/projects/:project/aliases";
const PLAYGROUND_MODELS = ["orgs", ORG, "projects", PROJECT, "playground", "models"];
const OTHER_PLAYGROUND_MODELS = ["orgs", ORG, "projects", OTHER_PROJECT, "playground", "models"];
const playgroundReloads = (key: readonly unknown[]) => queryClient.getQueryState(key)?.isInvalidated;
const ONE_ALIAS = "orgs/:org/projects/:project/aliases/:alias";

const UNREADABLE = {
  id: "al_newer",
  name: "private",
  models: [
    { catalogue_model_id: "cm_sonnet", target: "anthropic/claude-sonnet-4-5" },
    { catalogue_model_id: "cm_haiku", target: "anthropic/claude-haiku-4-5" },
  ],
};
const REFUSED = apiError(409, "conflict", "This version of Kaeso can't read the alias `private`, which a newer one saved; update Kaeso to use it.");

const models = () => [
  catalogueModel(),
  catalogueModel({ id: "cm_haiku", model_id: "claude-haiku-4-5", effective: { ...catalogueModel().effective, display_name: "claude-haiku-4-5" } }),
];

const aliases = () => [
  alias(),
  alias({
    id: "al_haiku",
    name: "claude-haiku-4-5",
    route: modelRoute("cm_haiku"),
    models: [{ catalogue_model_id: "cm_haiku", target: "anthropic/claude-haiku-4-5" }],
    shadows_model: true,
  }),
];

function setUp({ rights, list = aliases() }: { rights?: string[]; list?: ReturnType<typeof aliases> } = {}) {
  signedIn(rights ? { projectRights: rights } : {});
  projectData({ aliases: list });
  modelsApi({ models: models() });
}

describe("AliasesTab", () => {
  it("on a phone, leads with the worst that is wrong and counts the rest, which a screen reader hears by name", async () => {
    asPhone();
    setUp({ list: [alias({ models: [{ catalogue_model_id: "cm_gone" }], shadows_model: true, spelled_like: ["Fast"] })] });
    await renderApp(projectPath("models?tab=aliases"));
    const row = within(await screen.findByRole("gridcell", { name: /^fast/ }));
    expect(row.getByText("Model removed")).toBeInTheDocument();
    expect(row.getByText("+2")).toHaveAttribute("aria-hidden", "true");
    expect(row.getByText("Shadows a model, Name clash")).toHaveClass("sr-only");
  });

  it("lists each alias with its route and warns when it shadows a model", async () => {
    setUp();
    const { user } = await renderApp(projectPath("models?tab=aliases"));

    const fast = await screen.findByRole("gridcell", { name: /^fast/ });
    expect(fast).toHaveTextContent("Claude Sonnet 4.5");
    const haiku = screen.getByRole("gridcell", { name: /^claude-haiku-4-5/ });
    await user.hover(within(haiku).getByText("Shadows a model"));
    expect(await screen.findByRole("tooltip")).toHaveTextContent("Apps that send claude-haiku-4-5 get this alias, not the model with the same name.");
  });

  it("warns about aliases whose names differ only in case, `_` or `-`", async () => {
    setUp({
      list: [
        alias({ id: "al_opus", name: "opus-5.5", spelled_like: ["Opus_5.5"] }),
        alias({ id: "al_opus_2", name: "Opus_5.5", spelled_like: ["opus-5.5"] }),
        alias({ id: "al_three", name: "three", spelled_like: ["Three", "THREE"] }),
      ],
    });
    const { user } = await renderApp(projectPath("models?tab=aliases"));

    const opus = await screen.findByRole("gridcell", { name: /^opus-5\.5/ });
    await user.hover(within(opus).getByText("Name clash"));
    expect(await screen.findByRole("tooltip")).toHaveTextContent(
      "Apps that send a display name can't tell this alias from Opus_5.5; only case, _ or - differ, so rename one.",
    );
    await user.unhover(within(opus).getByText("Name clash"));
    await waitFor(() => expect(screen.queryByRole("tooltip")).not.toBeInTheDocument());
    const three = screen.getByRole("gridcell", { name: /^three/ });
    await user.hover(within(three).getByText("Name clash"));
    expect(await screen.findByRole("tooltip")).toHaveTextContent(
      "Apps that send a display name can't tell this alias from Three and THREE; only case, _ or - differ, so rename one.",
    );
    expect(within(screen.getByRole("gridcell", { name: /^Opus_5\.5/ })).getByText("Name clash")).toBeInTheDocument();
  });

  it("sums up a fallback chain, a branching route and a removed model", async () => {
    setUp({
      list: [
        alias({
          id: "al_sturdy",
          name: "sturdy",
          route: modelRoute("cm_sonnet", modelRoute("cm_haiku")),
          models: [
            { catalogue_model_id: "cm_sonnet", target: "anthropic/claude-sonnet-4-5" },
            { catalogue_model_id: "cm_haiku", target: "anthropic/claude-haiku-4-5" },
          ],
        }),
        alias({
          id: "al_tiered",
          name: "tiered",
          route: {
            type: "condition",
            match: "all",
            rules: [{ field: "header", name: "x-plan", op: "equals", value: "paid" }],
            then: modelRoute("cm_sonnet"),
            else: modelRoute("cm_gone"),
          },
          models: [
            { catalogue_model_id: "cm_sonnet", target: "anthropic/claude-sonnet-4-5" },
            { catalogue_model_id: "cm_gone", target: null },
          ],
        }),
      ],
    });
    await renderApp(projectPath("models?tab=aliases"));

    expect(await screen.findByRole("gridcell", { name: /^sturdy/ })).toHaveTextContent("Claude Sonnet 4.5 → claude-haiku-4-5");
    const tiered = screen.getByRole("gridcell", { name: /^tiered/ });
    expect(tiered).toHaveTextContent("Routes to 2 models by conditions");
    expect(tiered).toHaveTextContent("Model removed");
  });

  it("sums up splits alone and with conditions", async () => {
    const split: AliasView["route"] = {
      type: "split",
      by: "request",
      branches: [
        { weight: 50, step: modelRoute("cm_sonnet") },
        { weight: 50, step: modelRoute("cm_gone", modelRoute("cm_haiku")) },
      ],
    };
    const models3 = [
      { catalogue_model_id: "cm_sonnet", target: "anthropic/claude-sonnet-4-5" },
      { catalogue_model_id: "cm_gone", target: null },
      { catalogue_model_id: "cm_haiku", target: "anthropic/claude-haiku-4-5" },
    ];
    setUp({
      list: [
        alias({ id: "al_ab", name: "ab", route: split, models: models3 }),
        alias({
          id: "al_mixed",
          name: "mixed",
          route: { type: "condition", match: "any", rules: [{ field: "feature", op: "used", value: "images" }], then: split, else: modelRoute("cm_sonnet") },
          models: models3,
        }),
        alias({
          id: "al_best",
          name: "best",
          route: { type: "best", by: "cost", branches: [{ step: modelRoute("cm_sonnet") }, { step: modelRoute("cm_haiku") }], fallback: modelRoute("cm_gone") },
          models: models3,
        }),
        alias({
          id: "al_both",
          name: "both",
          route: { type: "best", by: "latency", branches: [{ step: split }, { step: modelRoute("cm_sonnet") }] },
          models: models3,
        }),
        alias({ id: "al_chain", name: "chain", route: modelRoute("cm_gone", modelRoute("cm_sonnet")), models: models3.slice(0, 2) }),
      ],
    });
    await renderApp(projectPath("models?tab=aliases"));

    expect(await screen.findByRole("gridcell", { name: /^ab/ })).toHaveTextContent("Splits requests across 3 models");
    expect(screen.getByRole("gridcell", { name: /^mixed/ })).toHaveTextContent("Routes to 3 models by conditions and splits");
    expect(screen.getByRole("gridcell", { name: /^best/ })).toHaveTextContent("Picks the best of 3 models");
    expect(screen.getByRole("gridcell", { name: /^both/ })).toHaveTextContent("Routes to 3 models by several steps");
    expect(screen.getByRole("gridcell", { name: /^chain/ })).toHaveTextContent("Removed model → Claude Sonnet 4.5");
  });

  it("creates an alias with the page's shortcut", async () => {
    setUp();
    const { user } = await renderApp(projectPath("models?tab=aliases"));
    await screen.findByRole("gridcell", { name: /^fast/ });
    await user.keyboard("c");
    expect(await screen.findByRole("heading", { name: "New alias" })).toBeInTheDocument();
  });

  it("offers nothing to create without Manage models", async () => {
    setUp({ rights: without("models.manage"), list: [] });
    await renderApp(projectPath("models?tab=aliases"));
    expect(await screen.findByText("No aliases yet")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Create alias" })).not.toBeInTheDocument();
  });

  it("says the aliases couldn't load instead of offering the first one", async () => {
    setUp();
    on("GET", ALIASES, apiError(503, "unavailable", "Kaeso can't reach its database right now; try again shortly."));
    await renderApp(projectPath("models?tab=aliases"));

    expect(await screen.findByText("The aliases couldn't load")).toBeInTheDocument();
    expect(screen.queryByText("No aliases yet")).not.toBeInTheDocument();
  });

  it("offers to create the first alias on its own page", async () => {
    setUp({ list: [] });
    const { user } = await renderApp(projectPath("models?tab=aliases"));

    expect(await screen.findByText("No aliases yet")).toBeInTheDocument();
    expect(screen.getByText("fast", { selector: "code" }).parentElement).toHaveTextContent(
      /^A name like fast that apps send as model; it falls back when a model fails\.$/,
    );
    const create = screen.getAllByRole("button", { name: "Create alias" });
    expect(create).toHaveLength(1);
    await user.click(create[0] as HTMLElement);
    expect(await screen.findByRole("heading", { name: "New alias" })).toBeInTheDocument();
    expect(window.location.pathname).toBe(`/orgs/${ORG}/projects/${PROJECT}/models/aliases/new`);
  });

  it("opens an alias's route from its row and from its menu", async () => {
    setUp();
    on("GET", ONE_ALIAS, alias());
    const { user } = await renderApp(projectPath("models?tab=aliases"));

    await user.click(await screen.findByRole("gridcell", { name: /^fast/ }));
    expect(await screen.findByRole("heading", { name: "fast" })).toBeInTheDocument();
    expect(window.location.pathname).toBe(`/orgs/${ORG}/projects/${PROJECT}/models/aliases/al_fast`);
    await user.click(screen.getByRole("button", { name: "Back to aliases" }));
    await user.click(await screen.findByRole("button", { name: "Actions for fast" }));
    await user.click(await screen.findByRole("menuitem", { name: "Edit route" }));
    expect(await screen.findByRole("heading", { name: "fast" })).toBeInTheDocument();
  });

  it("duplicates an alias from its row", async () => {
    setUp();
    on("GET", ONE_ALIAS, alias());
    const { user } = await renderApp(projectPath("models?tab=aliases"));

    await user.click(await screen.findByRole("button", { name: "Actions for fast" }));
    await user.click(await screen.findByRole("menuitem", { name: "Duplicate" }));
    expect(await screen.findByRole("textbox", { name: "Name" })).toHaveValue("fast-copy");
    expect(window.location.pathname).toBe(`/orgs/${ORG}/projects/${PROJECT}/models/aliases/new`);
  });

  it("deletes an alias after confirming", async () => {
    setUp();
    queryClient.setQueryData(PLAYGROUND_MODELS, []);
    queryClient.setQueryData(OTHER_PLAYGROUND_MODELS, []);
    on("DELETE", ONE_ALIAS, () => undefined);
    const { user } = await renderApp(projectPath("models?tab=aliases"));

    await user.click(await screen.findByRole("button", { name: "Actions for fast" }));
    await user.click(await screen.findByRole("menuitem", { name: "Delete" }));
    const confirm = await screen.findByRole("alertdialog", { name: "Delete alias?" });
    expect(confirm).toHaveTextContent(/Requests that send .+ are refused, unless a model has the same name\./);
    await user.click(within(confirm).getByRole("button", { name: "Delete alias" }));

    expect(await notifications().findByText("Alias fast deleted")).toBeInTheDocument();
    expect(requests("DELETE", ONE_ALIAS).map((r) => r.params.alias)).toEqual(["al_fast"]);
    await waitFor(() => expect(screen.queryByRole("alertdialog", { name: "Delete alias?" })).not.toBeInTheDocument());
    expect(playgroundReloads(PLAYGROUND_MODELS)).toBe(true);
    expect(playgroundReloads(OTHER_PLAYGROUND_MODELS)).toBe(false);
  });

  it("shows an alias only a newer Kaeso can read, and deletes it after saying what that means", async () => {
    signedIn();
    projectData({
      aliases: [alias()],
      unreadableAliases: [UNREADABLE],
    });
    modelsApi({ models: models() });
    on("DELETE", ONE_ALIAS, () => undefined);
    const { user } = await renderApp(projectPath("models?tab=aliases"));

    const row = await screen.findByRole("gridcell", { name: /^private/ });
    expect(row).toHaveTextContent("Claude Sonnet 4.5 and claude-haiku-4-5");
    expect(screen.getByRole("tab", { name: /^Aliases/ })).toHaveTextContent("2");
    await user.hover(within(row).getByText("Needs a newer Kaeso"));
    expect(await screen.findByRole("tooltip")).toHaveTextContent(
      "A newer version of Kaeso saved this alias; requests for private are refused until you update Kaeso or delete the alias.",
    );
    await user.click(screen.getByRole("button", { name: "Actions for private" }));
    expect((await screen.findAllByRole("menuitem")).map((i) => i.textContent)).toEqual(["Delete"]);
    await user.click(screen.getByRole("menuitem", { name: "Delete" }));
    const confirm = await screen.findByRole("alertdialog", { name: "Delete alias?" });
    expect(confirm).toHaveTextContent("The route of private is lost for good; requests are refused, unless a model has the same name.");
    await user.click(within(confirm).getByRole("button", { name: "Delete alias" }));
    expect(await notifications().findByText("Alias private deleted")).toBeInTheDocument();
    expect(requests("DELETE", ONE_ALIAS).map((r) => r.params.alias)).toEqual(["al_newer"]);
  });

  it("shows such an alias to someone who may only look with the names its models have, and nothing to do", async () => {
    signedIn({ projectRights: without("models.manage") });
    projectData({
      aliases: [alias()],
      unreadableAliases: [
        {
          ...UNREADABLE,
          models: [
            { catalogue_model_id: "cm_gone", target: "gpt-4-retired" },
            { catalogue_model_id: "cm_deleted", target: null },
          ],
        },
      ],
    });
    modelsApi({ models: models() });
    await renderApp(projectPath("models?tab=aliases"));
    const row = await screen.findByRole("gridcell", { name: /^private/ });
    expect(within(row).getByText("gpt-4-retired"), "a model that is gone altogether has no name").toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Actions for private" })).not.toBeInTheDocument();
  });

  it("shows the aliases of a gateway that doesn't know the field for unreadable ones yet", async () => {
    setUp();
    on("GET", ALIASES, page(aliases()));
    await renderApp(projectPath("models?tab=aliases"));
    expect(await screen.findByRole("gridcell", { name: /^fast/ })).toBeInTheDocument();
    expect(screen.getByRole("tab", { name: /^Aliases/ })).toHaveTextContent("2");
  });

  it.each(["a press", "Enter"])("opens, with %s, a page that says why an alias can't be read and deletes it", async (how) => {
    signedIn();
    projectData({ aliases: [alias()], unreadableAliases: [UNREADABLE] });
    modelsApi({ models: models() });
    on("GET", ONE_ALIAS, REFUSED);
    on("DELETE", ONE_ALIAS, () => undefined);
    const { user, router } = await renderApp(projectPath("models?tab=aliases"));

    const row = await screen.findByRole("gridcell", { name: /^private/ });
    if (how === "Enter") {
      act(() => row.focus());
      await user.keyboard("{Enter}");
    } else await user.click(within(row).getByText("private"));

    expect(await screen.findByText("This alias needs a newer Kaeso")).toBeInTheDocument();
    expect(router.state.location.pathname).toBe(projectPath("models/aliases/al_newer"));
    expect(screen.getByRole("heading", { name: "private" })).toBeInTheDocument();
    await waitFor(() =>
      expect(queryClient.getQueryState(["orgs", ORG, "projects", PROJECT, "aliases", "one", "al_newer"])).toMatchObject({
        status: "error",
        fetchStatus: "idle",
      }),
    );
    expect(screen.queryByRole("button", { name: "Try again" })).not.toBeInTheDocument();
    expect(screen.queryByText(/This version of Kaeso can't read/)).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Delete alias" }));
    const confirm = await screen.findByRole("alertdialog", { name: "Delete alias?" });
    await user.click(within(confirm).getByRole("button", { name: "Delete alias" }));
    expect(await notifications().findByText("Alias private deleted")).toBeInTheDocument();
    expect(requests("DELETE", ONE_ALIAS).map((r) => r.params.alias)).toEqual(["al_newer"]);
    await waitFor(() => expect(router.state.location.pathname).toBe(projectPath("models")));
  });

  it("says at the address of an alias it can't read what to do, without a button for someone who may only look", async () => {
    signedIn({ projectRights: without("models.manage") });
    projectData({ aliases: [alias()], unreadableAliases: [UNREADABLE] });
    modelsApi({ models: models() });
    on("GET", ONE_ALIAS, REFUSED);
    await renderApp(projectPath("models/aliases/al_newer"));
    expect(await screen.findByText("This alias needs a newer Kaeso")).toBeInTheDocument();
    expect(screen.getByText("A newer Kaeso saved it; requests are refused until you update Kaeso or delete the alias.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Delete alias" })).not.toBeInTheDocument();
  });

  it("says where requests go once one of two aliases that spell alike is deleted", async () => {
    setUp({
      list: [
        alias({ id: "al_opus", name: "opus-5.5", spelled_like: ["Opus_5.5"] }),
        alias({ id: "al_opus_2", name: "Opus_5.5", spelled_like: ["opus-5.5"] }),
        alias({ id: "al_three", name: "three", spelled_like: ["Three", "THREE"] }),
        alias({ id: "al_gpt", name: "gpt-4o", spelled_like: ["GPT_4o"], shadows_model: true }),
      ],
    });
    const { user } = await renderApp(projectPath("models?tab=aliases"));

    await user.click(await screen.findByRole("button", { name: "Actions for gpt-4o" }));
    await user.click(await screen.findByRole("menuitem", { name: "Delete" }));
    const shadowing = await screen.findByRole("alertdialog", { name: "Delete alias?" });
    expect(shadowing, "a model with the name comes before the alias that spells it").toHaveTextContent(
      "Requests that send gpt-4o are refused, unless a model has the same name.",
    );
    await user.click(within(shadowing).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());

    await user.click(screen.getByRole("button", { name: "Actions for Opus_5.5" }));
    await user.click(await screen.findByRole("menuitem", { name: "Delete" }));
    const confirm = await screen.findByRole("alertdialog", { name: "Delete alias?" });
    expect(confirm).toHaveTextContent("Requests that send Opus_5.5 then reach opus-5.5: only case, underscores or hyphens differ.");
    await user.click(within(confirm).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());

    await user.click(screen.getByRole("button", { name: "Actions for three" }));
    await user.click(await screen.findByRole("menuitem", { name: "Delete" }));
    const two = await screen.findByRole("alertdialog", { name: "Delete alias?" });
    expect(two, "two others left with the spelling share it, so neither gets the requests").toHaveTextContent(
      "Requests that send three are refused, unless a model has the same name.",
    );
  });

  it("shows aliases read-only without Manage models", async () => {
    setUp({ rights: without("models.manage") });
    await renderApp(projectPath("models?tab=aliases"));

    await screen.findByRole("gridcell", { name: /^fast/ });
    expect(screen.queryByRole("button", { name: "Actions for fast" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Create alias" })).not.toBeInTheDocument();
  });
});
