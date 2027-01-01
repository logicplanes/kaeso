import { describe, expect, it, vi } from "vitest";
import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { ORG, PROJECT, exchangeRates, myMembership, signedIn, without } from "~/test/fixtures";
import { hoverReason, notifications } from "~/test/fixtures/org";
import errors from "~/i18n/locales/en/errors.json";
import { apiError, on, page, requests } from "~/test/network";
import { KEY_NOT_ALLOWED, KEY_REFUSED } from "./responses";
import { asPhone } from "~/test/phone";
import { renderApp } from "~/test/render";
import { eventStream, playgroundModel, sse } from "~/test/fixtures/project-logs";

const MODELS = "orgs/:org/projects/:project/playground/models";
const RESPONSES = "orgs/:org/projects/:project/playground/responses";
const PLAYGROUND = `/orgs/${ORG}/projects/${PROJECT}/playground`;
const claude = playgroundModel({
  id: "cm_c",
  provider: "anthropic",
  model: "claude",
  model_id: "claude-opus-5-5",
  display_name: "Claude Opus 5.5",
  reasoning: true,
  efforts: ["low", "high"],
  takes_effort: true,
  temperature: false,
});
const reply = (text: string) =>
  eventStream(
    sse([
      { type: "response.created" },
      { type: "response.output_text.delta", item_id: "m", delta: text },
      { type: "response.completed", response: { usage: { input_tokens: 3, output_tokens: 2 } } },
    ]),
  );
const pointer = (fine: boolean) =>
  vi.spyOn(window, "matchMedia").mockImplementation(
    (query: string) =>
      ({
        matches: fine && query === "(pointer: fine)",
        media: query,
        addEventListener: () => undefined,
        removeEventListener: () => undefined,
      }) as unknown as MediaQueryList,
  );
const sentBodies = () => requests("POST", RESPONSES).map((r) => r.body as Record<string, unknown>);
const addColumn = () => screen.getAllByRole("button", { name: "Add column" })[0] as HTMLElement;
const EMPTY = "Send a prompt below to start.";

