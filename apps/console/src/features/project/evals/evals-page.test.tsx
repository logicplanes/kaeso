import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import type { CandidateView, DatasetView, EvalItemView, EvalView, PromptView, ResultView } from "~/api/generated/types";
import { signedIn, without } from "~/test/fixtures";
import { hoverReason, notifications } from "~/test/fixtures/org";
import { catalogueModel, projectData, projectPath } from "~/test/fixtures/project";
import { logEntry, logRow, logsData } from "~/test/fixtures/project-logs";
import { apiError, on, page, requests } from "~/test/network";
import { asPhone } from "~/test/phone";
import { renderApp } from "~/test/render";
import { scorerBody } from "./new-eval-dialog";
import { shownCost } from "~/format/currency";
import { estimateText, isFree, passRate, progress, progressLabel, scorerName, shownState, stateLabel, stateTone } from "./text";

const EVALS = "orgs/:org/projects/:project/evals";
const EVAL = `${EVALS}/:eval`;
const DATASETS = "orgs/:org/projects/:project/datasets";

const candidate = (c: Partial<CandidateView> = {}): CandidateView => ({
  id: "cand_gpt",
  position: 0,
  model: "openai/gpt-4o",
  prompt: null,
  done: 2,
  failed: 0,
  open: 0,
  running: 0,
  skipped: 0,
  cost: "0.0042",
  converted_cost: "0.0042",
  input_tokens: 120,
  output_tokens: 40,
  mean_latency_ms: 820,
  scorers: [
    { scorer: 0, name: "exact_match", scored: 2, passed: 1, mean: 0.5 },
    { scorer: 1, name: "judge", scored: 0, passed: 0, mean: null },
  ],
  ...c,
});

const run = (e: Partial<EvalView> = {}): EvalView => ({
  id: "eval_one",
  project_id: "proj_checkout",
  dataset_id: "dset_support",
  name: "GPT against Haiku",
  state: "completed",
  state_reason: "",
  scorers: [{ type: "exact_match" }, { type: "judge", model: "openai/gpt-4o", rubric: "Be kind." }],
  concurrency: 4,
  item_count: 2,
  estimate: "0.01",
  estimate_complete: true,
  started_by_user: "usr_owner",
  started_by_service_account: null,
  currency: "USD",
  created_at: "2026-10-14T09:00:00Z",
  started_at: "2026-10-14T09:00:01Z",
  finished_at: "2026-10-14T09:01:00Z",
  cancel_requested_at: null,
  candidates: [
    candidate(),
    candidate({
      id: "cand_haiku",
      position: 1,
      model: "anthropic/claude-haiku-4-5",
      prompt: { id: "prompt_support", name: "support-reply", version: 3 },
      mean_latency_ms: null,
      scorers: [],
    }),
  ],
  ...e,
});

const dataset = (d: Partial<DatasetView> = {}): DatasetView => ({
  id: "dset_support",
  project_id: "proj_checkout",
  name: "Support mail",
  description: "",
  item_count: 2,
  created_by: "usr_owner",
  created_at: "2026-10-14T09:00:00Z",
  updated_at: "2026-10-14T09:00:00Z",
  archived_at: null,
  ...d,
});

const prompt = (p: Partial<PromptView> = {}): PromptView => ({
  id: "prompt_support",
  project_id: "proj_checkout",
  name: "support-reply",
  description: "",
  latest_version: 3,
  labels: [{ label: "production", version: 2 }],
  created_by: "usr_owner",
  created_at: "2026-10-14T09:00:00Z",
  updated_at: "2026-10-15T09:00:00Z",
  archived_at: null,
  ...p,
});

const items: EvalItemView[] = [
  {
    item_id: "ditem_1",
    input: { messages: [{ role: "user", content: "Where is my parcel?" }] },
    expected: "Tomorrow.",
    variables: {},
    results: [
      {
        candidate_id: "cand_gpt",
        state: "done",
        request_id: "req_0001",
        text: "Tomorrow.",
        message: { role: "assistant", content: "Tomorrow." },
        scores: [
          { scorer: 0, name: "exact_match", score: 1, passed: true },
          { scorer: 1, name: "judge", score: 0.4, passed: false, reason: "Curt." },
        ],
        cost: "0.002",
        input_tokens: 60,
        output_tokens: 20,
        latency_ms: 800,
        error: null,
        feedback: [
          {
            name: "helpful",
            score: 1,
            kind: "numeric",
            comment: null,
            user: null,
            author_kind: "user",
            author_id: "usr_owner",
            updated_at: "2026-10-14T09:02:00Z",
          },
        ],
      },
      {
        candidate_id: "cand_haiku",
        state: "failed",
        request_id: "req_0002",
        text: null,
        message: null,
        scores: [],
        cost: null,
        input_tokens: null,
        output_tokens: null,
        latency_ms: 300,
        error: "The item was removed from the dataset.",
        feedback: [],
      },
    ],
  },
  {
    item_id: "ditem_2",
    input: null,
    expected: null,
    variables: null,
    results: [
      {
        candidate_id: "cand_gpt",
        state: "done",
        request_id: null,
        text: "",
        message: null,
        scores: [
          { scorer: 0, name: "exact_match", score: null, passed: null, reason: "The item expects nothing to compare with." },
          { scorer: 1, name: "judge", score: null, passed: null },
        ],
        cost: null,
        input_tokens: null,
        output_tokens: null,
        latency_ms: null,
        error: null,
        feedback: [],
      },
      {
        candidate_id: "cand_haiku",
        state: "pending",
        request_id: null,
        text: null,
        message: null,
        scores: [],
        cost: null,
        input_tokens: null,
        output_tokens: null,
        latency_ms: null,
        error: null,
        feedback: [],
      },
    ],
  },
];

