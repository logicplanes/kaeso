import { screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { RouteStep } from "~/api/generated/types";
import { USER, signedIn, whoAmI, without } from "~/test/fixtures";
import { alias, apiKey, catalogueModel, me, modelRoute, modelsApi, projectData, projectPath, serviceAccount } from "~/test/fixtures/project";
import { on, requests } from "~/test/network";
import { renderApp } from "~/test/render";

const ONE_ALIAS = "orgs/:org/projects/:project/aliases/:alias";

const models = () => [
  catalogueModel(),
  catalogueModel({ id: "cm_haiku", model_id: "claude-haiku-4-5", effective: { ...catalogueModel().effective, display_name: "Claude Haiku 4.5" } }),
];
const decider = () =>
  catalogueModel({
    id: "cm_luna",
    provider: "openai",
    model_id: "gpt-6-luna",
    egress_dialect: "openai_decisions",
    labels_requests: true,
    effective: { ...catalogueModel().effective, display_name: "GPT-6 Luna" },
  });

const routed = (route: RouteStep) =>
  alias({
    route,
    models: [
      { catalogue_model_id: "cm_sonnet", target: "anthropic/claude-sonnet-4-5" },
      { catalogue_model_id: "cm_haiku", target: "anthropic/claude-haiku-4-5" },
    ],
  });

const conditionRoute: RouteStep = {
  type: "condition",
  match: "all",
  rules: [{ field: "header", name: "x-plan", op: "equals", value: "paid" }],
  then: modelRoute("cm_sonnet"),
  else: modelRoute("cm_haiku"),
};

const splitRoute: RouteStep = {
  type: "split",
  by: "request",
  branches: [
    { weight: 80, step: modelRoute("cm_sonnet") },
    { weight: 20, step: modelRoute("cm_haiku") },
  ],
};

async function open(route: RouteStep, catalogue = models(), session = whoAmI()) {
  signedIn({ session });
  projectData({
    aliases: [routed(route)],
    models: catalogue,
    keys: [apiKey()],
    members: [me()],
    accounts: [serviceAccount()],
  });
  modelsApi({ models: catalogue });
  on("GET", ONE_ALIAS, routed(route));
  on("PATCH", ONE_ALIAS, ({ body }: { body: { route?: RouteStep } }) => routed(body.route ?? route));
  return renderApp(projectPath("models/aliases/al_fast"));
}

const panel = () => screen.getByRole("complementary", { name: "Step settings" });
const savedRoute = () => (requests("PATCH", ONE_ALIAS).at(-1)?.body as { route: RouteStep }).route;
const KIND = "^(?:Model|Condition|Split|Best|Classify|Start)";
const TRACE = "orgs/:org/projects/:project/aliases/trace";

const bestRoute: RouteStep = {
  type: "best",
  by: "latency",
  branches: [{ step: modelRoute("cm_sonnet") }, { step: modelRoute("cm_haiku") }],
  fallback: null,
  fall_back_on: ["unavailable", "limited", "unsupported"],
};
const step = (name: RegExp) => screen.findByRole("treeitem", { name: new RegExp(`${KIND}.*${name.source}`) });

async function choose(user: Awaited<ReturnType<typeof open>>["user"], control: HTMLElement, option: RegExp | string) {
  await user.click(control);
  await user.click(await screen.findByRole("option", { name: option }));
}

describe("route inspector", () => {
  it("edits a header rule, hides the value for presence, and combines rules", async () => {
    const { user } = await open(conditionRoute);
    await user.click(await step(/x-plan is paid/));
    const p = panel();
    const value = within(p).getByRole("textbox", { name: "Header value" });
    await user.clear(value);
    await user.type(value, "pro");
    expect(await step(/x-plan is pro/)).toBeInTheDocument();
    await choose(user, within(p).getByRole("combobox", { name: "Comparison" }), "Is sent");
    expect(within(p).queryByRole("textbox", { name: "Header value" })).not.toBeInTheDocument();
    expect(await step(/x-plan is sent/)).toBeInTheDocument();
    const name = within(p).getByRole("textbox", { name: "Header name" });
    await user.clear(name);
    await user.type(name, "Authorization");
    expect(await step(/authorization is sent/)).toHaveTextContent("Header carries credentials");
    await user.clear(name);
    await user.type(name, "x-team");

    await choose(user, within(p).getByRole("combobox", { name: "Comparison" }), "Is");
    expect(within(p).getByRole("textbox", { name: "Header value" })).toHaveValue("");
    await user.type(within(p).getByRole("textbox", { name: "Header value" }), "pro");
    await choose(user, within(p).getByRole("combobox", { name: "Comparison" }), "Contains");
    expect(within(p).getByRole("textbox", { name: "Header value" })).toHaveValue("pro");
    await choose(user, within(p).getByRole("combobox", { name: "Comparison" }), "Is sent");

    await user.click(within(p).getByRole("button", { name: "Add rule" }));
    expect(within(p).getByRole("radiogroup", { name: "How rules combine" })).toBeInTheDocument();
    await user.click(within(p).getByRole("radio", { name: "Any rule holds" }));
    await user.click(within(p).getByRole("radio", { name: "All rules hold" }));
    await user.click(within(p).getByRole("radio", { name: "Any rule holds" }));
    const second = within(p).getByRole("region", { name: "Rule 2" });
    await choose(user, within(second).getByRole("combobox", { name: "What the rule reads" }), "Feature");
    await choose(user, within(second).getByRole("combobox", { name: "What the rule reads" }), "Header");
    await user.type(within(second).getByRole("textbox", { name: "Header name" }), "x-b");
    await user.click(within(p).getByRole("button", { name: "Remove rule 2" }));
    expect(within(p).queryByRole("radiogroup", { name: "How rules combine" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(requests("PATCH", ONE_ALIAS)).toHaveLength(1));
    expect(savedRoute()).toMatchObject({ type: "condition", match: "any", rules: [{ field: "header", name: "x-team", op: "present", value: null }] });
  });

  it("reads formats, features and token counts", async () => {
    const { user } = await open(conditionRoute);
    await user.click(await step(/x-plan is paid/));
    const p = panel();
    const field = () => within(p).getByRole("combobox", { name: "What the rule reads" });

    await choose(user, field(), "API format");
    expect(await step(/Sent as Anthropic Messages/)).toBeInTheDocument();
    await choose(user, within(p).getByRole("combobox", { name: "Comparison" }), "Is none of");
    await user.click(within(p).getByRole("combobox", { name: "API formats" }));
    await user.click(await screen.findByRole("option", { name: "Anthropic Messages" }));
    await user.keyboard("{Escape}");
    expect(await step(/Not sent as/)).toHaveTextContent("Choose a format");

    await choose(user, field(), "Feature");
    expect(await step(/Uses Images/)).toBeInTheDocument();
    await choose(user, within(p).getByRole("combobox", { name: "Comparison" }), "Doesn't use");
    await choose(user, within(p).getByRole("combobox", { name: "Feature" }), "Tools");
    expect(await step(/Doesn't use Tools/)).toBeInTheDocument();

    await choose(user, field(), "Input tokens");
    const tokens = within(p).getByRole("spinbutton", { name: "Input tokens" });
    await user.clear(tokens);
    expect(await step(/0 input tokens or more/)).toHaveTextContent("Give a token count");
    await user.type(tokens, "2k000");
    await choose(user, within(p).getByRole("combobox", { name: "Comparison" }), "Fewer than");
    expect(await step(/Under 2,000 input tokens/)).toBeInTheDocument();
  });

  it("picks keys, members and service accounts by name", async () => {
    const { user } = await open(conditionRoute);
    await user.click(await step(/x-plan is paid/));
    const p = panel();
    const field = () => within(p).getByRole("combobox", { name: "What the rule reads" });
    for (const [kind, label, option, shown] of [
      ["API key", "API key", /checkout-web/, /Sent with checkout-web/],
      ["Member", "Member", /Ada Okafor/, /Sent by Ada Okafor/],
      ["Service account", "Service account", /ci-deploy/, /Sent by ci-deploy/],
    ] as const) {
      await choose(user, field(), kind);
      expect(await step(/Sent (with|by)/)).toHaveTextContent("Choose at least one");
      await user.click(within(p).getByRole("combobox", { name: label }));
      await user.click(await screen.findByRole("option", { name: option }));
      await user.keyboard("{Escape}");
      expect(await step(shown)).toBeInTheDocument();
    }
    await choose(user, within(p).getByRole("combobox", { name: "Comparison" }), "Is none of");
    expect(await step(/Not sent by ci-deploy/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(requests("PATCH", ONE_ALIAS)).toHaveLength(1));
    expect(savedRoute()).toMatchObject({ rules: [{ field: "service_account", op: "not_in", value: ["sa_deploy"] }] });
    expect(USER).toBeTruthy();
  });

  it("removes a condition and keeps one side", async () => {
    const { user } = await open(conditionRoute);
    await user.click(await step(/x-plan is paid/));
    await user.click(within(panel()).getByRole("button", { name: "Remove" }));
    await user.click(await screen.findByRole("menuitem", { name: "Remove, keep Else" }));
    await waitFor(() => expect(screen.queryByRole("treeitem", { name: /^Condition/ })).not.toBeInTheDocument());
    expect(await step(/Claude Haiku 4\.5/)).toBeInTheDocument();
    expect(screen.queryByRole("treeitem", { name: /^Model.*Claude Sonnet 4\.5/ })).not.toBeInTheDocument();
  });

  it("weighs a split's branches, adds and removes them, and shares evenly", async () => {
    const { user } = await open(splitRoute);
    await user.click(await step(/Per request/));
    const p = panel();
    await user.click(within(p).getByRole("radio", { name: "Per caller" }));
    expect(within(p).getByText("Each key, member or service account stays on one branch, for A/B tests.")).toBeInTheDocument();
    await user.click(within(p).getByRole("radio", { name: "Per request" }));
    await user.click(within(p).getByRole("radio", { name: "Per caller" }));
    const first = within(p).getByRole("spinbutton", { name: /Branch 1: Claude Sonnet 4\.5/ });
    await user.clear(first);
    await user.type(first, "70");
    expect(within(p).getByText("90%, not 100%")).toBeInTheDocument();
    expect(await step(/By caller/)).toHaveTextContent("Weights add up to 90%");
    await user.click(within(p).getByRole("button", { name: "Share evenly" }));
    expect(within(p).getByText("100%")).toBeInTheDocument();
    await user.click(within(p).getByRole("button", { name: "Add branch" }));
    const weights = () =>
      within(panel())
        .getAllByRole("spinbutton", { name: /Branch/ })
        .map((i) => (i as HTMLInputElement).value);
    await waitFor(() => expect(weights()).toEqual(["34", "33", "33"]));
    await user.click(await step(/No model yet/));
    await user.click(within(panel()).getByRole("button", { name: "Remove this branch" }));
    await user.click(await step(/By caller/));
    await user.click(within(panel()).getByRole("button", { name: "Add branch" }));
    await waitFor(() => expect(weights()).toEqual(["34", "33", "33"]));
    await user.click(within(panel()).getByRole("button", { name: "Remove branch 3" }));
    await waitFor(() => expect(weights()).toEqual(["67", "33"]));
    await user.click(within(panel()).getByRole("button", { name: "Remove" }));
    await user.click(await screen.findByRole("menuitem", { name: "Remove, keep the 33% branch" }));
    await waitFor(() => expect(screen.queryByRole("treeitem", { name: /^Split/ })).not.toBeInTheDocument());
  });

  it("chooses what a best step compares by, shows each branch's number, and adds branches and a fallback", async () => {
    on("POST", TRACE, ({ body }: { body: { route: { by: string } } }) => {
      const ranking = {
        path: "route",
        by: body.route.by,
        order: [1, 0],
        explored: false,
        measured: true,
        branches:
          body.route.by === "latency"
            ? [
                { catalogue_model_id: "cm_sonnet", value: 812, samples: 37 },
                { catalogue_model_id: "cm_haiku", value: 304, samples: 52 },
              ]
            : [
                { catalogue_model_id: "cm_sonnet", value: 3_000_000, samples: null },
                { catalogue_model_id: "cm_haiku", value: 1_000_000, samples: null },
              ],
      };
      return {
        steps: [
          { type: "best", branch: 1, ...ranking },
          { type: "model", path: "route.branches.1.step", catalogue_model_id: "cm_haiku", attempt: 1 },
        ],
        rankings: [ranking],
      };
    });
    const { user } = await open(bestRoute);
    await user.click(await step(/Lowest latency/));
    const p = panel();
    expect(await within(p).findByText("812 ms over 37 requests")).toBeInTheDocument();
    expect(within(p).getByText("304 ms over 52 requests")).toBeInTheDocument();
    expect(
      within(p).getByText(
        "For requests that aren't streamed, as set on the Test tab. A branch with under 5 recent requests gets a small share of requests so it is measured.",
      ),
    ).toBeInTheDocument();
    await choose(user, within(p).getByRole("combobox", { name: "Choose by" }), "Lowest cost");
    expect(await step(/Lowest cost/)).toBeInTheDocument();
    expect(await within(panel()).findByText("$0.003")).toBeInTheDocument();
    expect(within(panel()).getByText("$0.001")).toBeInTheDocument();
    expect(
      within(panel()).getByText("For a request of 1,000 input tokens, as set on the Test tab, and the output these models usually write."),
    ).toBeInTheDocument();
    await user.click(within(panel()).getByRole("button", { name: "Add branch" }));
    expect(within(panel()).getAllByText("Shown once the route is valid")).toHaveLength(3);
    await user.click(within(panel()).getByRole("button", { name: "Remove branch 3" }));
    await user.click(within(panel()).getByRole("checkbox", { name: /A rate limit or budget is reached/ }));
    await user.click(within(panel()).getByRole("button", { name: "Add a fallback model" }));
    await user.click(await step(/Lowest cost/));
    await user.click(within(panel()).getByRole("button", { name: "Remove" }));
    expect(await screen.findByRole("menuitem", { name: "Remove, keep Claude Haiku 4.5" })).toBeInTheDocument();
  });

  it("shows a viewer a full best step, its numbers for streamed requests, and when they can't be read", async () => {
    const branches = Array.from({ length: 8 }, (_, i) => ({ step: modelRoute(i % 2 ? "cm_haiku" : "cm_sonnet") }));
    const route: RouteStep = { ...bestRoute, by: "throughput", branches };
    signedIn({ projectRights: without("models.manage") });
    projectData({ aliases: [routed(route)], models: models(), keys: [apiKey()], members: [me()], accounts: [serviceAccount()] });
    modelsApi({ models: models() });
    on("GET", ONE_ALIAS, routed(route));
    const ranking = {
      path: "route",
      by: "throughput",
      order: branches.map((_, i) => i),
      explored: false,
      measured: false,
      branches: branches.map((b) => ({ catalogue_model_id: b.step.type === "model" ? b.step.model : null, value: null, samples: 0 })),
    };
    on("POST", TRACE, { steps: [{ type: "best", branch: 0, ...ranking }], rankings: [ranking] });
    const { user } = await renderApp(projectPath("models/aliases/al_fast"));
    await user.click(await screen.findByRole("tab", { name: "Test" }));
    await user.click(await screen.findByRole("radio", { name: "Preview" }));
    await user.click(await screen.findByRole("combobox", { name: "Uses" }));
    await user.click(await screen.findByRole("option", { name: "Streaming" }));
    await user.keyboard("{Escape}");
    await user.click(screen.getByRole("tab", { name: "Editor" }));
    await user.click(await step(/Most tokens per second/));
    const p = panel();
    expect(await within(p).findByText("Measurements can't be read now; requests take the branches in order.")).toBeInTheDocument();
    expect(
      within(p).getByText(
        "For streamed requests, as set on the Test tab. A branch with under 5 recent requests gets a small share of requests so it is measured.",
      ),
    ).toBeInTheDocument();
    expect(within(p).getAllByText("No number yet")).toHaveLength(8);
    expect(within(p).queryByRole("button", { name: /^(Add branch|Remove branch 1|Add a fallback model)$/ })).not.toBeInTheDocument();
  });

  it("shows a best step's numbers when the test request doesn't reach it", async () => {
    on("POST", TRACE, () => ({
      steps: [
        { type: "condition", path: "route", holds: false, rules: [false] },
        { type: "model", path: "route.else", catalogue_model_id: "cm_sonnet", attempt: 1 },
      ],
      rankings: [
        {
          path: "route.then",
          by: "least_busy",
          order: [0, 1],
          explored: false,
          measured: true,
          branches: [
            { catalogue_model_id: "cm_sonnet", value: 0, samples: null },
            { catalogue_model_id: "cm_haiku", value: 3, samples: null },
          ],
        },
      ],
    }));
    const { user } = await open({
      type: "condition",
      match: "all",
      rules: [{ field: "header", name: "x-plan", op: "equals", value: "paid" }],
      then: { ...bestRoute, by: "least_busy" },
      else: modelRoute("cm_sonnet"),
    });
    await user.click(await step(/Least busy/));
    expect(await within(panel()).findByText("3 in flight")).toBeInTheDocument();
    expect(within(panel()).getByText("0 in flight")).toBeInTheDocument();
  });

  it("sets a step's timeout and warns about a fallback it never reaches", async () => {
    const { user } = await open(modelRoute("cm_sonnet", modelRoute("cm_haiku")));
    await user.click(await step(/Claude Sonnet 4\.5/));
    const p = panel();
    const timeout = within(p).getByRole("spinbutton", { name: /Timeout in seconds/ });
    await user.type(timeout, "9000");
    expect(within(p).getByText("Enter 1 to 3600 seconds.")).toBeInTheDocument();
    await user.clear(timeout);
    await user.type(timeout, "30");
    for (const name of [/The provider is unavailable/, /A rate limit or budget is reached/, /The model can't take the request/])
      await user.click(within(p).getByRole("checkbox", { name }));
    expect(await step(/Claude Sonnet 4\.5/)).toHaveTextContent("Choose when it falls back");
    expect(within(p).getByText("Choose when it falls back")).toBeInTheDocument();
    await user.click(within(p).getByRole("checkbox", { name: /The provider is unavailable/ }));
    await user.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(requests("PATCH", ONE_ALIAS)).toHaveLength(1));
    expect(savedRoute()).toMatchObject({ timeout_seconds: 30, fall_back_on: ["unavailable"] });
  });

  it("sets how many times a step tries its model again, or leaves it to the project", async () => {
    const { user } = await open({ ...modelRoute("cm_sonnet", modelRoute("cm_haiku")), retries: 1 } as RouteStep);
    await user.click(await step(/Claude Sonnet 4\.5/));
    const tries = within(panel()).getByRole("combobox", { name: "Try again" });
    expect(tries).toHaveTextContent("Once");
    await user.click(tries);
    await user.click(await screen.findByRole("option", { name: "Twice" }));
    expect(await step(/Claude Sonnet 4\.5/)).toHaveTextContent("2 retries");
    await user.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(requests("PATCH", ONE_ALIAS)).toHaveLength(1));
    expect(savedRoute()).toMatchObject({ retries: 2 });
    expect((savedRoute() as { fallback: object }).fallback).not.toHaveProperty("retries");

    await user.click(within(panel()).getByRole("combobox", { name: "Try again" }));
    await user.click(await screen.findByRole("option", { name: "The project's setting" }));
    expect(await step(/Claude Sonnet 4\.5/)).not.toHaveTextContent("retr");
    await user.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(requests("PATCH", ONE_ALIAS)).toHaveLength(2));
    expect(savedRoute()).not.toHaveProperty("retries");
  });

  it("adds a fallback from the panel and warns when the name is a model's", async () => {
    const { user } = await open(modelRoute("cm_sonnet"));
    await user.click(await step(/Claude Sonnet 4\.5/));
    await user.click(within(panel()).getByRole("button", { name: "Add a fallback model" }));
    expect(await step(/No model yet/)).toHaveAttribute("aria-selected", "true");
    await user.click(screen.getByRole("treeitem", { name: /^Start/ }));
    const name = within(panel()).getByRole("textbox", { name: "Name" });
    await user.clear(name);
    await user.type(name, "claude-sonnet-4-5");
    expect(panel()).toHaveTextContent("Apps that send claude-sonnet-4-5 get this alias, not the model with the same name.");
    expect(within(panel()).getByText("1 step needs a fix before you can save.")).toBeInTheDocument();
    expect(within(panel()).getByRole("tab", { name: "Python" })).toBeInTheDocument();
  });

  it("shows apps the model API's own address when it has one", async () => {
    const { user } = await open(modelRoute("cm_sonnet"), models(), whoAmI({ api_url: "https://llm.example.com" }));
    await user.click(screen.getByRole("treeitem", { name: /^Start/ }));
    await waitFor(() => expect(panel()).toHaveTextContent("curl https://llm.example.com/v1/chat/completions"));
    expect(panel()).not.toHaveTextContent(window.location.origin);
  });

  it("names removed models and callers it can't find", async () => {
    const route: RouteStep = {
      type: "condition",
      match: "all",
      rules: [
        { field: "key", op: "in", value: ["key_gone"] },
        { field: "member", op: "in", value: ["usr_gone"] },
        { field: "service_account", op: "in", value: ["sa_gone"] },
      ],
      then: modelRoute("cm_gone"),
      else: modelRoute("cm_haiku"),
    };
    await open(route);
    expect(await step(/Sent with key_gone/)).toHaveTextContent("All of 3 rules");
    expect(await step(/Removed model/)).toHaveTextContent("Model removed");
  });
});

const classifyRoute: RouteStep = {
  type: "classify",
  model: "cm_luna",
  question: "Which of these describes the request best?",
  branches: [
    { label: "simple", description: "Short questions a small model answers well.", step: modelRoute("cm_haiku") },
    { label: "complex", description: "Long reasoning and code across files.", step: modelRoute("cm_sonnet") },
  ],
  else: modelRoute("cm_sonnet"),
  reads: "last_message",
  system: false,
  max_input_tokens: 2000,
  timeout_ms: 1500,
};

describe("classify steps in the inspector", () => {
  it("edits a step's labels, what it reads and how long it waits, and saves them", async () => {
    const { user } = await open(classifyRoute, [...models(), decider()]);
    const node = await step(/simple or complex/);
    expect(node).toHaveTextContent("Asks GPT-6 Luna");
    expect(screen.getByRole("treeitem", { name: /^Model.*Claude Haiku 4\.5/ })).toBeInTheDocument();
    await user.click(node);
    const p = panel();
    expect(within(p).getByRole("button", { name: /^Decision model/ })).toHaveTextContent("GPT-6 Luna");
    expect(within(p).getByText("Label 1: Claude Haiku 4.5")).toBeInTheDocument();

    const names = () => within(panel()).getAllByRole("textbox", { name: "Name" }) as HTMLInputElement[];
    const [first] = names();
    if (!first) throw new Error("no label field");
    await user.clear(first);
    await user.type(first, "Quick Q");
    expect(first).toHaveValue("quick-q");
    expect(await step(/quick-q or complex/)).toBeInTheDocument();
    const least = within(p).getAllByRole("spinbutton", { name: /Least probability/ })[0];
    if (!least) throw new Error("no probability field");
    await user.type(least, "180");
    expect(least).toHaveValue("18");

    await user.click(within(p).getByRole("button", { name: "Add label" }));
    expect(await step(/quick-q or complex/)).toHaveTextContent("Name each label");
    expect(screen.getByRole("button", { name: "Save" })).toHaveAttribute("aria-disabled", "true");
    await user.type(names()[2] ?? first, "complex");
    expect(names()[2]).toHaveAccessibleDescription("Labels must differ");
    expect(names()[1]).not.toHaveAccessibleDescription("Labels must differ");
    await user.clear(names()[2] ?? first);
    await user.type(names()[2] ?? first, "code");
    const descriptions = within(panel()).getAllByRole("textbox", { name: "Requests that fit it" });
    await user.type(descriptions[2] ?? first, "Writing or fixing code.");
    await user.click(within(panel()).getByRole("button", { name: "Remove label 2" }));
    await user.click(await step(/No model yet/));
    await user.click(within(panel()).getByRole("button", { name: /^Model/ }));
    await user.click(await screen.findByRole("option", { name: /Claude Sonnet 4\.5/ }));
    await user.click(await step(/quick-q or code/));

    await choose(user, within(panel()).getByRole("combobox", { name: /Reads/ }), "Every message");
    expect(within(panel()).getByText("Everything the user wrote, its start and end kept when it's long.")).toBeInTheDocument();
    await user.click(within(panel()).getByRole("checkbox", { name: /Also read the system prompt/ }));
    await user.click(within(panel()).getByRole("button", { name: "Question and limits" }));
    const wait = within(panel()).getByRole("spinbutton", { name: /Wait for the label/ });
    await user.clear(wait);
    await user.type(wait, "50");
    expect(within(panel()).getByText("Enter 100 to 10,000 ms.")).toBeInTheDocument();
    await user.type(wait, "0");
    await user.type(within(panel()).getByRole("textbox", { name: /Question/ }), "How hard is this task?");

    await user.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(requests("PATCH", ONE_ALIAS)).toHaveLength(1));
    expect(savedRoute()).toMatchObject({
      type: "classify",
      model: "cm_luna",
      question: "How hard is this task?",
      branches: [
        { label: "quick-q", min_probability: 18, step: { model: "cm_haiku" } },
        { label: "code", description: "Writing or fixing code.", step: { model: "cm_sonnet" } },
      ],
      reads: "all_messages",
      system: true,
      timeout_ms: 500,
    });
  });

  it("offers only models that answer choice questions, and says when there is none", async () => {
    const { user } = await open({ ...classifyRoute, model: "cm_haiku" } as RouteStep, [...models(), decider()]);
    const node = await step(/simple or complex/);
    expect(node).toHaveTextContent("Choose a decision model");
    await user.click(node);
    await user.click(within(panel()).getByRole("button", { name: /^Decision model/ }));
    expect(await screen.findByRole("option", { name: /GPT-6 Luna/ })).toBeInTheDocument();
    expect(screen.queryByRole("option", { name: /Claude Sonnet 4\.5/ })).not.toBeInTheDocument();
    await user.click(screen.getByRole("option", { name: /GPT-6 Luna/ }));
    await waitFor(() => expect(node).not.toHaveTextContent("Choose a decision model"));
  });

  it("inserts a classify step before a model from its menu, keeping the model for Else, and flags values out of range", async () => {
    const { user } = await open(modelRoute("cm_sonnet"), [...models(), decider()]);
    await user.click(await step(/Claude Sonnet 4\.5/));
    await user.keyboard("{Shift>}{F10}{/Shift}");
    await user.click(await screen.findByRole("menuitem", { name: "Classify the request" }));
    const node = await step(/No labels yet/);
    expect(node).toHaveTextContent("No decision model yet");
    const p = panel();
    expect(within(p).getByRole("button", { name: /^Decision model/ })).not.toHaveTextContent("GPT-6 Luna");

    const least = within(p).getAllByRole("spinbutton", { name: /Least probability/ })[0];
    if (!least) throw new Error("no probability field");
    await user.type(least, "0");
    expect(within(p).getByText("Enter 1 to 99.")).toBeInTheDocument();
    await user.clear(least);
    expect(within(p).queryByText("Enter 1 to 99.")).not.toBeInTheDocument();

    const [description] = within(p).getAllByRole("textbox", { name: "Requests that fit it" });
    if (!description) throw new Error("no description field");
    await user.click(description);
    await user.paste("x".repeat(301));
    expect(within(p).getByText("Keep it to 300 characters.")).toBeInTheDocument();

    await user.click(within(p).getByRole("button", { name: "Question and limits" }));
    await user.click(within(p).getByRole("textbox", { name: /Question/ }));
    await user.paste("?".repeat(501));
    expect(within(p).getByText("Keep it to 500 characters.")).toBeInTheDocument();
    const tokens = within(p).getByRole("spinbutton", { name: /Most text read/ });
    await user.clear(tokens);
    expect(within(p).getByText("Enter 100 to 32,000 tokens.")).toBeInTheDocument();
    await user.type(tokens, "8000");
    expect(within(p).queryByText("Enter 100 to 32,000 tokens.")).not.toBeInTheDocument();
    expect(tokens).toHaveValue("8000");
  });

  it("says when no model of the project can label requests", async () => {
    const { user } = await open(classifyRoute);
    const node = await step(/simple or complex/);
    expect(node).toHaveTextContent("Removed model");
    await user.click(node);
    expect(within(panel()).getByText("No model in this project answers choice questions; add a decision model on the Models tab.")).toBeInTheDocument();
  });
});
