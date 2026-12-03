import { screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { CandidateView, DatasetView, EvalItemView, EvalView, PromptView } from "~/api/generated/types";
import { signedIn, without } from "~/test/fixtures";
import { hoverReason, notifications } from "~/test/fixtures/org";
import { catalogueModel, projectData, projectPath } from "~/test/fixtures/project";
import { logEntry, logRow, logsData } from "~/test/fixtures/project-logs";
import { apiError, on, page, requests } from "~/test/network";
import { renderApp } from "~/test/render";
import { scorerBody } from "./new-eval-dialog";
import { passRate, progress, scorerName, stateLabel, stateTone } from "./text";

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
    expect(stateLabel("budget_exhausted")).toBe("Budget used up");
    expect(stateLabel("other")).toBe("other");
    expect(scorerName("json_schema")).toBe("JSON Schema");
    expect(scorerName("other")).toBe("other");
    expect(["running", "completed", "budget_exhausted", "failed", "queued"].map(stateTone)).toEqual(["info", "success", "warning", "danger", "neutral"]);
    expect(progress(run())).toEqual({ ended: 4, total: 4 });
    expect(passRate(1, 4)).toBe("25%");
    expect(passRate(0, 0)).toBe("Not scored");
  });

  it("writes each scorer as the API takes it, and nothing for one that isn't filled in", () => {
    const name = (id: string) => `p/${id}`;
    const draft = { type: "exact_match" as const, text: "", pattern: "", schema: "", model: "", rubric: "", threshold: "" };
    expect(scorerBody(draft, name)).toEqual({ type: "exact_match" });
    expect(scorerBody({ ...draft, threshold: "0,5" }, name)).toEqual({ type: "exact_match", threshold: 0.5 });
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
    const dialog = await screen.findByRole("dialog", { name: /New eval/ });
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

  it("asks for the right to run an eval", async () => {
    signedIn({ projectRights: without("evals.run") });
    projectData();
    evalsApi();
    const { user } = await renderApp(projectPath("evals?eval=eval_one&add=true"));
    expect(screen.queryByRole("dialog", { name: /New eval/ })).not.toBeInTheDocument();
    await hoverReason(user, await screen.findByRole("button", { name: "New eval" }), /Run evals/);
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
    const confirm = await screen.findByRole("alertdialog", { name: "Cancel GPT against Haiku?" });
    await user.click(within(confirm).getByRole("button", { name: "Cancel eval" }));
    expect(await notifications().findByText("Eval cancelled")).toBeInTheDocument();

    await router.navigate({ href: projectPath("evals?eval=eval_budget") });
    expect(await screen.findByText("Budget used up: the project's 1 request per month.")).toBeInTheDocument();
    await router.navigate({ href: projectPath("evals?eval=eval_gone") });
    expect(await screen.findByText("This eval doesn't exist or was removed.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Back to evals" }));
    await waitFor(() => expect(router.state.location.search).not.toHaveProperty("eval"));
  });

  it("shows a cancel already asked for, and why an eval or its results couldn't load", async () => {
    signedIn({ projectRights: without("evals.run") });
    projectData();
    evalsApi([run({ state: "running", cancel_requested_at: "2026-10-14T09:00:30Z" })]);
    on("GET", `${EVAL}/results`, apiError(500, "internal", "Something went wrong."));
    const { user, router } = await renderApp(projectPath("evals?eval=eval_one"));
    const sheet = await screen.findByRole("dialog", { name: "GPT against Haiku" });
    expect(await within(sheet).findByText("The results couldn't load")).toBeInTheDocument();
    await hoverReason(user, within(sheet).getByRole("button", { name: "Cancel eval" }), /Run evals/);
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