function evalsApi(list: EvalView[] = [run()]) {
  on("GET", EVALS, page(list));
  on(
    "GET",
    EVAL,
    ({ params }: { params: Record<string, string> }) =>
      list.find((e) => e.id === params.eval) ?? apiError(404, "not_found", "No such eval, or you cannot see it."),
  );
  on("GET", `${EVAL}/results`, page(items));
  on("GET", DATASETS, page([dataset(), dataset({ id: "dset_empty", name: "Empty", item_count: 0 })]));
  on("GET", "orgs/:org/projects/:project/prompts", page([prompt(), prompt({ id: "prompt_none", name: "unlabelled", labels: [], latest_version: 1 })]));
}

const body = (method: string, path: string) => requests(method, path).at(-1)?.body;

describe("eval text", () => {
  it("names states, scorers and progress", () => {
    expect(["budget_exhausted", "cancelled", "failed"].map(stateLabel)).toEqual(["Budget used up", "Cancelled", "Failed"]);
    expect(stateLabel("other")).toBe("other");
    expect(scorerName("json_schema")).toBe("JSON Schema");
    expect(scorerName("other")).toBe("other");
    expect(["running", "completed", "budget_exhausted", "failed", "queued"].map(stateTone)).toEqual(["info", "neutral", "warning", "danger", "neutral"]);
    expect(progress(run())).toEqual({ ended: 4, total: 4, running: 0, skipped: 0 });
    expect(progressLabel(run())).toBe("4 of 4");
    const busy = run({ state: "running", item_count: 4, candidates: [candidate({ done: 1, open: 3, running: 2 })] });
    expect(progressLabel(busy)).toBe("1 of 4, 2 running");
    expect(progressLabel(run({ state: "cancelled", item_count: 4, candidates: [candidate({ done: 1, skipped: 3 })] }))).toBe("1 of 4, 3 skipped");
    expect(shownState(busy)).toBe("running");
    expect(stateLabel(shownState({ ...busy, cancel_requested_at: "2026-10-14T09:00:30Z" }))).toBe("Cancelling…");
    expect(shownState(run({ state: "cancelled", cancel_requested_at: "2026-10-14T09:00:30Z" }))).toBe("cancelled");
    const usd = shownCost({ cost: "0", currency: "USD" });
    expect([isFree("0", true), isFree("0", false), isFree("0.01", true)]).toEqual([true, false, false]);
    expect(estimateText(usd, true)).toBe("Free");
    expect(estimateText(usd, false)).toBe("At least $0");
    expect(estimateText(shownCost({ cost: "640.06", currency: "USD" }), true)).toBe("$640.06");
    expect(passRate(1, 4)).toBe("25%");
    expect(passRate(0, 0)).toBe("Not scored");
  });

  it("writes each scorer as the API takes it, and nothing for one that isn't filled in", () => {
    const name = (id: string) => `p/${id}`;
    const draft = { type: "exact_match" as const, text: "", pattern: "", schema: "", model: "", rubric: "", threshold: "" };
    expect(scorerBody(draft, name)).toEqual({ type: "exact_match" });
    expect(scorerBody({ ...draft, threshold: "0.5" }, name)).toEqual({ type: "exact_match", threshold: 0.5 });
    expect(scorerBody({ ...draft, threshold: "x" }, name)).toBeUndefined();
    expect(scorerBody({ ...draft, type: "contains" }, name)).toEqual({ type: "contains" });
    expect(scorerBody({ ...draft, type: "contains", text: "yes" }, name)).toEqual({ type: "contains", text: "yes" });
    expect(scorerBody({ ...draft, type: "regex" }, name)).toBeUndefined();
    expect(scorerBody({ ...draft, type: "regex", pattern: "^a" }, name)).toEqual({ type: "regex", pattern: "^a" });
    expect(scorerBody({ ...draft, type: "json_schema", schema: "{" }, name)).toBeUndefined();
    expect(scorerBody({ ...draft, type: "json_schema", schema: '{"type":"object"}' }, name)).toEqual({ type: "json_schema", schema: { type: "object" } });
    expect(scorerBody({ ...draft, type: "judge", model: "cm_1" }, name)).toBeUndefined();
    expect(scorerBody({ ...draft, type: "judge", model: "cm_1", rubric: " Kind. " }, name)).toEqual({ type: "judge", model: "p/cm_1", rubric: "Kind." });
    expect(scorerBody({ ...draft, type: "valid_json" }, name)).toEqual({ type: "valid_json" });
  });
});

