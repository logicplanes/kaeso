import { act, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";
import { ORG, OTHER_PROJECT, PROJECT, USER, signedIn, without } from "~/test/fixtures";
import { hoverReason, notifications } from "~/test/fixtures/org";
import { alias, apiKey, catalogueModel, modelRoute, modelsApi, projectData, projectMember, projectPath } from "~/test/fixtures/project";
import { apiError, on, page, requests } from "~/test/network";
import { asPhone, onScreen } from "~/test/phone";
import { renderApp } from "~/test/render";

const ALIASES = "orgs/:org/projects/:project/aliases";
const ONE_ALIAS = "orgs/:org/projects/:project/aliases/:alias";
const AUDIT = "orgs/:org/projects/:project/audit-log";
const TRACE = "orgs/:org/projects/:project/aliases/trace";

type Traced = {
  route: unknown;
  alias: string | null;
  request: {
    headers: { name: string; value: string }[];
    format: string;
    features: string[];
    input_tokens: number;
    key: string | null;
    member: string | null;
    seed: number;
  };
};

const planned = () =>
  alias({
    route: {
      type: "condition",
      match: "all",
      rules: [{ field: "header", name: "x-plan", op: "equals", value: "enterprise" }],
      then: modelRoute("cm_sonnet", modelRoute("cm_haiku")),
      else: {
        type: "split",
        by: "request",
        branches: [
          { weight: 50, step: modelRoute("cm_sonnet") },
          { weight: 50, step: modelRoute("cm_haiku") },
        ],
      },
    },
  });

const models = () => [
  catalogueModel(),
  catalogueModel({ id: "cm_haiku", model_id: "claude-haiku-4-5", effective: { ...catalogueModel().effective, display_name: "Claude Haiku 4.5" } }),
];

const sturdy = () =>
  alias({
    route: modelRoute("cm_sonnet", modelRoute("cm_haiku")),
    models: [
      { catalogue_model_id: "cm_sonnet", target: "anthropic/claude-sonnet-4-5" },
      { catalogue_model_id: "cm_haiku", target: "anthropic/claude-haiku-4-5" },
    ],
  });

function setUp({
  rights,
  one = sturdy(),
  members = [],
}: { rights?: string[]; one?: ReturnType<typeof alias>; members?: ReturnType<typeof projectMember>[] } = {}) {
  signedIn(rights ? { projectRights: rights } : {});
  projectData({ aliases: [one], models: models(), members });
  modelsApi({ models: models() });
  on("GET", ONE_ALIAS, one);
}

const KIND = "^(?:Model|Condition|Split|Best|Classify|Start)";
const stepName = (name: RegExp) => new RegExp(`${KIND}.*${name.source}`);
const step = (name: RegExp) => screen.findByRole("treeitem", { name: stepName(name) });

describe("RouteEditorPage", () => {
  // The test window is 1024px wide; the editor shows its whole header from 1280px.
  const width = (wide: boolean) =>
    vi.stubGlobal("matchMedia", (query: string) => ({
      matches: !wide && query === "(max-width: 1279px)",
      media: query,
      addEventListener() {},
      removeEventListener() {},
    }));
  beforeEach(() => width(true));
  afterEach(() => vi.unstubAllGlobals());

  it("draws the route and saves a change to when a step falls back", async () => {
    setUp();
    on("PATCH", ONE_ALIAS, ({ body }: { body: { route: unknown } }) => ({ ...sturdy(), route: body.route }));
    const { user } = await renderApp(projectPath("models/aliases/al_fast"));

    expect(await screen.findByRole("heading", { name: "fast" })).toBeInTheDocument();
    expect(await step(/Claude Haiku 4\.5/)).toBeInTheDocument();
    const save = screen.getByRole("button", { name: "Save" });
    expect(save).toHaveAttribute("aria-disabled", "true");
    expect(save).toHaveClass("h-32");
    expect(screen.getByRole("button", { name: "See its requests" })).toHaveClass("h-32");

    await user.click(await step(/Claude Sonnet 4\.5/));
    const panel = await screen.findByRole("complementary", { name: "Step settings" });
    expect(within(panel).getByRole("heading", { name: "Model" })).toBeInTheDocument();
    await user.click(within(panel).getByRole("checkbox", { name: /The provider refuses the request/ }));
    expect(save).not.toHaveAttribute("aria-disabled");
    await user.click(save);

    expect(await notifications().findByText("Alias fast saved")).toBeInTheDocument();
    const [body] = requests("PATCH", ONE_ALIAS).map((r) => r.body as { route: { fall_back_on: string[]; fallback: { model: string } } });
    expect(body?.route.fall_back_on).toEqual(["unavailable", "limited", "unsupported", "rejected"]);
    expect(body?.route.fallback.model).toBe("cm_haiku");
  });

  it("shows the unsaved changes against the saved alias before saving", async () => {
    setUp();
    const { user } = await renderApp(projectPath("models/aliases/al_fast"));
    const changes = await screen.findByRole("button", { name: "Changes" });
    await hoverReason(user, changes, "Nothing has changed since the last save.");

    await user.click(await step(/Claude Sonnet 4\.5/));
    const panel = await screen.findByRole("complementary", { name: "Step settings" });
    await user.click(within(panel).getByRole("checkbox", { name: /The provider refuses the request/ }));
    await user.click(screen.getByRole("button", { name: "Changes" }));
    const dialog = await screen.findByRole("dialog", { name: "Unsaved changes" });
    const diff = within(dialog).getByRole("group", { name: "Saved → draft" });
    const rows = (kind: string) => [...diff.querySelectorAll(`[data-diff=${kind}]`)].map((row) => row.textContent?.replace(/\s+/g, " ").trim());
    // The one new condition, and the comma the line before it needs.
    expect({ added: rows("added"), removed: rows("removed") }).toEqual({
      added: ['+Added "unsupported",', '+Added "rejected"'],
      removed: ['\u2212Removed "unsupported"'],
    });
  });

  it("reads a saved best step as it was saved, and shows a change of what it compares by", async () => {
    const saved = alias({
      route: {
        type: "best",
        by: "cost",
        branches: [{ step: modelRoute("cm_sonnet") }, { step: modelRoute("cm_haiku") }],
        fallback: null,
        fall_back_on: ["unavailable", "limited", "unsupported"],
      },
    });
    setUp({ one: saved });
    on("PATCH", ONE_ALIAS, ({ body }: { body: { route: unknown } }) => ({ ...saved, route: body.route }));
    on("POST", TRACE, { steps: [], rankings: [] });
    const { user } = await renderApp(projectPath("models/aliases/al_fast"));
    const changes = await screen.findByRole("button", { name: "Changes" });
    await hoverReason(user, changes, "Nothing has changed since the last save.");

    await user.click(await step(/Lowest cost/));
    const panel = await screen.findByRole("complementary", { name: "Step settings" });
    await user.click(within(panel).getByRole("combobox", { name: "Choose by" }));
    await user.click(await screen.findByRole("option", { name: "Lowest latency" }));
    await user.click(screen.getByRole("button", { name: "Changes" }));
    const dialog = await screen.findByRole("dialog", { name: "Unsaved changes" });
    const diff = within(dialog).getByRole("group", { name: "Saved → draft" });
    const rows = (kind: string) => [...diff.querySelectorAll(`[data-diff=${kind}]`)].map((row) => row.textContent?.replace(/\s+/g, " ").trim());
    expect({ added: rows("added"), removed: rows("removed") }).toEqual({
      added: ['+Added "by": "latency",'],
      removed: ['\u2212Removed "by": "cost",'],
    });
    await user.keyboard("{Escape}");
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(await notifications().findByText("Alias fast saved")).toBeInTheDocument();
    expect((requests("PATCH", ONE_ALIAS).at(-1)?.body as { route: unknown }).route).toEqual({ ...saved.route, by: "latency" });
  });

  it("on a phone or a tablet, keeps Save in reach and moves the other actions into a menu", async () => {
    width(false);
    setUp();
    const { user } = await renderApp(projectPath("models/aliases/al_fast"));

    expect(await screen.findByRole("button", { name: "Save" })).toBeInTheDocument();
    expect(screen.getByRole("tab", { name: "Audit log" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Delete alias" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Actions for fast" }));
    const menu = await screen.findByRole("menu");
    expect(
      within(menu)
        .getAllByRole("menuitem")
        .map((item) => item.textContent),
    ).toEqual(["See its requests", "ChangesNothing has changed since the last save.", "Show as JSON", "Duplicate", "Delete alias"]);
    await user.click(within(menu).getByRole("menuitem", { name: "Show as JSON" }));
    expect(await screen.findByRole("dialog")).toBeInTheDocument();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());

    await user.click(screen.getByRole("button", { name: "Actions for fast" }));
    await user.click(await screen.findByRole("menuitem", { name: "Delete alias" }));
    expect(await screen.findByRole("alertdialog")).toHaveTextContent("fast");
  });

  it("on a phone or a tablet, shows what changed since the last save from that menu", async () => {
    width(false);
    setUp();
    const { user } = await renderApp(projectPath("models/aliases/al_fast"));
    await user.type(await screen.findByRole("textbox", { name: "Name" }), "er");
    await user.click(await screen.findByRole("button", { name: /^Actions for/ }));
    await user.click(await screen.findByRole("menuitem", { name: "Changes" }));
    expect(await screen.findByRole("dialog")).toBeInTheDocument();
  });

  it("offers no changes for a new alias", async () => {
    setUp();
    await renderApp(projectPath("models/aliases/new"));
    expect(await screen.findByRole("heading", { name: "New alias" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Changes" })).not.toBeInTheDocument();
  });

  it("adds a fallback on the canvas and asks for its model before saving", async () => {
    setUp({ one: alias() });
    on("PATCH", ONE_ALIAS, ({ body }: { body: { route: unknown } }) => ({ ...alias(), route: body.route }));
    const { user } = await renderApp(projectPath("models/aliases/al_fast"));

    await user.click(await screen.findByRole("treeitem", { name: "Add a fallback to Claude Sonnet 4.5" }));
    await user.click(await screen.findByRole("menuitem", { name: "Fall back to a model" }));
    expect(await step(/No model yet/)).toHaveTextContent("Choose a model");
    const save = screen.getByRole("button", { name: "Save" });
    expect(save).toHaveAttribute("aria-disabled", "true");

    const panel = screen.getByRole("complementary", { name: "Step settings" });
    await user.click(within(panel).getByRole("button", { name: /^Model/ }));
    await user.click(await screen.findByRole("option", { name: /Claude Haiku 4\.5/ }));
    await waitFor(() => expect(save).not.toHaveAttribute("aria-disabled"));
    await user.click(save);

    expect(await notifications().findByText("Alias fast saved")).toBeInTheDocument();
    const [body] = requests("PATCH", ONE_ALIAS).map((r) => r.body as { route: { model: string; fallback: { model: string } } });
    expect(body?.route.model).toBe("cm_sonnet");
    expect(body?.route.fallback.model).toBe("cm_haiku");
  });

  it("duplicates an alias into a new one with the same route and a free name", async () => {
    signedIn();
    projectData({ aliases: [sturdy(), alias({ id: "al_copy", name: "fast-copy" })], models: models() });
    modelsApi({ models: models() });
    on("GET", ONE_ALIAS, ({ params }: { params: Record<string, string> }) =>
      params.alias === "al_fast" ? sturdy() : alias({ id: "al_copy", name: "fast-copy" }),
    );
    on("POST", ALIASES, ({ body }: { body: { name: string; route: unknown } }) => ({ ...alias({ id: "al_new", name: body.name }), route: body.route }));
    const { user, router } = await renderApp(projectPath("models/aliases/al_fast"));

    await user.click(await screen.findByRole("button", { name: "Duplicate" }));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${PROJECT}/models/aliases/new`));
    expect(router.state.location.search).toEqual({ from: "al_fast" });
    expect(await screen.findByRole("textbox", { name: "Name" })).toHaveValue("fast-copy-2");
    expect(await step(/Claude Haiku 4\.5/)).toBeInTheDocument();
    expect(screen.queryByRole("combobox", { name: "Start from" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Create alias" }));

    expect(await notifications().findByText("Alias fast-copy-2 created")).toBeInTheDocument();
    const [created] = requests("POST", ALIASES).map((r) => r.body as { name: string; route: unknown });
    expect(created?.name).toBe("fast-copy-2");
    expect(created?.route).toEqual(sturdy().route);
    expect(requests("PATCH", ONE_ALIAS)).toHaveLength(0);
  });

  it("names a copy without the list of aliases when the list can't load", async () => {
    signedIn();
    projectData({ aliases: [], models: models() });
    modelsApi({ models: models() });
    on("GET", ONE_ALIAS, sturdy());
    on("GET", ALIASES, apiError(503, "unavailable", "Kaeso can't reach its database right now; try again shortly."));
    await renderApp(projectPath("models/aliases/new?from=al_fast"));
    expect(await screen.findByRole("textbox", { name: "Name" })).toHaveValue("fast-copy");
  });

  it("starts an empty new alias when the one to duplicate is gone", async () => {
    signedIn();
    projectData({ aliases: [], models: models() });
    modelsApi({ models: models() });
    on("GET", ONE_ALIAS, apiError(404, "not_found", "No such alias."));
    await renderApp(projectPath("models/aliases/new?from=al_gone"));

    expect(await notifications().findByText("That alias no longer exists; start a new one instead")).toBeInTheDocument();
    expect(await screen.findByRole("textbox", { name: "Name" })).toHaveValue("");
    expect(await step(/No model yet/)).toBeInTheDocument();
  });

  it("creates an alias with a split and opens its page", async () => {
    signedIn();
    projectData({ aliases: [], models: models() });
    modelsApi({ models: models() });
    on("POST", ALIASES, ({ body }: { body: { name: string; route: unknown } }) => ({ ...alias({ id: "al_ab", name: body.name }), route: body.route }));
    on("GET", ONE_ALIAS, alias({ id: "al_ab", name: "ab" }));
    const { user } = await renderApp(projectPath("models/aliases/new"));

    expect(await screen.findByRole("heading", { name: "New alias" })).toBeInTheDocument();
    await user.type(screen.getByRole("textbox", { name: "Name" }), "ab");
    await user.click(await step(/No model yet/));
    const panel = screen.getByRole("complementary", { name: "Step settings" });
    await user.click(within(panel).getByRole("button", { name: /^Model/ }));
    await user.click(await screen.findByRole("option", { name: /Claude Sonnet 4\.5/ }));

    await user.click(screen.getByRole("treeitem", { name: stepName(/Claude Sonnet 4\.5/) }));
    await user.keyboard("{Shift>}{F10}{/Shift}");
    await user.click(await screen.findByRole("menuitem", { name: "Split the traffic" }));
    expect(await step(/Per request/)).toBeInTheDocument();
    const split = screen.getByRole("complementary", { name: "Step settings" });
    expect(within(split).getByRole("heading", { name: "Split" })).toBeInTheDocument();
    await user.click(within(split).getByRole("radio", { name: "Per caller" }));
    await user.click(await step(/No model yet/));
    const second = screen.getByRole("complementary", { name: "Step settings" });
    await user.click(within(second).getByRole("button", { name: /^Model/ }));
    await user.click(await screen.findByRole("option", { name: /Claude Haiku 4\.5/ }));
    await user.click(screen.getByRole("button", { name: "Create alias" }));

    expect(await notifications().findByText("Alias ab created")).toBeInTheDocument();
    expect(requests("POST", ALIASES).map((r) => r.body)).toEqual([
      {
        name: "ab",
        route: {
          type: "split",
          by: "caller",
          branches: [
            { weight: 50, step: modelRoute("cm_sonnet") },
            { weight: 50, step: modelRoute("cm_haiku") },
          ],
        },
      },
    ]);
    await waitFor(() => expect(window.location.pathname).toBe(`/orgs/${ORG}/projects/${PROJECT}/models/aliases/al_ab`));
  });

  it("puts a refused field on its step", async () => {
    setUp();
    on("PATCH", ONE_ALIAS, apiError(400, "invalid_request", "This model is not in the project's catalogue.", { param: "route.fallback.model" }));
    const { user } = await renderApp(projectPath("models/aliases/al_fast"));

    await user.click(await step(/Claude Haiku 4\.5/));
    const panel = screen.getByRole("complementary", { name: "Step settings" });
    await user.click(within(panel).getByRole("checkbox", { name: /The provider refuses the request/ }));
    await user.click(screen.getByRole("button", { name: "Save" }));
    const refused = await screen.findAllByText("This model is not in the project's catalogue.");
    expect(refused.length).toBeGreaterThan(0);
    expect(screen.getByRole("treeitem", { name: stepName(/Claude Haiku 4\.5/) })).toHaveAttribute("aria-selected", "true");
  });

  it("keeps Undo and Redo in its menu in a window under 640px, where they left the alias's name no room", async () => {
    onScreen({ width: 600 });
    setUp();
    const { user } = await renderApp(projectPath("models/aliases/al_fast"));

    await step(/Claude Haiku 4\.5/);
    expect(screen.queryByRole("button", { name: "Undo" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Actions for fast" }));
    expect(await screen.findByRole("menuitem", { name: "Undo" })).toHaveAttribute("aria-disabled", "true");
    expect(screen.getByRole("menuitem", { name: "Redo" })).toBeInTheDocument();
  });

  it("undoes and redoes changes", async () => {
    setUp();
    const { user } = await renderApp(projectPath("models/aliases/al_fast"));

    await user.click(await step(/Claude Haiku 4\.5/));
    await user.click(screen.getByRole("button", { name: "Remove step" }));
    await waitFor(() => expect(screen.queryByRole("treeitem", { name: stepName(/Claude Haiku 4\.5/) })).not.toBeInTheDocument());
    await user.click(screen.getByRole("button", { name: "Undo" }));
    expect(await step(/Claude Haiku 4\.5/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Redo" }));
    await waitFor(() => expect(screen.queryByRole("treeitem", { name: stepName(/Claude Haiku 4\.5/) })).not.toBeInTheDocument());
  });

  it("asks before leaving with unsaved changes", async () => {
    setUp();
    const { user } = await renderApp(projectPath("models/aliases/al_fast"));

    await user.click(await step(/Claude Haiku 4\.5/));
    await user.click(screen.getByRole("button", { name: "Remove step" }));
    await user.click(screen.getByRole("button", { name: "Back to aliases" }));
    const ask = await screen.findByRole("alertdialog", { name: "Leave without saving?" });
    await user.click(within(ask).getByRole("button", { name: "Leave" }));
    await waitFor(() => expect(window.location.pathname).toBe(`/orgs/${ORG}/projects/${PROJECT}/models`));
  });

  it("asks as soon as another project is chosen, and stays under the project's own name until the answer", async () => {
    // The window as it is, in which the sidebar stands beside the page.
    vi.unstubAllGlobals();
    setUp();
    const { user } = await renderApp(projectPath("models/aliases/al_fast"));
    await user.click(await step(/Claude Haiku 4\.5/));
    await user.click(screen.getByRole("button", { name: "Remove step" }));
    const name = () => screen.findByRole("button", { name: "Checkout assistant", description: "Switch project" });
    const before = requests("GET", `orgs/${ORG}/projects/${OTHER_PROJECT}/my-rights`).length;
    await user.click(await name());
    await user.click(await screen.findByRole("option", { name: "Support triage" }));
    const ask = await screen.findByRole("alertdialog", { name: "Leave without saving?" });
    // Nothing of the other project is asked for before the answer.
    expect(requests("GET", `orgs/${ORG}/projects/${OTHER_PROJECT}/my-rights`)).toHaveLength(before);
    await user.click(within(ask).getByRole("button", { name: "Go back" }));
    await waitFor(() => expect(ask).not.toBeInTheDocument());
    expect(await name()).toBeInTheDocument();
    expect(window.location.pathname).toBe(projectPath("models/aliases/al_fast"));
  });

  it("answers another Back with Cancel while it asks, and goes one page back after Leave", async () => {
    setUp();
    const { user, router } = await renderApp(projectPath("limits"));
    await act(() => router.navigate({ href: projectPath("keys") }));
    await act(() => router.navigate({ href: projectPath("models/aliases/al_fast") }));
    await user.click(await step(/Claude Haiku 4\.5/));
    await user.click(screen.getByRole("button", { name: "Remove step" }));
    act(() => router.history.back());
    const ask = await screen.findByRole("alertdialog", { name: "Leave without saving?" });
    // The address is the editor's again while it asks, so another Back can't skip a page.
    await waitFor(() => expect(window.location.pathname).toBe(projectPath("models/aliases/al_fast")));
    act(() => router.history.back());
    await waitFor(() => expect(ask).not.toBeInTheDocument());
    expect(window.location.pathname).toBe(projectPath("models/aliases/al_fast"));
    act(() => router.history.back());
    const again = await screen.findByRole("alertdialog", { name: "Leave without saving?" });
    await waitFor(() => expect(window.location.pathname).toBe(projectPath("models/aliases/al_fast")));
    await user.click(within(again).getByRole("button", { name: "Leave" }));
    await waitFor(() => expect(router.state.location.pathname).toBe(projectPath("keys")));
  });

  it("shows the route as JSON", async () => {
    setUp();
    const { user } = await renderApp(projectPath("models/aliases/al_fast"));

    await user.click(await screen.findByRole("button", { name: "Show as JSON" }));
    const dialog = await screen.findByRole("dialog", { name: "The route as JSON" });
    expect(dialog).toHaveTextContent('"model": "cm_haiku"');
  });

  it("opens the alias's requests in the request log", async () => {
    setUp();
    const { user, router } = await renderApp(projectPath("models/aliases/al_fast"));
    await user.click(await screen.findByRole("button", { name: "See its requests" }));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${PROJECT}/logs`));
    expect(router.state.location.search).toEqual({ alias: "fast" });
  });

  it("offers the alias's requests only to people who read the request log", async () => {
    setUp({ rights: without("logs.metadata.view") });
    await renderApp(projectPath("models/aliases/al_fast"));
    expect(await screen.findByRole("heading", { name: "fast" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "See its requests" })).not.toBeInTheDocument();
  });

  it("on a phone, doesn't repeat the alias in the rows of its own audit log", async () => {
    vi.stubGlobal("matchMedia", (query: string) => ({
      matches: query === "(max-width: 639px)",
      media: query,
      addEventListener() {},
      removeEventListener() {},
      addListener() {},
      removeListener() {},
    }));
    onTestFinished(() => {
      vi.unstubAllGlobals();
    });
    setUp();
    const actor = { kind: "user", id: USER };
    on("GET", AUDIT, page([{ id: "evt_1", at: "2026-11-01T10:00:00Z", action: "alias.update", actor, ip: null, target_kind: "alias", target_id: "al_fast" }]));
    const { user } = await renderApp(projectPath("models/aliases/al_fast"));
    await user.click(await screen.findByRole("tab", { name: "Audit log" }));
    const log = await screen.findByRole("grid", { name: "Audit log" });
    expect(await within(log).findByText("Alias changed")).toBeInTheDocument();
    expect(log).not.toHaveTextContent("al_fast");
  });

  it("shows the alias's own audit log and restores a version from an event", async () => {
    setUp({ members: [projectMember({ user: { id: "usr_grace", name: "Grace Hopper" } })] });
    on("GET", AUDIT, ({ query }: { query: URLSearchParams }) =>
      query.get("target") === "al_fast"
        ? page([
            {
              id: "evt_2",
              at: "2026-11-03T10:00:00Z",
              action: "alias.update",
              actor: { kind: "user", id: USER },
              ip: "198.51.100.2",
              target_kind: "alias",
              target_id: "al_fast",
              before: { name: "fast", route: modelRoute("cm_sonnet") },
              after: { name: "fast", route: sturdy().route },
            },
            {
              id: "evt_15",
              at: "2026-11-02T10:00:00Z",
              action: "alias.update",
              actor: { kind: "user", id: USER },
              ip: "198.51.100.15",
              after: { name: "fast" },
            },
            {
              id: "evt_12",
              at: "2026-11-02T09:00:00Z",
              action: "alias.update",
              actor: { kind: "service_account", id: "sa_deploy" },
              ip: "198.51.100.12",
              after: { name: "fast", route: modelRoute("cm_sonnet") },
            },
            {
              id: "evt_1",
              at: "2026-11-01T10:00:00Z",
              action: "alias.create",
              actor: { kind: "user", id: USER },
              ip: "198.51.100.1",
              after: { name: "fast", catalogue_model_id: "cm_haiku" },
            },
          ])
        : page([]),
    );
    const { user } = await renderApp(projectPath("models/aliases/al_fast"));

    await user.click(await screen.findByRole("tab", { name: "Audit log" }));
    const table = await screen.findByRole("grid", { name: "Audit log" });
    const row = (ip: string) => within(table).getByText(ip).closest('[role="row"]') as HTMLElement;
    await within(table).findByText("198.51.100.2");
    expect(requests("GET", AUDIT).at(-1)?.query.get("target")).toBe("al_fast");
    expect(within(row("198.51.100.1")).getByText("Alias created")).toBeInTheDocument();
    expect(within(table).queryByRole("columnheader", { name: "Target" })).not.toBeInTheDocument();
    expect(screen.queryByRole("combobox", { name: "Action" })).not.toBeInTheDocument();
    expect(screen.queryByRole("searchbox", { name: "Target id" })).not.toBeInTheDocument();
    expect(screen.queryByRole("tree")).not.toBeInTheDocument();
    await user.click(screen.getByRole("combobox", { name: "Actor" }));
    expect(await screen.findByRole("option", { name: /Grace Hopper/ })).toBeInTheDocument();
    await user.keyboard("{Escape}");

    await user.click(within(row("198.51.100.2")).getByText("Alias changed"));
    const live = await screen.findByRole("dialog", { name: /Alias changed/ });
    expect(within(live).getByRole("button", { name: "Restore this version" })).toHaveAttribute("aria-disabled", "true");
    await user.click(within(row("198.51.100.15")).getByText("Alias changed"));
    await waitFor(() =>
      expect(within(screen.getByRole("dialog", { name: /Alias changed/ })).queryByRole("button", { name: "Restore this version" })).not.toBeInTheDocument(),
    );
    await user.click(within(row("198.51.100.1")).getByText("Alias created"));
    const created = await screen.findByRole("dialog", { name: /Alias created/ });
    expect(within(created).getByRole("button", { name: "Restore this version" })).not.toHaveAttribute("aria-disabled");

    await user.click(within(row("198.51.100.12")).getByText("Alias changed"));
    const older = await screen.findByRole("dialog", { name: /Alias changed/ });
    await user.click(within(older).getByRole("button", { name: "Restore this version" }));
    expect(await notifications().findByText("Version restored; save to make it live")).toBeInTheDocument();
    expect(screen.getByRole("tab", { name: "Editor" })).toHaveAttribute("aria-selected", "true");
    expect(await step(/Claude Sonnet 4\.5/)).toBeInTheDocument();
    expect(screen.queryByRole("treeitem", { name: stepName(/Claude Haiku 4\.5/) })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Save" })).not.toHaveAttribute("aria-disabled");
    await user.click(screen.getByRole("button", { name: "Back to aliases" }));
    const ask = await screen.findByRole("alertdialog", { name: "Leave without saving?" });
    await user.click(within(ask).getByRole("button", { name: "Go back" }));
    expect(window.location.pathname).toBe(`/orgs/${ORG}/projects/${PROJECT}/models/aliases/al_fast`);
  });

  it("shows the route read-only without Manage models", async () => {
    setUp({ rights: without("models.manage") });
    const { user } = await renderApp(projectPath("models/aliases/al_fast"));

    await user.click(await step(/Claude Sonnet 4\.5/));
    expect(screen.queryByRole("button", { name: "Save" })).not.toBeInTheDocument();
    expect(screen.queryByRole("treeitem", { name: stepName(/Add a fallback/) })).not.toBeInTheDocument();
    const panel = screen.getByRole("complementary", { name: "Step settings" });
    expect(within(panel).getByRole("checkbox", { name: /The provider is unavailable/ })).toHaveAttribute("aria-disabled", "true");
  });

  it("says when the alias or the catalogue couldn't load", async () => {
    setUp();
    on("GET", ONE_ALIAS, apiError(500, "internal", "Something went wrong."));
    await renderApp(projectPath("models/aliases/al_fast"));
    expect(await screen.findByText("This alias couldn't load")).toBeInTheDocument();
  });

  it("says when the catalogue couldn't load for a new alias", async () => {
    setUp();
    on("GET", "orgs/:org/projects/:project/models", apiError(500, "internal", "Something went wrong."));
    await renderApp(projectPath("models/aliases/new"));
    expect(await screen.findByText("The catalogue couldn't load")).toBeInTheDocument();
  });

  it("undoes, redoes and saves from the keyboard, but leaves typing alone", async () => {
    setUp();
    on("PATCH", ONE_ALIAS, ({ body }: { body: { name: string; route: unknown } }) => ({ ...sturdy(), ...body }));
    const { user } = await renderApp(projectPath("models/aliases/al_fast"));

    await user.click(await step(/Claude Haiku 4\.5/));
    await user.click(screen.getByRole("button", { name: "Remove step" }));
    await waitFor(() => expect(screen.queryByRole("treeitem", { name: stepName(/Claude Haiku 4\.5/) })).not.toBeInTheDocument());
    await user.keyboard("{Control>}z{/Control}");
    expect(await step(/Claude Haiku 4\.5/)).toBeInTheDocument();
    await user.keyboard("{Control>}{Shift>}z{/Shift}{/Control}");
    await waitFor(() => expect(screen.queryByRole("treeitem", { name: stepName(/Claude Haiku 4\.5/) })).not.toBeInTheDocument());
    await user.keyboard("{Control>}z{/Control}");
    await user.keyboard("{Control>}y{/Control}");
    await waitFor(() => expect(screen.queryByRole("treeitem", { name: stepName(/Claude Haiku 4\.5/) })).not.toBeInTheDocument());
    await user.keyboard("z");

    await user.click(screen.getByRole("treeitem", { name: /^Start/ }));
    const name = screen.getByRole("textbox", { name: "Name" });
    await user.type(name, "x");
    await user.keyboard("{Control>}z{/Control}");
    await waitFor(() => expect(screen.queryByRole("treeitem", { name: stepName(/Claude Haiku 4\.5/) })).not.toBeInTheDocument());
    await user.keyboard("{Control>}s{/Control}");
    expect(await notifications().findByText("Alias fastx saved")).toBeInTheDocument();
    expect(requests("PATCH", ONE_ALIAS).map((r) => Object.keys(r.body as object).sort())).toEqual([["name", "route"]]);
  });

  it("puts a refused name under the name", async () => {
    setUp();
    on("PATCH", ONE_ALIAS, apiError(400, "invalid_request", "An alias must not contain spaces, control characters or `/`.", { param: "name" }));
    const { user } = await renderApp(projectPath("models/aliases/al_fast"));

    await user.click(await screen.findByRole("treeitem", { name: /^Start/ }));
    const name = screen.getByRole("textbox", { name: "Name" });
    await user.type(name, "/x");
    await user.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(name).toHaveAccessibleDescription("An alias must not contain spaces, control characters or `/`."));
    await user.type(name, "y");
    expect(name).not.toHaveAccessibleDescription("An alias must not contain spaces, control characters or `/`.");
  });

  it("says under the name which alias it can't be told apart from", async () => {
    setUp();
    const clash = "The alias `fast-chat` differs from this name only in case, `_` or `-`; choose another name.";
    on("PATCH", ONE_ALIAS, apiError(400, "invalid_request", clash, { param: "name" }));
    const { user } = await renderApp(projectPath("models/aliases/al_fast"));

    await user.click(await screen.findByRole("treeitem", { name: /^Start/ }));
    const name = screen.getByRole("textbox", { name: "Name" });
    await user.clear(name);
    await user.type(name, "Fast_Chat");
    await user.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(name).toHaveAccessibleDescription(clash));
    expect(requests("PATCH", ONE_ALIAS).map((r) => r.body)).toEqual([{ name: "Fast_Chat" }]);
  });

  it("keeps a refusal it can't place in a toast", async () => {
    setUp();
    on("PATCH", ONE_ALIAS, apiError(400, "invalid_request", "A route has at most 32 steps.", { param: "route.fallback.fallback" }));
    const { user } = await renderApp(projectPath("models/aliases/al_fast"));

    await user.click(await step(/Claude Haiku 4\.5/));
    await user.click(within(screen.getByRole("complementary", { name: "Step settings" })).getByRole("checkbox", { name: /The provider refuses the request/ }));
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect((await notifications().findAllByText("A route has at most 32 steps.")).length).toBeGreaterThan(0);
  });

  it("removes a step with the Delete key and from its menu", async () => {
    setUp();
    const { user } = await renderApp(projectPath("models/aliases/al_fast"));

    const haiku = await step(/Claude Haiku 4\.5/);
    await user.click(haiku);
    await user.keyboard("{Delete}");
    await waitFor(() => expect(screen.queryByRole("treeitem", { name: stepName(/Claude Haiku 4\.5/) })).not.toBeInTheDocument());
    await user.click(screen.getByRole("button", { name: "Undo" }));
    await user.click(await step(/Claude Sonnet 4\.5/));
    await user.keyboard("{Shift>}{F10}{/Shift}");
    await user.click(await screen.findByRole("menuitem", { name: "Remove step" }));
    await waitFor(() => expect(screen.queryByRole("treeitem", { name: stepName(/Claude Sonnet 4\.5/) })).not.toBeInTheDocument());
    await user.click(await step(/Claude Haiku 4\.5/));
    await user.keyboard("{Delete}");
    expect(await step(/Claude Haiku 4\.5/)).toBeInTheDocument();
  });

  it("deletes the alias and goes back to the aliases", async () => {
    setUp();
    on("DELETE", ONE_ALIAS, () => undefined);
    const { user } = await renderApp(projectPath("models/aliases/al_fast"));

    await user.click(await screen.findByRole("button", { name: "Delete alias" }));
    const confirm = await screen.findByRole("alertdialog", { name: "Delete alias?" });
    await user.click(within(confirm).getByRole("button", { name: "Delete alias" }));
    expect(await notifications().findByText("Alias fast deleted")).toBeInTheDocument();
    await waitFor(() => expect(window.location.pathname).toBe(`/orgs/${ORG}/projects/${PROJECT}/models`));
    expect(requests("GET", ONE_ALIAS)).toHaveLength(1);
  });

  it("stays on the page when leaving is called off", async () => {
    setUp();
    const { user } = await renderApp(projectPath("models/aliases/al_fast"));

    await user.click(await step(/Claude Haiku 4\.5/));
    await user.click(screen.getByRole("button", { name: "Remove step" }));
    await user.click(screen.getByRole("button", { name: "Back to aliases" }));
    const ask = await screen.findByRole("alertdialog", { name: "Leave without saving?" });
    await user.click(within(ask).getByRole("button", { name: "Go back" }));
    expect(window.location.pathname).toBe(`/orgs/${ORG}/projects/${PROJECT}/models/aliases/al_fast`);
  });

  it("offers no restore for a deletion, says when the alias has no events, and goes back to the editor", async () => {
    setUp();
    const events = [
      { id: "evt_3", at: "2026-11-03T12:00:00Z", action: "alias.delete", actor: { kind: "service_account", id: "sa_deploy" }, ip: "198.51.100.3", after: null },
      { id: "evt_4", at: "2026-11-03T11:00:00Z", action: "alias.update", actor: { kind: "user", id: USER }, ip: "198.51.100.4", after: { name: 7 } },
    ];
    on("GET", AUDIT, () => page(events));
    const { user } = await renderApp(projectPath("models/aliases/al_fast"));

    await user.click(await screen.findByRole("tab", { name: "Audit log" }));
    const table = await screen.findByRole("grid", { name: "Audit log" });
    await user.click(await within(table).findByText("198.51.100.3"));
    const deleted = await screen.findByRole("dialog", { name: /Alias deleted/ });
    expect(within(deleted).queryByRole("button", { name: "Restore this version" })).not.toBeInTheDocument();
    await user.click(within(table).getByText("198.51.100.4"));
    await waitFor(() => expect(screen.queryByRole("button", { name: "Restore this version" })).not.toBeInTheDocument());
    await user.click(screen.getByRole("tab", { name: "Editor" }));
    await user.click(await step(/Claude Sonnet 4\.5/));
    expect(await screen.findByRole("heading", { name: "Model" })).toBeInTheDocument();
  });

  it("says when an alias has no events yet", async () => {
    setUp();
    on("GET", AUDIT, () => page([]));
    const { user } = await renderApp(projectPath("models/aliases/al_fast"));
    await user.click(await screen.findByRole("tab", { name: "Audit log" }));
    expect(await screen.findByText("No events yet")).toBeInTheDocument();
  });

  it("saves nothing from the keyboard when nothing changed, and warns before the tab closes with changes", async () => {
    setUp();
    const { user } = await renderApp(projectPath("models/aliases/al_fast"));

    await step(/Claude Haiku 4\.5/);
    await user.keyboard("{Control>}s{/Control}");
    expect(requests("PATCH", ONE_ALIAS)).toHaveLength(0);
    const quiet = new Event("beforeunload", { cancelable: true });
    window.dispatchEvent(quiet);
    expect(quiet.defaultPrevented).toBe(false);
    await user.click(await step(/Claude Haiku 4\.5/));
    await user.click(screen.getByRole("button", { name: "Remove step" }));
    const leaving = new Event("beforeunload", { cancelable: true });
    window.dispatchEvent(leaving);
    expect(leaving.defaultPrevented).toBe(true);
  });

  it("tests a request: the trace lights the path it takes and names each try", async () => {
    setUp({ one: planned() });
    projectData({ aliases: [planned()], models: models(), keys: [apiKey()] });
    on("POST", TRACE, ({ body }: { body: Traced }) =>
      body.request.headers.some((h) => h.value === "enterprise")
        ? {
            steps: [
              { type: "condition", path: "route", holds: true, rules: [true] },
              { type: "model", path: "route.then", catalogue_model_id: "cm_sonnet", attempt: 1 },
              { type: "model", path: "route.then.fallback", catalogue_model_id: "cm_haiku", attempt: 2 },
            ],
          }
        : {
            steps: [
              { type: "condition", path: "route", holds: false, rules: [false] },
              { type: "split", path: "route.else", branch: 1, weight: 50, draw: 70 },
              { type: "model", path: "route.else.branches.1.step", catalogue_model_id: "cm_haiku", attempt: 1 },
            ],
          },
    );
    const { user } = await renderApp(projectPath("models/aliases/al_fast"));

    await user.click(await screen.findByRole("tab", { name: "Test" }));
    const panel = await screen.findByRole("complementary", { name: "Step settings" });
    expect(within(panel).getByRole("heading", { name: "Test a request" })).toBeInTheDocument();
    await user.click(within(panel).getByRole("radio", { name: "Preview" }));
    expect(await within(panel).findByText("Doesn't hold; takes Else")).toBeInTheDocument();
    expect(within(panel).getByText("Drew 70 of 100; takes branch 2, 50%")).toBeInTheDocument();
    expect(within(panel).getByText("Try 1; tried first")).toBeInTheDocument();
    expect(within(panel).getByRole("textbox", { name: "Name of header 1" })).toHaveValue("x-plan");

    await user.type(within(panel).getByRole("textbox", { name: "Value of header 1" }), "enterprise");
    expect(await within(panel).findByText("Holds; takes Then")).toBeInTheDocument();
    expect(within(panel).getByText("Try 2; tried when try 1 fails")).toBeInTheDocument();
    const traced = screen.getAllByRole("treeitem").filter((i) => i.getAttribute("data-trace") === "on");
    expect(traced.map((i) => i.textContent)).toEqual([
      expect.stringMatching(/^Start/),
      expect.stringMatching(/^Condition/),
      expect.stringMatching(/^Model Claude Sonnet 4\.5Try 1/),
      expect.stringMatching(/^Model Claude Haiku 4\.5Try 2/),
    ]);
    const last = requests("POST", TRACE).at(-1)?.body as Traced;
    expect(last).toMatchObject({
      alias: "al_fast",
      request: { headers: [{ name: "x-plan", value: "enterprise" }], format: "openai_chat", input_tokens: 1000, key: null },
    });

    await user.click(within(panel).getByRole("combobox", { name: "API key" }));
    await user.click(await screen.findByRole("option", { name: /checkout-web/ }));
    await waitFor(() => expect((requests("POST", TRACE).at(-1)?.body as Traced).request).toMatchObject({ key: "key_web", member: USER }));
    const seed = (requests("POST", TRACE).at(-1)?.body as Traced).request.seed;
    await user.click(within(panel).getByRole("button", { name: "Draw again" }));
    await waitFor(() => expect((requests("POST", TRACE).at(-1)?.body as Traced).request.seed).not.toBe(seed));

    await user.click(within(panel).getByRole("button", { name: "Add header" }));
    await user.type(within(panel).getByRole("textbox", { name: "Name of header 2" }), "Cookie");
    expect(await within(panel).findByText("Routes can't read headers that carry credentials.")).toBeInTheDocument();
    await user.click(within(panel).getByRole("button", { name: "Remove header 2" }));
    expect(within(panel).queryByRole("textbox", { name: "Name of header 2" })).not.toBeInTheDocument();

    await user.click((await screen.findAllByRole("treeitem", { name: stepName(/Claude Haiku 4\.5/) }))[0] as HTMLElement);
    expect(await screen.findByRole("heading", { name: "Model" })).toBeInTheDocument();
    expect(screen.getByRole("tab", { name: "Editor" })).toHaveAttribute("aria-selected", "true");
  });

  it("won't test a route that needs fixes, and says why a trace was refused", async () => {
    setUp();
    on("POST", TRACE, apiError(400, "invalid_request", "Send up to 20 headers.", { param: "request.headers" }));
    const { user } = await renderApp(projectPath("models/aliases/al_fast"));

    await user.click(await screen.findByRole("tab", { name: "Test" }));
    await user.click(await screen.findByRole("radio", { name: "Preview" }));
    expect(await screen.findByText("Send up to 20 headers.")).toBeInTheDocument();

    await user.click(screen.getByRole("tab", { name: "Editor" }));
    await user.click(await screen.findByRole("treeitem", { name: "Add a fallback to Claude Haiku 4.5" }));
    await user.click(await screen.findByRole("menuitem", { name: "Fall back to a model" }));
    await user.click(screen.getByRole("tab", { name: "Test" }));
    expect(await screen.findByText("Fix the steps marked on the route first.")).toBeInTheDocument();
  });

  it("on a phone, moves the chosen step from its settings, without the menu on the canvas", async () => {
    asPhone();
    setUp({ one: planned() });
    const { user } = await renderApp(projectPath("models/aliases/al_fast"));
    await user.click((await screen.findAllByRole("treeitem", { name: stepName(/Claude Sonnet 4\.5/) }))[0] as HTMLElement);
    const names = () => screen.getAllByRole("treeitem").map((e) => e.getAttribute("aria-label"));
    const before = names();
    expect(screen.queryByRole("button", { name: "Try earlier" })).not.toBeInTheDocument();
    await user.click(await screen.findByRole("button", { name: "Try later" }));
    expect(names()).not.toEqual(before);
    // The step is the last now, so the button just pressed is gone and the other one has the focus.
    expect(screen.queryByRole("button", { name: "Try later" })).not.toBeInTheDocument();
    await waitFor(() => expect(screen.getByRole("button", { name: "Try earlier" })).toHaveFocus());
    await user.keyboard("{Enter}");
    expect(names()).toEqual(before);
    await waitFor(() => expect(screen.getByRole("button", { name: "Try later" })).toHaveFocus());
  });

  it("moves a fallback earlier or later and swaps a condition's branches from a step's actions", async () => {
    setUp({ one: planned() });
    on("PATCH", ONE_ALIAS, ({ body }: { body: { route: unknown } }) => ({ ...planned(), route: body.route }));
    const { user } = await renderApp(projectPath("models/aliases/al_fast"));

    const first = (await screen.findAllByRole("treeitem", { name: stepName(/Claude Sonnet 4\.5/) }))[0];
    await user.click(first as HTMLElement);
    await user.keyboard("{Shift>}{F10}{/Shift}");
    expect(screen.queryByRole("menuitem", { name: "Try earlier" })).not.toBeInTheDocument();
    await user.click(await screen.findByRole("menuitem", { name: "Try later" }));

    await user.click(screen.getAllByRole("treeitem", { name: stepName(/x-plan is enterprise/) })[0] as HTMLElement);
    await user.keyboard("{Shift>}{F10}{/Shift}");
    await user.click(await screen.findByRole("menuitem", { name: "Swap Then and Else" }));
    await user.click(screen.getByRole("button", { name: "Save" }));

    expect(await notifications().findByText("Alias fast saved")).toBeInTheDocument();
    const [body] = requests("PATCH", ONE_ALIAS).map(
      (r) => r.body as { route: { then: { type: string }; else: { model: string; fallback: { model: string } } } },
    );
    expect(body?.route.then.type).toBe("split");
    expect(body?.route.else.model).toBe("cm_haiku");
    expect(body?.route.else.fallback.model).toBe("cm_sonnet");
  });

  it("starts a new alias from a template and lets go of it once the route changes", async () => {
    signedIn();
    projectData({ aliases: [], models: models() });
    modelsApi({ models: models() });
    const { user } = await renderApp(projectPath("models/aliases/new"));

    const start = await screen.findByRole("combobox", { name: "Start from" });
    expect(start).toHaveTextContent("One model");
    const pick = async (name: RegExp) => {
      await user.click(screen.getByRole("combobox", { name: "Start from" }));
      await user.click(await screen.findByRole("option", { name }));
    };
    await pick(/A fallback chain/);
    expect(start).toHaveTextContent("A fallback chain");
    expect(await step(/Claude Sonnet 4\.5/)).toBeInTheDocument();
    expect(await step(/Claude Haiku 4\.5/)).toBeInTheDocument();
    expect(await step(/No model yet/)).toBeInTheDocument();

    await pick(/An A\/B test/);
    expect(await step(/By caller/)).toBeInTheDocument();
    await pick(/By a header/);
    expect(await step(/x-plan is enterprise/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Undo" }));
    expect(await step(/By caller/)).toBeInTheDocument();
    expect(screen.getByRole("combobox", { name: "Start from" })).toHaveTextContent("Your own route");
  });

  it("starts a new alias by difficulty, asking the project's decision model", async () => {
    signedIn();
    const luna = catalogueModel({
      id: "cm_luna",
      provider: "openai",
      model_id: "gpt-6-luna",
      labels_requests: true,
      effective: { ...catalogueModel().effective, display_name: "GPT-6 Luna", decisions: { only: true } },
    });
    projectData({ aliases: [], models: [...models(), luna] });
    modelsApi({ models: [...models(), luna] });
    const { user } = await renderApp(projectPath("models/aliases/new"));
    await user.click(await screen.findByRole("combobox", { name: "Start from" }));
    await user.click(await screen.findByRole("option", { name: /By difficulty/ }));
    const classify = await step(/simple or complex/);
    expect(classify).toHaveTextContent("Asks GPT-6 Luna");
    expect(screen.queryByRole("treeitem", { name: /^Model.*GPT-6 Luna/ })).not.toBeInTheDocument();
    await user.click(classify);
    const panel = screen.getByRole("complementary", { name: "Step settings" });
    expect(within(panel).getAllByRole("textbox", { name: "Requests that fit it" })[0]).toHaveValue(
      "Short questions, small edits and lookups that a small model answers well.",
    );
  });

  it("splits by a header and saves which header it reads", async () => {
    const split = () =>
      alias({
        route: {
          type: "split",
          by: "request",
          branches: [
            { weight: 50, step: modelRoute("cm_sonnet") },
            { weight: 50, step: modelRoute("cm_haiku") },
          ],
        },
      });
    setUp({ one: split() });
    on("PATCH", ONE_ALIAS, ({ body }: { body: { route: unknown } }) => ({ ...split(), route: body.route }));
    const { user } = await renderApp(projectPath("models/aliases/al_fast"));

    await user.click(await step(/Per request/));
    const panel = screen.getByRole("complementary", { name: "Step settings" });
    await user.click(within(panel).getByRole("radio", { name: "By header" }));
    expect(await step(/By header/)).toHaveTextContent("Name the header");
    const header = within(panel).getByRole("textbox", { name: /^Header/ });
    await user.type(header, "Authorization");
    expect(await within(panel).findByText("Routes can't read headers that carry credentials.")).toBeInTheDocument();
    await user.clear(header);
    await user.type(header, "X-User-Id");
    expect(header).toHaveValue("x-user-id");
    expect(await step(/By x-user-id/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Save" }));

    expect(await notifications().findByText("Alias fast saved")).toBeInTheDocument();
    const [body] = requests("PATCH", ONE_ALIAS).map((r) => r.body as { route: { by: string; header: string } });
    expect(body?.route).toMatchObject({ by: "header", header: "x-user-id" });
  });
});