describe("PlaygroundPage", () => {
  it("puts the cursor in the prompt once the models are ready, with a mouse or trackpad", async () => {
    const media = pointer(true);
    signedIn();
    on("GET", MODELS, page([playgroundModel()]));
    await renderApp(PLAYGROUND);
    await waitFor(() => expect(screen.getByRole("textbox", { name: "Prompt" })).toHaveFocus());
    media.mockRestore();
  });

  it("leaves the prompt alone on a touch screen", async () => {
    const media = pointer(false);
    signedIn();
    on("GET", MODELS, page([playgroundModel()]));
    await renderApp(PLAYGROUND);
    await waitFor(() => expect(screen.getByRole("textbox", { name: "Prompt" })).toBeEnabled());
    expect(screen.getByRole("textbox", { name: "Prompt" })).not.toHaveFocus();
    media.mockRestore();
  });

  it("sends a prompt and streams the model's reply", async () => {
    signedIn();
    on("GET", MODELS, page([playgroundModel(), claude]));
    on("POST", RESPONSES, () => reply("Hello."));
    const { user } = await renderApp(PLAYGROUND);
    await screen.findByText("Claude Opus 5.5");
    await user.type(screen.getByRole("textbox", { name: "Prompt" }), "Hi");
    await user.click(screen.getByRole("button", { name: "Send" }));
    expect(await screen.findByText("Hello.")).toBeInTheDocument();
    const sent = requests("POST", RESPONSES);
    expect(sent.length).toBeGreaterThan(0);
    expect(JSON.stringify(sent[0]?.body)).toContain("Hi");
  });

  it("offers decision models, marked as such", async () => {
    signedIn();
    const jev = playgroundModel({ id: "cm_j", provider: "typesafe", model: "jev-1.14.0", model_id: "jev-1.14.0", display_name: "Jev 1.14", mode: "decision" });
    on("GET", MODELS, page([jev, claude]));
    const { user } = await renderApp(PLAYGROUND);
    await screen.findByText("Claude Opus 5.5");
    await user.click(screen.getByRole("button", { description: "Model" }));
    const listbox = await screen.findByRole("listbox");
    expect(within(listbox).getByRole("option", { name: /Jev 1.14 jev-1.14.0 Decisions/ })).toBeInTheDocument();
  });

  it("offers to add models when the project has none to try", async () => {
    signedIn();
    on("GET", MODELS, page([]));
    await renderApp(PLAYGROUND);

    expect(await screen.findByText("No models to try yet")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Add models" })).toHaveAttribute("href", `${PLAYGROUND.replace("/playground", "")}/models?add=true`);
    expect(screen.queryByRole("button", { name: "Add column" })).not.toBeInTheDocument();
  });

  it("doesn't offer to add models without the right", async () => {
    signedIn({ projectRights: without("models.manage") });
    on("GET", MODELS, page([]));
    await renderApp(PLAYGROUND);

    expect(await screen.findByText("No models to try yet")).toBeInTheDocument();
    expect(screen.queryByRole("link", { name: "Add models" })).not.toBeInTheDocument();
  });

  it("adds columns up to the limit, sends to each and removes one", async () => {
    signedIn();
    on(
      "GET",
      MODELS,
      page([playgroundModel(), claude, playgroundModel({ id: "cm_n", model_id: "gpt-5.4-nano", display_name: "GPT-5.4 nano", model: "gpt-5.4-nano" })]),
    );
    on("POST", RESPONSES, ({ body }: { body: unknown }) => reply(`From ${(body as { model: string }).model}.`));
    const { user, router } = await renderApp(PLAYGROUND);

    await screen.findByText("Claude Opus 5.5");
    await user.click(addColumn());
    await waitFor(() => expect(router.state.location.search).toEqual({ models: "anthropic/claude-opus-5-5,openai/gpt-5.4-mini" }));
    await user.click(addColumn());
    await user.click(addColumn());
    await waitFor(() => expect(screen.getAllByRole("button", { description: "Model" })).toHaveLength(4));
    const add = addColumn();
    expect(add).toHaveAttribute("aria-disabled", "true");
    await hoverReason(user, add, "Compare up to 4 at once");

    expect(screen.getByRole("textbox", { name: "Prompt" })).toHaveAttribute("placeholder", "Send a prompt to every model");
    await user.type(screen.getByRole("textbox", { name: "Prompt" }), "Hi");
    await user.click(screen.getByRole("button", { name: "Send" }));
    expect(await screen.findAllByText("From claude.")).toHaveLength(2);
    await waitFor(() => expect(sentBodies()).toHaveLength(4));

    await user.click(screen.getAllByRole("button", { name: "Remove Claude Opus 5.5" })[0] as HTMLElement);
    await waitFor(() => expect(screen.getAllByRole("button", { description: "Model" })).toHaveLength(3));
    expect(screen.getAllByText("From claude.")).toHaveLength(1);
    expect(screen.getByText("From gpt-5.4-mini.")).toBeInTheDocument();
    expect(router.state.location.search).toEqual({ models: "openai/gpt-5.4-mini,openai/gpt-5.4-nano,anthropic/claude-opus-5-5" });
  });

  it("switches a column's model and marks models without a provider key", async () => {
    signedIn();
    on(
      "GET",
      MODELS,
      page([
        playgroundModel(),
        playgroundModel({ id: "cm_x", provider: "anthropic", model_id: "claude-x", display_name: "Claude X", provider_key: false }),
        playgroundModel({ id: "cm_i", model: "gpt-image-2", model_id: "gpt-image-2", display_name: "GPT Image 2", mode: "image", needs_api_key: true }),
        claude,
      ]),
    );
    const { user, router } = await renderApp(PLAYGROUND);

    await screen.findByText("Claude Opus 5.5");
    await user.click(screen.getByRole("button", { description: "Model" }));
    const listbox = await screen.findByRole("listbox");
    expect(within(listbox).getByRole("option", { name: /Claude X No Anthropic key/ })).toHaveAttribute("aria-disabled", "true");
    expect(within(listbox).getByRole("option", { name: /GPT Image 2 Needs an API key/ })).toHaveAttribute("aria-disabled", "true");
    await user.click(within(listbox).getByRole("option", { name: /GPT-5.4 mini/ }));
    await user.click(screen.getByRole("button", { description: "Model" }));
    const recent = within(await screen.findByRole("listbox")).getByRole("group", { name: "Recent" });
    expect(within(recent).getByRole("option", { name: /GPT-5.4 mini/ })).toHaveAttribute("aria-selected", "true");
    await user.click(within(screen.getByRole("group", { name: "Anthropic" })).getByRole("option", { name: /Claude Opus 5.5/ }));
    await waitFor(() => expect(router.state.location.search).toEqual({ models: "anthropic/claude-opus-5-5" }));
  });

  it("keeps the model just chosen when a column is added before the page catches up", async () => {
    signedIn();
    on(
      "GET",
      MODELS,
      page([playgroundModel(), claude, playgroundModel({ id: "cm_n", model_id: "gpt-5.4-nano", display_name: "GPT-5.4 nano", model: "gpt-5.4-nano" })]),
    );
    const { user, router } = await renderApp(PLAYGROUND);

    await screen.findByText("Claude Opus 5.5");
    await user.click(screen.getByRole("button", { description: "Model" }));
    const nano = within(await screen.findByRole("listbox")).getByRole("option", { name: /GPT-5.4 nano/ });
    act(() => {
      fireEvent.click(nano);
      fireEvent.click(addColumn());
    });
    await waitFor(() => expect(router.state.location.search).toEqual({ models: "openai/gpt-5.4-nano,anthropic/claude-opus-5-5" }));
  });

  it("greys out models the provider doesn't serve and never adds one", async () => {
    signedIn();
    on(
      "GET",
      MODELS,
      page([
        playgroundModel({ id: "cm_g", provider: "groq", model_id: "llama-3.1-8b-instant", display_name: "Llama 3.1 8B", availability: "unavailable" }),
        playgroundModel(),
      ]),
    );
    const { user, router } = await renderApp(PLAYGROUND);

    expect(await screen.findByText("GPT-5.4 mini")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { description: "Model" }));
    const llama = within(await screen.findByRole("listbox")).getByRole("option", { name: /Llama 3.1 8B/ });
    expect(llama).toHaveAttribute("aria-disabled", "true");
    expect(llama).toHaveTextContent("The provider doesn't serve it");
    await user.keyboard("{Escape}{Escape}");
    await user.click(addColumn());
    await waitFor(() => expect(router.state.location.search).toEqual({ models: "openai/gpt-5.4-mini,openai/gpt-5.4-mini" }));
  });

  it("says the models couldn't load instead of offering none", async () => {
    signedIn();
    on("GET", MODELS, apiError(503, "unavailable", "Kaeso can't reach its database right now; try again shortly."));
    await renderApp(PLAYGROUND);

    const select = await screen.findByRole("button", { description: "Model" });
    await waitFor(() => expect(select).toHaveTextContent("The models couldn't load"));
    expect(select).toBeDisabled();
  });

  it("asks for a model when the link names one the project doesn't have", async () => {
    signedIn();
    on("GET", MODELS, page([playgroundModel()]));
    await renderApp(`${PLAYGROUND}?models=openai/gone-model`);

    const select = await screen.findByRole("button", { description: "Model" });
    expect(select).toHaveTextContent("Choose a model");
    expect(screen.getByRole("textbox", { name: "Prompt" })).toBeDisabled();
    expect(screen.getByRole("textbox", { name: "Prompt" })).toHaveAttribute("placeholder", "Choose a model");
  });

  it("sends the parameters from the link and keeps them in step with it", async () => {
    signedIn();
    on("GET", MODELS, page([claude]));
    on("POST", RESPONSES, () => reply("Brief."));
    const { user, router } = await renderApp(`${PLAYGROUND}?system=Be%20brief.&max_tokens=200&effort=high&summary=concise`);

    await screen.findByText("Claude Opus 5.5");
    await user.type(screen.getByRole("textbox", { name: "Prompt" }), "Hi");
    await user.click(screen.getByRole("button", { name: "Send" }));
    await screen.findByText("Brief.");
    expect(sentBodies()[0]).toMatchObject({ instructions: "Be brief.", max_output_tokens: 200, reasoning: { effort: "high", summary: "concise" } });

    await router.navigate({ to: "/orgs/$org/projects/$project/playground", params: { org: ORG, project: PROJECT }, search: { system: "Be kind." } });
    await user.click(screen.getByRole("button", { name: "Parameters" }));
    const dialog = await screen.findByRole("dialog", { name: "Parameters" });
    expect(within(dialog).getByRole("textbox", { name: "System instructions" })).toHaveValue("Be kind.");
    await user.clear(within(dialog).getByRole("textbox", { name: "System instructions" }));
    await user.type(within(dialog).getByRole("textbox", { name: "System instructions" }), "Be terse.");
    await waitFor(() => expect(router.state.location.search).toEqual({ system: "Be terse." }));
  });

  it("brings back an unsent draft and keeps what is typed", async () => {
    signedIn();
    on("GET", MODELS, page([playgroundModel()]));
    window.localStorage.setItem(`kaeso:playground-draft:${PROJECT}`, "Unsent question");
    const { user } = await renderApp(PLAYGROUND);

    const prompt = await screen.findByRole("textbox", { name: "Prompt" });
    expect(prompt).toHaveValue("Unsent question");
    await user.type(prompt, " again");
    expect(prompt).toHaveValue("Unsent question again");
    expect(window.localStorage.getItem(`kaeso:playground-draft:${PROJECT}`)).toBe("Unsent question again");
  });

  it.each([
    ["refused the project's", "errors.providerKeyRefused", KEY_REFUSED],
    ["doesn't allow the request with the project's", "errors.providerKeyNotAllowed", KEY_NOT_ALLOWED],
  ] as const)("leads to the provider keys when the provider %s", async (_, key, said) => {
    // The gateway's tests hold its sentences to this catalogue, so the link can't miss them.
    expect(errors[key]).toBe(said);
    signedIn();
    on("GET", MODELS, page([playgroundModel()]));
    on("POST", RESPONSES, apiError(502, "provider_error", said));
    const { user } = await renderApp(PLAYGROUND);
    await screen.findByText("GPT-5.4 mini");
    await user.type(screen.getByRole("textbox", { name: "Prompt" }), "Hi");
    await user.click(screen.getByRole("button", { name: "Send" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(said);
    expect(screen.getByRole("link", { name: "Open provider keys" })).toHaveAttribute("href", `/orgs/${ORG}/providers`);
  });

  it("retries a failed reply and clears the threads", async () => {
    signedIn();
    on("GET", MODELS, page([playgroundModel()]));
    let calls = 0;
    on("POST", RESPONSES, () =>
      ++calls === 1
        ? eventStream(sse([{ type: "response.created" }, { type: "response.failed", response: { error: { message: "Model fell over." } } }]))
        : reply("Second try worked."),
    );
    const { user } = await renderApp(PLAYGROUND);

    await screen.findByText("GPT-5.4 mini");
    expect(screen.getByText(EMPTY)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Clear" })).not.toBeInTheDocument();
    await user.type(screen.getByRole("textbox", { name: "Prompt" }), "Hi");
    await user.click(screen.getByRole("button", { name: "Send" }));
    const failure = await screen.findByRole("alert");
    expect(failure).toHaveTextContent("No response");
    expect(failure).toHaveTextContent("Model fell over.");
    expect(notifications().queryByText("Model fell over.")).not.toBeInTheDocument();
    await user.click(await screen.findByRole("button", { name: "Retry" }));
    expect(await screen.findByText("Second try worked.")).toBeInTheDocument();
    expect(sentBodies()).toHaveLength(2);
    expect(sentBodies()[1]).toEqual(sentBodies()[0]);

    await user.click(screen.getByRole("button", { name: "Clear" }));
    await waitFor(() => expect(screen.queryByText("Second try worked.")).not.toBeInTheDocument());
    expect(screen.getByText(EMPTY)).toBeInTheDocument();
    expect(await notifications().findByText("Conversation cleared")).toBeInTheDocument();
    await user.click(notifications().getByRole("button", { name: "Undo" }));
    expect(await screen.findByText("Second try worked.")).toBeInTheDocument();
    expect(screen.getByText("Hi")).toBeInTheDocument();
    await waitFor(() => expect(notifications().queryByText("Conversation cleared")).not.toBeInTheDocument());
  });

  it("keeps the conversation when you leave the Playground and come back, and asks before the tab closes", async () => {
    signedIn();
    on(
      "GET",
      MODELS,
      page([playgroundModel(), claude, playgroundModel({ id: "cm_n", model_id: "gpt-5.4-nano", display_name: "GPT-5.4 nano", model: "gpt-5.4-nano" })]),
    );
    on("POST", RESPONSES, ({ body }: { body: unknown }) => reply(`From ${(body as { model: string }).model}.`));
    const { user, router } = await renderApp(`${PLAYGROUND}?models=openai/gpt-5.4-nano,openai/gpt-5.4-mini`);

    await screen.findByText("GPT-5.4 nano");
    const leaving = () => {
      const e = new Event("beforeunload", { cancelable: true });
      window.dispatchEvent(e);
      return e.defaultPrevented;
    };
    expect(leaving()).toBe(false);
    await user.type(screen.getByRole("textbox", { name: "Prompt" }), "Hi");
    await user.click(screen.getByRole("button", { name: "Send" }));
    expect(await screen.findByText("From gpt-5.4-nano.")).toBeInTheDocument();
    expect(await screen.findByText("From gpt-5.4-mini.")).toBeInTheDocument();
    expect(leaving()).toBe(true);

    await router.navigate({ to: "/orgs/$org/projects/$project/keys", params: { org: ORG, project: PROJECT } });
    await waitFor(() => expect(screen.queryByText("From gpt-5.4-nano.")).not.toBeInTheDocument());
    expect(leaving()).toBe(false);
    await router.navigate({ to: "/orgs/$org/projects/$project/playground", params: { org: ORG, project: PROJECT } });
    expect(await screen.findByText("From gpt-5.4-nano.")).toBeInTheDocument();
    expect(screen.getByText("From gpt-5.4-mini.")).toBeInTheDocument();
    await waitFor(() => expect(router.state.location.search).toEqual({ models: "openai/gpt-5.4-nano,openai/gpt-5.4-mini" }));
    expect(leaving()).toBe(true);

    await user.click(screen.getByRole("button", { name: "Clear" }));
    await router.navigate({ to: "/orgs/$org/projects/$project/keys", params: { org: ORG, project: PROJECT } });
    await router.navigate({ to: "/orgs/$org/projects/$project/playground", params: { org: ORG, project: PROJECT } });
    expect(await screen.findByText(EMPTY)).toBeInTheDocument();
  });

  it("sends the earlier turns with a follow-up", async () => {
    signedIn();
    on("GET", MODELS, page([playgroundModel()]));
    let calls = 0;
    on("POST", RESPONSES, () => reply(++calls === 1 ? "First answer." : "Second answer."));
    const { user } = await renderApp(PLAYGROUND);

    await screen.findByText("GPT-5.4 mini");
    await user.type(screen.getByRole("textbox", { name: "Prompt" }), "One");
    await user.click(screen.getByRole("button", { name: "Send" }));
    await screen.findByText("First answer.");
    await user.type(screen.getByRole("textbox", { name: "Prompt" }), "Two");
    await user.click(screen.getByRole("button", { name: "Send" }));
    await screen.findByText("Second answer.");
    expect(JSON.stringify(sentBodies()[1]?.input)).toContain("First answer.");
    expect(screen.getAllByRole("article", { name: "GPT-5.4 mini response" })).toHaveLength(2);
  });

  it("shows how long a model reasoned and offers every effort when it lists none", async () => {
    signedIn();
    const thinker = playgroundModel({
      id: "cm_t",
      model: "thinker",
      model_id: "thinker-1",
      display_name: "Thinker",
      reasoning: true,
      efforts: [],
      takes_effort: true,
    });
    on("GET", MODELS, page([thinker]));
    on("POST", RESPONSES, () =>
      eventStream(
        sse([
          { type: "response.created" },
          { type: "response.reasoning_summary_text.delta", item_id: "rs", summary_index: 0, delta: "Plan the answer." },
          { type: "response.output_text.delta", item_id: "m", delta: "Answer." },
          { type: "response.completed", response: { usage: { input_tokens: 3, output_tokens: 2 } } },
        ]),
      ),
    );
    const { user } = await renderApp(PLAYGROUND);

    await screen.findByText("thinker-1");
    await user.type(screen.getByRole("textbox", { name: "Prompt" }), "Hi");
    await user.click(screen.getByRole("button", { name: "Send" }));
    const answer = await screen.findByRole("article", { name: "Thinker response" });
    await waitFor(() => expect(answer).toHaveTextContent(/Thought for/));
    expect(answer).toHaveTextContent("Answer.");

    await user.click(screen.getByRole("button", { name: "Parameters" }));
    const dialog = await screen.findByRole("dialog", { name: "Parameters" });
    await user.click(within(dialog).getByRole("combobox", { name: "Reasoning effort" }));
    expect(await screen.findByRole("option", { name: "Max" })).toBeInTheDocument();
    expect(screen.getByRole("option", { name: "None" })).toBeInTheDocument();
  });

  it("offers the reasoning summary alone for a model that takes no effort, though it lists some", async () => {
    signedIn();
    on("GET", MODELS, page([playgroundModel({ id: "cm_t", model_id: "thinker-1", reasoning: true, efforts: ["low", "high"], takes_effort: false })]));
    const { user } = await renderApp(PLAYGROUND);

    await screen.findByText("thinker-1");
    await user.click(screen.getByRole("button", { name: "Parameters" }));
    const dialog = await screen.findByRole("dialog", { name: "Parameters" });
    expect(within(dialog).getByRole("radio", { name: "Detailed" })).toBeInTheDocument();
    expect(within(dialog).queryByRole("combobox", { name: "Reasoning effort" })).toBeNull();
  });

  it("stops a reply and keeps what arrived", async () => {
    signedIn();
    on("GET", MODELS, page([playgroundModel()]));
    on("POST", RESPONSES, () => {
      const head = sse([{ type: "response.created" }, { type: "response.output_text.delta", item_id: "m", delta: "Partial answer" }]);
      return new Response(
        new ReadableStream<Uint8Array>({
          start: (c) => c.enqueue(new TextEncoder().encode(head)),
        }),
        { status: 200, headers: { "content-type": "text/event-stream" } },
      );
    });
    const { user } = await renderApp(PLAYGROUND);

    await screen.findByText("GPT-5.4 mini");
    await user.type(screen.getByRole("textbox", { name: "Prompt" }), "Hi");
    await user.click(screen.getByRole("button", { name: "Send" }));
    const answer = await screen.findByRole("article", { name: "GPT-5.4 mini response" });
    await waitFor(() => expect(answer).toHaveTextContent("Partial answer"));
    await user.click(screen.getByRole("button", { name: "Stop" }));
    await waitFor(() => expect(answer).toHaveTextContent("Stopped"));
    expect(answer).toHaveTextContent("Partial answer");
    expect(await screen.findByRole("button", { name: "Send" })).toBeInTheDocument();
  });

  it("names the request of a gateway failure in the column", async () => {
    signedIn();
    on("GET", MODELS, page([playgroundModel()]));
    on("POST", RESPONSES, () => {
      const refused = apiError(502, "internal", "The gateway failed.");
      refused.headers.set("kaeso-request-id", "req_01abc");
      return refused;
    });
    const { user } = await renderApp(PLAYGROUND);

    await screen.findByText("GPT-5.4 mini");
    await user.type(screen.getByRole("textbox", { name: "Prompt" }), "Hi");
    await user.click(screen.getByRole("button", { name: "Send" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("The gateway failed.");
    expect(screen.getByRole("alert")).not.toHaveTextContent("req_01abc");
    expect(screen.getByRole("link", { name: "View in request log" })).toHaveAttribute("href", `/orgs/${ORG}/projects/${PROJECT}/logs?log=req_01abc`);
  });

  it("edits the last prompt of the columns that answered it, leaving a column added since alone", async () => {
    signedIn();
    on("GET", MODELS, page([playgroundModel()]));
    on("POST", RESPONSES, () => reply("Hello there"));
    const { user } = await renderApp(PLAYGROUND);
    const prompt = await screen.findByRole("textbox", { name: "Prompt" });
    await user.type(prompt, "Hi");
    await user.click(screen.getByRole("button", { name: "Send" }));
    await screen.findByText("Hello there");
    await user.click(addColumn());
    expect(screen.getAllByRole("button", { name: "Edit" })).toHaveLength(1);

    await user.click(screen.getByRole("button", { name: "Edit" }));
    expect(prompt).toHaveValue("Hi");
    expect(screen.queryByRole("list", { name: "Attachments" })).not.toBeInTheDocument();
    expect(screen.queryByText("Hello there")).not.toBeInTheDocument();
    await user.click(notifications().getByRole("button", { name: "Undo" }));
    expect(await screen.findByText("Hello there")).toBeInTheDocument();
    expect(screen.getAllByRole("button", { name: "Edit" })).toHaveLength(1);
  });

  it("exports the conversation as Markdown or JSON in the browser, without asking the gateway", async () => {
    signedIn();
    on("GET", MODELS, page([playgroundModel()]));
    on("POST", RESPONSES, () => reply("Hello there"));
    const { user } = await renderApp(PLAYGROUND);
    await screen.findByText("GPT-5.4 mini");
    expect(screen.queryByRole("button", { name: "Export" })).not.toBeInTheDocument();
    await user.type(screen.getByRole("textbox", { name: "Prompt" }), "Hi");
    await user.click(screen.getByRole("button", { name: "Send" }));
    await screen.findByText("Hello there");

    const saved: { name: string; type: string }[] = [];
    const created = vi.spyOn(URL, "createObjectURL").mockImplementation((blob) => {
      saved.push({ name: "", type: (blob as Blob).type });
      return "blob:export";
    });
    const click = vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(function (this: HTMLAnchorElement) {
      const last = saved.at(-1);
      if (last) last.name = this.download;
    });
    for (const format of ["Markdown", "JSON"]) {
      await user.click(screen.getByRole("button", { name: "Export" }));
      await user.click(await screen.findByRole("menuitem", { name: format }));
    }
    expect(saved.map((f) => f.type)).toEqual(["text/markdown", "application/json"]);
    expect(saved[0]?.name).toMatch(/^playground-.*\.md$/);
    expect(saved[1]?.name).toMatch(/^playground-.*\.json$/);
    expect(requests("POST", RESPONSES)).toHaveLength(1);
    created.mockRestore();
    click.mockRestore();
  });

  it("on a phone, exports and clears the conversation from the one button of its bar", async () => {
    asPhone();
    signedIn();
    on("GET", MODELS, page([playgroundModel()]));
    on("POST", RESPONSES, () => reply("Hello there"));
    const { user } = await renderApp(PLAYGROUND);
    await screen.findByText("GPT-5.4 mini");
    await user.type(screen.getByRole("textbox", { name: "Prompt" }), "Hi");
    await user.click(screen.getByRole("button", { name: "Send" }));
    await screen.findByText("Hello there");
    const types: string[] = [];
    const created = vi.spyOn(URL, "createObjectURL").mockImplementation((blob) => (types.push((blob as Blob).type), "blob:export"));
    const click = vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(() => undefined);
    for (const name of ["Markdown", "JSON", "Clear"]) {
      await user.click(screen.getByRole("button", { name: "More actions" }));
      await user.click(await screen.findByRole("menuitem", { name }));
    }
    expect(types).toEqual(["text/markdown", "application/json"]);
    expect(await screen.findByText(EMPTY)).toBeInTheDocument();
    created.mockRestore();
    click.mockRestore();
  });

  it.each([
    ["in the organization's currency", exchangeRates(), "Cost€0.00001", "2 out · €0.000010"],
    ["as a dash while the currency has no rate", exchangeRates({}, true), "Cost—", "2 out · —"],
  ])("writes what a reply cost %s, on the page and in the export", async (_, rates, shown, written) => {
    signedIn({ memberships: [myMembership({ org_currency: "EUR" })] });
    on("GET", "me/exchange-rates", rates);
    on("GET", MODELS, page([playgroundModel()]));
    on("POST", RESPONSES, () => reply("Hello there"));
    const { user } = await renderApp(PLAYGROUND);
    await screen.findByText("GPT-5.4 mini");
    await user.type(screen.getByRole("textbox", { name: "Prompt" }), "Hi");
    await user.click(screen.getByRole("button", { name: "Send" }));
    expect((await screen.findByText("Hello there")).closest("article")).toHaveTextContent(shown);

    let saved: Blob | undefined;
    const created = vi.spyOn(URL, "createObjectURL").mockImplementation((blob) => ((saved = blob as Blob), "blob:export"));
    const click = vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(() => undefined);
    await user.click(screen.getByRole("button", { name: "Export" }));
    await user.click(await screen.findByRole("menuitem", { name: "Markdown" }));
    expect(await saved?.text()).toContain(written);
    created.mockRestore();
    click.mockRestore();
  });

  it("links every finished reply to its entry in the request log", async () => {
    signedIn();
    on("GET", MODELS, page([playgroundModel()]));
    on("POST", RESPONSES, () =>
      eventStream(
        sse([
          { type: "response.created" },
          { type: "response.output_text.delta", item_id: "m", delta: "Hello" },
          { type: "response.completed", response: { usage: { input_tokens: 3, output_tokens: 2 } } },
        ]),
        { "kaeso-request-id": "req_01done" },
      ),
    );
    const { user, router } = await renderApp(PLAYGROUND);
    await screen.findByText("GPT-5.4 mini");
    await user.type(screen.getByRole("textbox", { name: "Prompt" }), "Hi");
    await user.click(screen.getByRole("button", { name: "Send" }));
    const link = await screen.findByRole("link", { name: "View in request log" });
    expect(link).toHaveAttribute("href", `/orgs/${ORG}/projects/${PROJECT}/logs?log=req_01done`);
    await user.click(link);
    await waitFor(() => expect(router.state.location.search).toEqual({ log: "req_01done" }));
  });

  it("names the request as text for someone who can't read the request log", async () => {
    signedIn({ projectRights: without("logs.metadata.view") });
    on("GET", MODELS, page([playgroundModel()]));
    on("POST", RESPONSES, () => {
      const refused = apiError(429, "rate_limit", "Rate limit reached until 2027-01-01T00:00:00.000Z.");
      refused.headers.set("kaeso-request-id", "req_01rate");
      return refused;
    });
    const { user } = await renderApp(PLAYGROUND);
    await screen.findByText("GPT-5.4 mini");
    await user.type(screen.getByRole("textbox", { name: "Prompt" }), "Hi");
    await user.click(screen.getByRole("button", { name: "Send" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(/^.*Rate limit reached until 1 Jan 2027, \d\d:\d\d\. Request req_01rate/);
    expect(screen.queryByRole("link", { name: "View in request log" })).not.toBeInTheDocument();
  });

  it("says when the model cut a reply off at the output limit", async () => {
    signedIn();
    on("GET", MODELS, page([playgroundModel()]));
    on("POST", RESPONSES, () =>
      eventStream(
        sse([
          { type: "response.created" },
          { type: "response.output_text.delta", item_id: "m", delta: "The first half" },
          { type: "response.incomplete", response: { incomplete_details: { reason: "max_output_tokens" }, usage: { input_tokens: 3, output_tokens: 16 } } },
        ]),
      ),
    );
    const { user } = await renderApp(PLAYGROUND);

    await screen.findByText("GPT-5.4 mini");
    await user.type(screen.getByRole("textbox", { name: "Prompt" }), "Hi");
    await user.click(screen.getByRole("button", { name: "Send" }));
    const answer = await screen.findByRole("article", { name: "GPT-5.4 mini response" });
    await waitFor(() => expect(answer).toHaveTextContent("Stopped at the output limit"));
    expect(answer).toHaveTextContent("The first half");
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("adds no column while the models haven't loaded", async () => {
    signedIn();
    on("GET", MODELS, apiError(403, "permission_denied", "Models are hidden from you."));
    const { user, router } = await renderApp(PLAYGROUND);

    expect((await notifications().findAllByText("Models are hidden from you.")).length).toBeGreaterThan(0);
    await user.click(addColumn());
    expect(router.state.location.search).toEqual({});
    expect(screen.getAllByRole("button", { description: "Model" })).toHaveLength(1);
  });

  it("sends only to the columns that have a model", async () => {
    signedIn();
    on("GET", MODELS, page([playgroundModel()]));
    on("POST", RESPONSES, () => reply("Only one."));
    const { user } = await renderApp(`${PLAYGROUND}?models=openai/gone-model,openai/gpt-5.4-mini`);

    await screen.findByText("GPT-5.4 mini");
    expect(screen.getAllByRole("button", { description: "Model" })[0]).toHaveTextContent("Choose a model");
    await user.type(screen.getByRole("textbox", { name: "Prompt" }), "Hi");
    await user.click(screen.getByRole("button", { name: "Send" }));
    expect(await screen.findByText("Only one.")).toBeInTheDocument();
    expect(sentBodies()).toEqual([expect.objectContaining({ model: "gpt-5.4-mini" })]);
  });

  it("changes one column's model and keeps the others", async () => {
    signedIn();
    const nano = playgroundModel({ id: "cm_n", model: "gpt-5.4-nano", model_id: "gpt-5.4-nano", display_name: "gpt-5.4-nano" });
    on("GET", MODELS, page([playgroundModel(), claude, nano]));
    const { user, router } = await renderApp(`${PLAYGROUND}?models=openai/gpt-5.4-mini,anthropic/claude-opus-5-5`);

    await screen.findByText("Claude Opus 5.5");
    await user.click(screen.getAllByRole("button", { description: "Model" })[1] as HTMLElement);
    const option = within(await screen.findByRole("listbox")).getByRole("option", { name: /gpt-5\.4-nano/ });
    expect(within(option).getAllByText("gpt-5.4-nano")).toHaveLength(1);
    await user.click(option);
    await waitFor(() => expect(router.state.location.search).toEqual({ models: "openai/gpt-5.4-mini,openai/gpt-5.4-nano" }));
  });
});

describe("PlaygroundPage without tools", () => {
  it("sends the prompt alone, with no tools and no Tools switch, and puts the metrics under the reply", async () => {
    signedIn();
    on("GET", MODELS, page([playgroundModel()]));
    on("POST", RESPONSES, () => reply("Hello."));
    const { user } = await renderApp(PLAYGROUND);
    await screen.findByText("GPT-5.4 mini");
    expect(screen.queryByRole("switch")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { description: "Model" })).not.toHaveClass("w-full");
    await user.type(screen.getByRole("textbox", { name: "Prompt" }), "Hi");
    await user.click(screen.getByRole("button", { name: "Send" }));
    const answer = await screen.findByRole("article", { name: "GPT-5.4 mini response" });
    expect(await within(answer).findByText("3 in · 2 out")).toBeInTheDocument();
    expect(sentBodies()[0]).not.toHaveProperty("tools");
    expect(screen.queryByText(EMPTY)).not.toBeInTheDocument();
  });

  it("tells a column added mid-conversation that answers arrive from the next prompt, and shows no metrics for a refused reply", async () => {
    signedIn();
    on("GET", MODELS, page([playgroundModel(), claude]));
    on("POST", RESPONSES, () => apiError(502, "internal", "The gateway failed."));
    const { user } = await renderApp(PLAYGROUND);
    await screen.findByText("Claude Opus 5.5");
    await user.type(screen.getByRole("textbox", { name: "Prompt" }), "Hi");
    await user.click(screen.getByRole("button", { name: "Send" }));
    const failure = await screen.findByRole("alert");
    expect(failure).toHaveTextContent("The gateway failed.");
    expect(screen.queryByRole("definition")).not.toBeInTheDocument();
    await user.click(addColumn());
    expect(await screen.findByText("Answers appear here from the next prompt you send.")).toBeInTheDocument();
  });
});