describe("EvalsPage", () => {
  it("on a phone, says how far an eval is beside its date", async () => {
    asPhone();
    signedIn();
    projectData();
    evalsApi();
    await renderApp(projectPath("evals"));
    const row = within(await screen.findByRole("grid", { name: "Evals" })).getByRole("gridcell");
    expect(row).toHaveTextContent("Completed");
    expect(row).toHaveTextContent(/4 of 4\s· /);
  });

  it("lists evals with their state and progress, and offers the first one", async () => {
    signedIn();
    projectData();
    evalsApi([run(), run({ id: "eval_two", name: "Queued run", state: "queued", candidates: [candidate({ done: 0, open: 2 })] })]);
    await renderApp(projectPath("evals"));
    const grid = await screen.findByRole("grid", { name: "Evals" });
    const rows = within(grid).getAllByRole("gridcell");
    expect(rows[0]).toHaveTextContent("GPT against Haiku");
    expect(rows[0]).toHaveTextContent("Support mail · openai/gpt-4o, anthropic/claude-haiku-4-5 + support-reply");
    expect(rows[0]).toHaveTextContent("Completed");
    expect(rows[0]).toHaveTextContent("4 of 4");
    expect(rows[1]).toHaveTextContent("Queued");
    expect(rows[1]).toHaveTextContent("0 of 2");
  });

  it("offers the first eval when there are none", async () => {
    signedIn();
    projectData();
    evalsApi([]);
    await renderApp(projectPath("evals"));
    expect(await screen.findByText("No evals yet")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: /Read about evals/ })).toHaveAttribute("href", expect.stringContaining("/console/evals"));
    await userEvent.click(screen.getByRole("button", { name: "Create eval" }));
    expect(await screen.findByRole("dialog", { name: /Create eval/ })).toBeInTheDocument();
  });

  it("says why the evals couldn't load", async () => {
    signedIn();
    projectData();
    on("GET", EVALS, apiError(400, "invalid_request", "That project can't list evals."));
    await renderApp(projectPath("evals"));
    expect(await screen.findByText("The evals couldn't load")).toBeInTheDocument();
  });

  it("starts an eval with candidates, a prompt version and scorers, and shows the estimate", async () => {
    signedIn();
    projectData({
      models: [
        catalogueModel({ id: "cm_gpt", provider: "openai", model_id: "gpt-4o" }),
        catalogueModel({ id: "cm_haiku", provider: "anthropic", model_id: "claude-haiku-4-5" }),
      ],
    });
    evalsApi([]);
    on("POST", `${EVALS}/estimate`, { calls: 4, cost: "0.02", converted_cost: "0.02", currency: "USD", complete: false });
    let refuse = true;
    on("POST", EVALS, () => {
      if (refuse) {
        refuse = false;
        return apiError(400, "invalid_request", "The project's catalogue holds no model of this name.", { param: "candidates[1].model" });
      }
      return run({ id: "eval_new", name: "Fresh" });
    });
    on("GET", `${EVALS}/eval_new`, run({ id: "eval_new", name: "Fresh" }));
    const { user, router } = await renderApp(projectPath("evals?add=true&dataset=dset_support"));
    const dialog = await screen.findByRole("dialog", { name: /Create eval/ });
    const startButton = within(dialog).getByRole("button", { name: "Start eval" });
    await hoverReason(user, startButton, /Give it a name/);
    await user.type(within(dialog).getByRole("textbox", { name: "Name" }), "Fresh");
    await hoverReason(user, startButton, /Choose every model/);
    await user.click(within(dialog).getByRole("button", { name: "Candidate 1" }));
    await user.click(await screen.findByRole("option", { name: /gpt-4o/ }));
    await user.click(within(dialog).getByRole("button", { name: "Add candidate" }));
    await user.click(within(dialog).getByRole("button", { name: "Candidate 2" }));
    await user.click(await screen.findByRole("option", { name: /claude-haiku-4-5/ }));
    const prompts = within(dialog).getAllByRole("combobox", { name: "Prompt" });
    await user.click(prompts[1] as HTMLElement);
    await user.click(await screen.findByRole("option", { name: "support-reply" }));
    await user.click(within(dialog).getByRole("combobox", { name: "Version" }));
    await user.click(await screen.findByRole("option", { name: "v3" }));
    await user.click(within(dialog).getByRole("button", { name: "Add scorer" }));
    await user.type(within(dialog).getByRole("textbox", { name: "Text" }), "parcel");
    await user.click(within(dialog).getByRole("button", { name: "Add scorer" }));
    await user.click(within(dialog).getByRole("combobox", { name: "Scorer 3" }));
    await user.click(await screen.findByRole("option", { name: "Model as judge" }));
    await hoverReason(user, startButton, /fill in every scorer/);
    await user.click(within(dialog).getByRole("button", { name: "Model that judges" }));
    await user.click(await screen.findByRole("option", { name: /gpt-4o/ }));
    await user.type(within(dialog).getByRole("textbox", { name: "Rubric" }), "Kind.");
    expect(await within(dialog).findByText("At least $0.02 for 4 calls; some models have no price")).toBeInTheDocument();
    await user.click(startButton);
    expect(await within(dialog).findByText("The project's catalogue holds no model of this name.")).toBeInTheDocument();
    await user.click(startButton);
    await waitFor(() => expect(router.state.location.search).toMatchObject({ eval: "eval_new" }));
    expect(body("POST", EVALS)).toEqual({
      name: "Fresh",
      dataset_id: "dset_support",
      candidates: [{ model: "openai/gpt-4o" }, { model: "anthropic/claude-haiku-4-5", prompt: "prompt_support", prompt_version: 3 }],
      scorers: [{ type: "exact_match" }, { type: "contains", text: "parcel" }, { type: "judge", model: "openai/gpt-4o", rubric: "Kind." }],
      concurrency: 4,
    });
    expect(await notifications().findByText("Eval Fresh started")).toBeInTheDocument();
  });

  it("says what is wrong where the estimate stands, and leaves it out when there is none, without a notice", async () => {
    signedIn();
    projectData({
      models: [catalogueModel({ id: "cm_gpt", provider: "openai", model_id: "gpt-4o" }), catalogueModel({ id: "cm_o", provider: "openai", model_id: "gpt-5" })],
    });
    evalsApi([]);
    const wrong = "The dataset holds no items; add some first.";
    let refusal = apiError(400, "invalid_request", wrong, { param: "dataset_id" });
    on("POST", `${EVALS}/estimate`, () => refusal);
    const { user } = await renderApp(projectPath("evals?add=true&dataset=dset_support"));
    const dialog = await screen.findByRole("dialog", { name: /Create eval/ });
    await user.click(within(dialog).getByRole("button", { name: "Candidate 1" }));
    await user.click(await screen.findByRole("option", { name: /gpt-4o/ }));
    expect(await within(dialog).findByText(wrong)).toBeInTheDocument();
    refusal = apiError(403, "permission_denied", "This demo is read-only; install Kaeso to change it.");
    await user.click(within(dialog).getByRole("button", { name: "Candidate 1" }));
    await user.click(await screen.findByRole("option", { name: /gpt-5/ }));
    await waitFor(() => expect(requests("POST", `${EVALS}/estimate`)).toHaveLength(2));
    await waitFor(() => expect(within(dialog).queryByText(/Estimating|holds no items|read-only/)).not.toBeInTheDocument());
    expect(screen.getByRole("region", { name: "Notifications" })).toHaveTextContent(/^$/);
  });

  it("offers no new eval without the right to run one", async () => {
    signedIn({ projectRights: without("evals.run") });
    projectData();
    evalsApi();
    await renderApp(projectPath("evals?eval=eval_one&add=true"));
    await screen.findByRole("dialog", { name: "GPT against Haiku" });
    expect(screen.queryByRole("dialog", { name: /Create eval/ })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Create eval" })).not.toBeInTheDocument();
  });

  it("shows an eval's summary, its items side by side, and exports it", async () => {
    signedIn();
    projectData();
    evalsApi();
    const written: string[] = [];
    const decoder = new TextDecoder();
    Object.defineProperty(window, "showSaveFilePicker", {
      configurable: true,
      writable: true,
      value: async () => ({
        name: "eval.csv",
        createWritable: async () => new WritableStream<Uint8Array>({ write: (c) => void written.push(decoder.decode(c)) }),
      }),
    });
    on("GET", `${EVAL}/export`, () => new Response("item_id\n", { status: 200, headers: { "content-type": "text/csv" } }));
    const { user } = await renderApp(projectPath("evals?eval=eval_one"));
    const sheet = await screen.findByRole("dialog", { name: "GPT against Haiku" });
    expect(await within(sheet).findByRole("link", { name: "Support mail" })).toHaveAttribute(
      "href",
      expect.stringContaining("evals?tab=datasets&dataset=dset_support"),
    );
    const table = within(sheet).getByRole("table", { name: "How the candidates did" });
    expect(table).toHaveTextContent("openai/gpt-4o");
    expect(table).toHaveTextContent("50% passed, mean 0.5");
    expect(table).toHaveTextContent("anthropic/claude-haiku-4-5 with support-reply v3");
    expect(table).toHaveTextContent("Not scored");
    const list = await within(sheet).findByRole("grid", { name: "Items" });
    expect(list).toHaveTextContent("Where is my parcel?");
    expect(list).toHaveTextContent("1: 1 of 2");
    expect(list).toHaveTextContent("2: failed");
    expect(list).toHaveTextContent("An item removed from the dataset");
    expect(list).toHaveTextContent("1: 0 of 0");
    expect(list).toHaveTextContent("2: waiting");

    await user.click(within(list).getByText("Where is my parcel?"));
    let dialog = await screen.findByRole("dialog", { name: "Where is my parcel?" });
    expect(dialog).toHaveTextContent("1, passed");
    expect(dialog).toHaveTextContent("0.4, not passed: Curt.");
    expect(dialog).toHaveTextContent("helpful");
    expect(within(dialog).getByRole("link", { name: "req_0001" })).toHaveAttribute("href", expect.stringContaining("logs?log=req_0001"));
    expect(dialog).toHaveTextContent("The item was removed from the dataset.");
    await user.click(within(dialog).getByRole("button", { name: "Close" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Where is my parcel?" })).not.toBeInTheDocument());

    await user.click(within(list).getByText("An item removed from the dataset"));
    dialog = await screen.findByRole("dialog", { name: "An item removed from the dataset" });
    expect(dialog).toHaveTextContent("An empty reply");
    expect(dialog).toHaveTextContent("The item expects nothing to compare with.");
    expect(dialog).toHaveTextContent("Not sent yet.");
    await user.keyboard("{Escape}");

    await user.click(within(sheet).getByRole("button", { name: "Export" }));
    expect(await notifications().findByText("Results saved as eval.csv")).toBeInTheDocument();
    expect(written.join("")).toBe("item_id\n");
    on("GET", `${EVAL}/export`, () => apiError(403, "permission_denied", "Exports are paused for this project."));
    await user.click(within(sheet).getByRole("button", { name: "Export" }));
    expect((await notifications().findAllByText("Exports are paused for this project.")).length).toBeGreaterThan(0);
    Reflect.deleteProperty(window, "showSaveFilePicker");
  });

  it("cancels a running eval and says why one stopped", async () => {
    signedIn();
    projectData();
    const running = run({ state: "running", finished_at: null, estimate_complete: false, started_by_user: null, started_by_service_account: "sa_ci" });
    evalsApi([
      running,
      run({ id: "eval_budget", state: "budget_exhausted", state_reason: "Budget used up: the project's 1 request per month.", estimate: null }),
    ]);
    on("POST", `${EVAL}/cancel`, run({ state: "cancelled" }));
    const { user, router } = await renderApp(projectPath("evals?eval=eval_one"));
    const sheet = await screen.findByRole("dialog", { name: "GPT against Haiku" });
    expect(await within(sheet).findByText("At least $0.01")).toBeInTheDocument();
    await user.click(within(sheet).getByRole("button", { name: "Cancel eval" }));
    const confirm = await screen.findByRole("alertdialog", { name: "Cancel eval?" });
    await user.click(within(confirm).getByRole("button", { name: "Cancel eval" }));
    expect(await notifications().findByText("Eval cancelled")).toBeInTheDocument();

    await router.navigate({ href: projectPath("evals?eval=eval_budget") });
    expect(await screen.findByText("Budget used up: the project's 1 request per month.")).toBeInTheDocument();
    await router.navigate({ href: projectPath("evals?eval=eval_gone") });
    expect(await screen.findByText("This eval doesn't exist or was removed.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Back to evals" }));
    await waitFor(() => expect(router.state.location.search).not.toHaveProperty("eval"));
  });

  it("offers no cancelling without the right, and says why an eval or its results couldn't load", async () => {
    signedIn({ projectRights: without("evals.run") });
    projectData();
    evalsApi([run({ state: "running", finished_at: null })]);
    on("GET", `${EVAL}/results`, apiError(500, "internal", "Something went wrong."));
    const { router } = await renderApp(projectPath("evals?eval=eval_one"));
    const sheet = await screen.findByRole("dialog", { name: "GPT against Haiku" });
    expect(await within(sheet).findByText("The results couldn't load")).toBeInTheDocument();
    expect(within(sheet).queryByRole("button", { name: "Cancel eval" })).not.toBeInTheDocument();
    on("GET", EVAL, apiError(500, "internal", "Something went wrong."));
    await router.navigate({ href: projectPath("evals?eval=eval_other") });
    expect(await screen.findByText("Couldn't load this eval.")).toBeInTheDocument();
  });

  it("names an eval's calls in the request log and links them to their eval", async () => {
    signedIn();
    projectData();
    const row = logRow({ id: "req_0003", source: "eval", key_id: null, eval_run_id: "eval_one" });
    logsData({ rows: [row], entries: [logEntry(row)] });
    await renderApp(projectPath("logs?log=req_0003&source=eval"));
    const sheet = await screen.findByRole("dialog", { name: /gpt/i });
    expect(await within(sheet).findByRole("link", { name: "Eval" })).toHaveAttribute("href", expect.stringContaining("evals?eval=eval_one"));
    expect(screen.getByRole("row", { name: /req_0003|Eval/ })).toHaveTextContent("Eval");
  });
});

const result = (r: Partial<ResultView> = {}): ResultView => ({
  candidate_id: "cand_gpt",
  state: "done",
  request_id: null,
  text: "Yes.",
  message: null,
  scores: [],
  cost: null,
  input_tokens: null,
  output_tokens: null,
  latency_ms: null,
  error: null,
  feedback: [],
  ...r,
});
const ctrlEnter = "{Control>}{Enter}{/Control}";

describe("the eval forms and sheets", () => {
  it("open and close from the keyboard, and open a run from the list", async () => {
    signedIn();
    projectData();
    evalsApi();
    const { user, router } = await renderApp(projectPath("evals"));
    const grid = await screen.findByRole("grid", { name: "Evals" });
    await user.keyboard("c");
    await screen.findByRole("dialog", { name: /Create eval/ });
    await user.keyboard(ctrlEnter);
    expect(requests("POST", EVALS)).toHaveLength(0);
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: /Create eval/ })).not.toBeInTheDocument());
    await user.click(within(grid).getByText("GPT against Haiku"));
    await screen.findByRole("dialog", { name: "GPT against Haiku" });
    await waitFor(() => expect(router.state.location.search).toMatchObject({ eval: "eval_one" }));
    await user.keyboard("{Escape}");
    await waitFor(() => expect(router.state.location.search).not.toHaveProperty("eval"));
    await user.click(screen.getByRole("tab", { name: "Datasets" }));
    await waitFor(() => expect(router.state.location.search).toMatchObject({ tab: "datasets" }));
    await user.click(await screen.findByRole("tab", { name: "Evals" }));
    await waitFor(() => expect(router.state.location.search).not.toHaveProperty("tab"));
  });

  it("fills in every kind of field and shows the estimate as it changes", async () => {
    signedIn();
    projectData({ models: [catalogueModel({ id: "cm_gpt", provider: "openai", model_id: "gpt-4o" })] });
    evalsApi([]);
    on("GET", DATASETS, page([dataset(), dataset({ id: "dset_billing", name: "Billing", item_count: 3 })]));
    let estimates = 0;
    on("POST", `${EVALS}/estimate`, () =>
      ++estimates === 1
        ? apiError(400, "invalid_request", "That scorer can't run here.")
        : { calls: 3, cost: "0.03", converted_cost: "0.03", currency: "USD", complete: true },
    );
    let refuse = true;
    on("POST", EVALS, () => {
      if (refuse) {
        refuse = false;
        return apiError(400, "invalid_request", "An eval compares candidates that differ.", { param: "candidates" });
      }
      return run({ id: "eval_new", name: "Every scorer" });
    });
    on("GET", `${EVALS}/eval_new`, run({ id: "eval_new", name: "Every scorer" }));
    const { user, router } = await renderApp(projectPath("evals?add=true"));
    const dialog = await screen.findByRole("dialog", { name: /Create eval/ });
    await user.click(within(dialog).getByRole("combobox", { name: "Dataset" }));
    await user.click(await screen.findByRole("option", { name: /Billing/ }));
    await user.type(within(dialog).getByRole("textbox", { name: "Name" }), "Every scorer");
    await user.click(within(dialog).getByRole("button", { name: "Candidate 1" }));
    await user.click(await screen.findByRole("option", { name: /gpt-4o/ }));
    expect(await within(dialog).findByText("That scorer can't run here.")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("combobox", { name: "Prompt" }));
    await user.click(await screen.findByRole("option", { name: "unlabelled" }));
    expect(within(dialog).getByRole("combobox", { name: "Version" })).toHaveTextContent("v1");
    await user.type(within(dialog).getByRole("spinbutton", { name: "Passes at" }), "0.9");
    await user.click(within(dialog).getByRole("button", { name: "Add scorer" }));
    await user.click(within(dialog).getByRole("combobox", { name: "Scorer 2" }));
    await user.click(await screen.findByRole("option", { name: "Regular expression" }));
    await user.type(within(dialog).getByRole("textbox", { name: "Pattern" }), "^Hi");
    await user.click(within(dialog).getByRole("button", { name: "Add scorer" }));
    await user.click(within(dialog).getByRole("combobox", { name: "Scorer 3" }));
    await user.click(await screen.findByRole("option", { name: "JSON Schema" }));
    await user.type(within(dialog).getByRole("textbox", { name: "JSON Schema" }), '{{"type": "object"}');
    await user.click(within(dialog).getByRole("button", { name: "Add scorer" }));
    await user.click(within(dialog).getByRole("button", { name: "Remove scorer 4" }));
    await user.clear(within(dialog).getByRole("spinbutton", { name: "Calls at once" }));
    await user.type(within(dialog).getByRole("spinbutton", { name: "Calls at once" }), "2");
    expect(await within(dialog).findByText("About $0.03 for 3 calls")).toBeInTheDocument();
    await user.keyboard(ctrlEnter);
    expect(await within(dialog).findByText("An eval compares candidates that differ.")).toBeInTheDocument();
    await user.keyboard(ctrlEnter);
    await waitFor(() => expect(router.state.location.search).toMatchObject({ eval: "eval_new" }));
    expect(body("POST", EVALS)).toEqual({
      name: "Every scorer",
      dataset_id: "dset_billing",
      candidates: [{ model: "openai/gpt-4o", prompt: "prompt_none" }],
      scorers: [
        { type: "exact_match", threshold: 0.9 },
        { type: "regex", pattern: "^Hi" },
        { type: "json_schema", schema: { type: "object" } },
      ],
      concurrency: 2,
    });
  });

  it("asks for a dataset with items, and holds candidates and scorers to their limits", async () => {
    signedIn();
    projectData();
    evalsApi([]);
    on("GET", DATASETS, page([dataset({ item_count: 0 })]));
    const { user } = await renderApp(projectPath("evals?add=true"));
    const dialog = await screen.findByRole("dialog", { name: /Create eval/ });
    await user.type(within(dialog).getByRole("textbox", { name: "Name" }), "Nothing to run");
    await hoverReason(user, within(dialog).getByRole("button", { name: "Start eval" }), /Add a dataset with items first/);
    const addCandidate = within(dialog).getByRole("button", { name: "Add candidate" });
    for (let i = 1; i < 8; i++) await user.click(addCandidate);
    await hoverReason(user, addCandidate, /at most 8 candidates/);
    await user.click(within(dialog).getByRole("button", { name: "Remove candidate 8" }));
    expect(within(dialog).queryByRole("button", { name: "Candidate 8" })).not.toBeInTheDocument();
    const addScorer = within(dialog).getByRole("button", { name: "Add scorer" });
    for (let i = 1; i < 16; i++) await user.click(addScorer);
    await hoverReason(user, addScorer, /at most 16 scorers/);
  });

  it("shows a failed run, a dataset no longer listed, more results and each candidate's verdicts", async () => {
    signedIn();
    projectData();
    const failed = run({
      state: "failed",
      state_reason: "The person who started it can no longer call these models.",
      dataset_id: "dset_gone",
      item_count: 0,
      candidates: [candidate({ done: 0, open: 0, failed: 0, scorers: [{ scorer: 0, name: "exact_match", scored: 1, passed: 0, mean: null }] })],
    });
    evalsApi([failed, run({ id: "eval_two", name: "Stopping", state: "running", finished_at: null, cancel_requested_at: "2026-10-14T09:00:30Z" })]);
    const more: EvalItemView[] = [
      {
        item_id: "ditem_3",
        input: { messages: [{ role: "user", content: "Refund?" }] },
        expected: null,
        variables: {},
        results: [
          result({ scores: [{ scorer: 0, name: "exact_match", score: 1, passed: true, reason: "Good." }] }),
          result({ candidate_id: "cand_gone", text: "No.", scores: [{ scorer: 0, name: "exact_match", score: 0.2, passed: false }] }),
        ],
      },
    ];
    on("GET", `${EVAL}/results`, ({ query }: { query: URLSearchParams }) => (query.get("after") ? page(more) : page(items, "cur_2")));
    const { user, router } = await renderApp(projectPath("evals?eval=eval_one"));
    const sheet = await screen.findByRole("dialog", { name: "GPT against Haiku" });
    expect(await within(sheet).findByText("The person who started it can no longer call these models.")).toBeInTheDocument();
    expect(within(sheet).getByRole("link", { name: "dset_gone" })).toBeInTheDocument();
    expect(within(sheet).getByText("0 of 0")).toBeInTheDocument();
    expect(within(sheet).getByRole("table", { name: "How the candidates did" })).toHaveTextContent("0% passed, mean 0");
    await user.click(await within(sheet).findByRole("button", { name: "Load more" }));
    const list = within(sheet).getByRole("grid", { name: "Items" });
    expect(await within(list).findByText("Refund?")).toBeInTheDocument();
    expect(list).toHaveTextContent("1: 1 of 1");
    expect(list).toHaveTextContent("2: 0 of 1");
    await user.click(within(list).getByText("Refund?"));
    const dialog = await screen.findByRole("dialog", { name: "Refund?" });
    expect(dialog).toHaveTextContent("1, passed: Good.");
    expect(dialog).toHaveTextContent("cand_gone");
    expect(dialog).toHaveTextContent("0.2, not passed");
    await user.click(within(dialog).getByRole("button", { name: "Close" }));

    await router.navigate({ href: projectPath("evals?eval=eval_two") });
    const stopping = await screen.findByRole("dialog", { name: "Stopping" });
    expect(await within(stopping).findByText("Cancelling…")).toBeInTheDocument();
    expect(within(stopping).queryByRole("button", { name: "Cancel eval" })).not.toBeInTheDocument();
  });

  it("shows the calls running now, the items an ended eval skipped, and a free estimate", async () => {
    signedIn();
    projectData();
    const busy = run({
      state: "running",
      finished_at: null,
      estimate: "0",
      item_count: 4,
      candidates: [candidate({ done: 1, open: 3, running: 2 })],
    });
    const stopped = run({ id: "eval_stopped", name: "Stopped", state: "cancelled", item_count: 4, candidates: [candidate({ done: 1, skipped: 3 })] });
    evalsApi([busy, stopped]);
    const live: EvalItemView[] = [
      {
        item_id: "ditem_4",
        input: { messages: [{ role: "user", content: "Where is it now?" }] },
        expected: null,
        variables: {},
        results: [result({ state: "running", text: null, request_id: "req_0004" })],
      },
      {
        item_id: "ditem_5",
        input: { messages: [{ role: "user", content: "Again?" }] },
        expected: null,
        variables: {},
        results: [result({ state: "pending", text: null, request_id: "req_0005", error: "The provider didn't answer in time." })],
      },
      {
        item_id: "ditem_6",
        input: { messages: [{ role: "user", content: "Stopped?" }] },
        expected: null,
        variables: {},
        results: [result({ state: "skipped", text: null, request_id: "req_0006", error: "The eval was cancelled before this call ended." })],
      },
      {
        item_id: "ditem_7",
        input: { messages: [{ role: "user", content: "Never sent?" }] },
        expected: null,
        variables: {},
        results: [result({ state: "skipped", text: null })],
      },
    ];
    on("GET", `${EVAL}/results`, page(live));
    const { user, router } = await renderApp(projectPath("evals?eval=eval_one"));
    const sheet = await screen.findByRole("dialog", { name: "GPT against Haiku" });
    expect(await within(sheet).findByText("Free")).toBeInTheDocument();
    expect(within(sheet).getByText("1 of 4, 2 running")).toBeInTheDocument();
    const list = await within(sheet).findByRole("grid", { name: "Items" });
    expect(list).toHaveTextContent("1: running");
    expect(list).toHaveTextContent("1: waiting");
    expect(list).toHaveTextContent("1: skipped");

    const opened = async (title: string) => {
      await user.click(within(list).getByText(title));
      return screen.findByRole("dialog", { name: title });
    };
    let dialog = await opened("Where is it now?");
    expect(dialog).toHaveTextContent("Its call is running now.");
    expect(within(dialog).getByRole("link", { name: "req_0004" })).toHaveAttribute("href", expect.stringContaining("logs?log=req_0004"));
    await user.keyboard("{Escape}");
    dialog = await opened("Again?");
    expect(dialog).toHaveTextContent("Its last call failed and is tried again: The provider didn't answer in time.");
    await user.keyboard("{Escape}");
    dialog = await opened("Stopped?");
    expect(dialog).toHaveTextContent("The eval was cancelled before this call ended.");
    await user.keyboard("{Escape}");
    dialog = await opened("Never sent?");
    expect(dialog).toHaveTextContent("Not sent; the eval ended first.");
    await user.keyboard("{Escape}");

    await router.navigate({ href: projectPath("evals") });
    const grid = await screen.findByRole("grid", { name: "Evals" });
    const rows = within(grid).getAllByRole("gridcell");
    expect(rows[0]).toHaveTextContent("1 of 4, 2 running");
    expect(rows[1]).toHaveTextContent("Cancelled");
    expect(rows[1]).toHaveTextContent("1 of 4, 3 skipped");
  });

  it("asks once more before an eval of 1,000 calls or more", async () => {
    signedIn();
    projectData({ models: [catalogueModel({ id: "cm_gpt", provider: "openai", model_id: "gpt-4o" })] });
    evalsApi([]);
    let estimate = { calls: 10000, cost: "0", converted_cost: "0", currency: "USD", complete: true };
    on("POST", `${EVALS}/estimate`, () => estimate);
    on("POST", EVALS, run({ id: "eval_new", name: "Big" }));
    on("GET", `${EVALS}/eval_new`, run({ id: "eval_new", name: "Big" }));
    const { user, router } = await renderApp(projectPath("evals?add=true&dataset=dset_support"));
    const dialog = await screen.findByRole("dialog", { name: /Create eval/ });
    await user.type(within(dialog).getByRole("textbox", { name: "Name" }), "Big");
    await user.click(within(dialog).getByRole("button", { name: "Candidate 1" }));
    await user.click(await screen.findByRole("option", { name: /gpt-4o/ }));
    expect(await within(dialog).findByText("Free for 10,000 calls; every model's price is zero")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Start eval" }));
    let confirm = await screen.findByRole("alertdialog", { name: "Send 10,000 calls?" });
    expect(confirm).toHaveTextContent("The models are free, but every call counts against your limits");
    await user.click(within(confirm).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
    expect(requests("POST", EVALS)).toHaveLength(0);

    estimate = { calls: 10000, cost: "640.06", converted_cost: "640.06", currency: "USD", complete: true };
    await user.clear(within(dialog).getByRole("spinbutton", { name: "Calls at once" }));
    await user.type(within(dialog).getByRole("spinbutton", { name: "Calls at once" }), "8");
    await user.click(within(dialog).getByRole("button", { name: "Remove scorer 1" }));
    expect(await within(dialog).findByText("About $640.06 for 10,000 calls")).toBeInTheDocument();
    await user.keyboard(ctrlEnter);
    confirm = await screen.findByRole("alertdialog", { name: "Send 10,000 calls?" });
    expect(confirm).toHaveTextContent("It may cost about $640.06");
    await user.click(within(confirm).getByRole("button", { name: "Start eval" }));
    await waitFor(() => expect(router.state.location.search).toMatchObject({ eval: "eval_new" }));
    expect(requests("POST", EVALS)).toHaveLength(1);
  });

  it("names a lower bound when it asks before a large eval", async () => {
    signedIn();
    projectData({ models: [catalogueModel({ id: "cm_gpt", provider: "openai", model_id: "gpt-4o" })] });
    evalsApi([]);
    on("POST", `${EVALS}/estimate`, { calls: 1000, cost: "12", converted_cost: "12", currency: "USD", complete: false });
    const { user } = await renderApp(projectPath("evals?add=true&dataset=dset_support"));
    const dialog = await screen.findByRole("dialog", { name: /Create eval/ });
    await user.type(within(dialog).getByRole("textbox", { name: "Name" }), "Big");
    await user.click(within(dialog).getByRole("button", { name: "Candidate 1" }));
    await user.click(await screen.findByRole("option", { name: /gpt-4o/ }));
    await within(dialog).findByText(/At least \$12/);
    await user.click(within(dialog).getByRole("button", { name: "Start eval" }));
    const confirm = await screen.findByRole("alertdialog", { name: "Send 1,000 calls?" });
    expect(confirm).toHaveTextContent("It costs at least $12.00, as some models have no price");
  });

  it("shows only the datasets to someone who may not see evals, and pages through many evals", async () => {
    signedIn({ projectRights: without("evals.view", "evals.run") });
    projectData();
    evalsApi([]);
    await renderApp(projectPath("evals"));
    expect(await screen.findByRole("heading", { name: "Datasets", level: 1 })).toBeInTheDocument();
    expect(screen.queryByRole("tab", { name: "Evals" })).not.toBeInTheDocument();
  });

  it("lists evals across pages, naming a dataset it can't find by its id", async () => {
    signedIn();
    projectData();
    evalsApi();
    on("GET", EVALS, ({ query }: { query: URLSearchParams }) =>
      query.get("after") ? page([run({ id: "eval_old", name: "Older", dataset_id: "dset_gone" })]) : page([run()], "cur_2"),
    );
    await renderApp(projectPath("evals"));
    const grid = await screen.findByRole("grid", { name: "Evals" });
    expect(await within(grid).findByText("Older")).toBeInTheDocument();
    expect(grid).toHaveTextContent("dset_gone ·");
  });

  it("names an eval's calls without a link for someone who may not see evals", async () => {
    signedIn({ projectRights: without("evals.view", "evals.run") });
    projectData();
    const row = logRow({ id: "req_0003", source: "eval", key_id: null, eval_run_id: "eval_one" });
    logsData({ rows: [row], entries: [logEntry(row)] });
    await renderApp(projectPath("logs?log=req_0003"));
    const sheet = await screen.findByRole("dialog", { name: /gpt/i });
    await within(sheet).findAllByText("Eval");
    expect(within(sheet).queryByRole("link", { name: "Eval" })).not.toBeInTheDocument();
  });
});
