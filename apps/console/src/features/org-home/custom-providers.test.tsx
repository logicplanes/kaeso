import { render, screen, waitFor, within } from "@testing-library/react";
import { MODEL_SERVER_SITES } from "@logicplanes/kaeso-ui";
import { describe, expect, it } from "vitest";
import type { CustomProviderDetection, CustomProviderView, ProviderView, ServerView } from "~/api/generated/types";
import { ADMIN_ORG_RIGHTS, ORG, providers, signedIn, withRights } from "~/test/fixtures";
import { fill, hoverReason, notifications } from "~/test/fixtures/org";
import { catalogueModel, modelsApi, projectData, projectPath, searchHit } from "~/test/fixtures/project";
import { drawnFor, picturesOf } from "~/test/marks";
import { apiError, noContent, on, page, requests } from "~/test/network";
import { asPhone } from "~/test/phone";
import { renderApp } from "~/test/render";
import { deleteConsequence, idFromName } from "./custom-providers";

const PATH = `/orgs/${ORG}/providers?tab=custom`;
const LIST = "orgs/:org/custom-providers";
const ONE = "orgs/:org/custom-providers/:provider";
const DETECT = "orgs/:org/custom-provider-detection";
const SERVERS: ServerView[] = [
  { server: "llama_cpp", name: "llama.cpp", port: 9931, path: "", detected: true, media: [] },
  { server: "ollama", name: "Ollama", port: 11434, path: "", detected: true, media: [] },
  { server: "vllm", name: "vLLM", port: 8000, path: "", detected: true, media: ["transcriptions"] },
];
const KEYS = "orgs/:org/credentials";
const LAB_KEY = "lab-test-key-0000000001";

function detected(overrides: Partial<CustomProviderDetection> = {}): CustomProviderDetection {
  return {
    base_url: "https://gpus.example.com/",
    name: "gpus.example.com",
    id: "gpus-example-com",
    auth: "x_api_key",
    generation: "anthropic_messages",
    more_formats: [],
    embeddings: null,
    count_tokens: "anthropic_messages",
    server: null,
    media: [],
    models: [{ model_id: "lab-sonnet", context_limit: 200000, output_limit: 64000 }],
    ...overrides,
  };
}

function customProvider(overrides: Partial<CustomProviderView> = {}): CustomProviderView {
  return {
    id: "research-vllm",
    name: "Research vLLM",
    base_url: "https://vllm.example.com/",
    auth: "bearer",
    generation: "openai_chat",
    more_formats: [],
    embeddings: null,
    count_tokens: null,
    server: null,
    media: [],
    decisions: null,
    hides_built_in: null,
    in_use: { keys: 1, models: 3, projects: 2 },
    created_by: { kind: "user", id: "usr_ada" },
    created_at: "2026-10-20T12:00:00Z",
    updated_at: "2026-10-20T12:00:00Z",
    revision: 4,
    ...overrides,
  };
}

function listed(p: CustomProviderView): ProviderView {
  return {
    id: p.id,
    name: p.name,
    custom: true,
    takes_key: p.auth !== "none",
    hides_built_in: p.hides_built_in ?? null,
    key_page: null,
    key_prefix: null,
    dialects: [p.generation, ...p.more_formats.map((m) => m.format), ...(p.embeddings ? [p.embeddings] : [])],
    count_tokens: p.count_tokens ?? null,
    embeddings: p.embeddings ?? null,
    account: null,
    service_account: null,
    model_routes: [],
    server: p.server ?? null,
  };
}

function withCustom(list: CustomProviderView[]) {
  on("GET", LIST, page(list));
  on("GET", "orgs/:org/providers", page([...providers, ...list.map(listed)]));
  on("GET", "orgs/:org/credentials", { data: [] });
  on("GET", "orgs/:org/custom-provider-servers", page(SERVERS));
}

/** One press on it also goes on to where the server is. */
async function pickSoftware(user: Awaited<ReturnType<typeof renderApp>>["user"], dialog: HTMLElement, name = "Other server or proxy") {
  await user.click(await within(dialog).findByRole("radio", { name: (accessible) => accessible.startsWith(name) }));
  await within(dialog).findByRole("textbox", { name: "Base URL" });
}

const table = () => screen.findByRole("grid", { name: "Custom providers" });

/** The dialog, once it shows the step with this heading. */
const findStep = async (name: RegExp) => (await screen.findByRole("region", { name })).closest("[role=dialog]") as HTMLElement;

describe("custom providers", () => {
  it("lists the organization's providers with their address, format, use and a built-in they replace", async () => {
    signedIn();
    withCustom([customProvider(), customProvider({ id: "groq", name: "Groq proxy", hides_built_in: "Groq", in_use: { keys: 0, models: 0, projects: 0 } })]);
    const { user } = await renderApp(PATH);

    const research = (await within(await table()).findByText("Research vLLM")).closest('[role="row"]') as HTMLElement;
    expect(research).toHaveTextContent("research-vllm");
    // The id is plain mono text beside the name, not a chip.
    const id = within(research).getByText("research-vllm");
    expect(id).toHaveClass("mono");
    expect(id.tagName).not.toBe("CODE");
    expect(research).toHaveTextContent("vllm.example.com");
    expect(research).toHaveTextContent("OpenAI Chat Completions");
    expect(research).toHaveTextContent("1 key · 3 models");
    const proxy = (await within(await table()).findByText("Groq proxy")).closest('[role="row"]') as HTMLElement;
    expect(proxy).toHaveTextContent("Replaces Groq");
    expect(proxy).toHaveTextContent("Not used yet");
    expect(screen.getByRole("tab", { name: /Custom providers/ })).toHaveAttribute("aria-selected", "true");

    await user.click(within(proxy).getByText("Groq proxy"));
    const sheet = await screen.findByRole("dialog", { name: "Groq proxy" });
    expect(sheet).toHaveTextContent("https://vllm.example.com/");
    expect(sheet).toHaveTextContent("Bearer token");
    expect(sheet).toHaveTextContent("Replaces Groq");
    await user.click(within(sheet).getByRole("button", { name: "Edit" }));
    const dialog = await screen.findByRole("dialog", { name: "Edit Groq proxy" });
    await user.click(within(dialog).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Edit Groq proxy" })).not.toBeInTheDocument());

    await user.click(screen.getByRole("tab", { name: /Provider keys/ }));
    expect(await screen.findByText("No provider keys yet")).toBeInTheDocument();
  });

  it("adds a local server by its software: suggests its address, sends the choice along and shows the software in the list", async () => {
    signedIn();
    withCustom([]);
    on(
      "POST",
      DETECT,
      detected({
        base_url: "http://host.docker.internal:11434/",
        name: "Ollama",
        id: "ollama",
        auth: "none",
        generation: "openai_chat",
        count_tokens: null,
        server: "ollama",
      }),
    );
    on("POST", LIST, customProvider({ id: "ollama", name: "Ollama", base_url: "http://host.docker.internal:11434/", auth: "none", server: "ollama" }));
    const { user } = await renderApp(PATH);

    await user.click(await screen.findByRole("button", { name: "Add custom provider" }));
    const dialog = await screen.findByRole("dialog", { name: "Add custom provider" });
    const vllm = await within(dialog).findByRole("radio", { name: /vLLM/ });
    await waitFor(() => expect(vllm.querySelector(`[aria-hidden=true] ${drawnFor("vllm")}`)).not.toBeNull());
    const other = within(dialog).getByRole("radio", { name: /Other server or proxy/ });
    expect(other.querySelector("svg")).not.toBeNull();
    expect(other.querySelector("[aria-hidden=true]")).toHaveTextContent("");
    expect(dialog).toHaveClass("w-720");
    await hoverReason(user, within(dialog).getByRole("button", { name: "Continue" }), "Choose what runs the server");
    await pickSoftware(user, dialog, "Ollama");
    const url = within(dialog).getByRole("textbox", { name: "Base URL" });
    expect(url).toHaveAttribute("placeholder", "http://host.docker.internal:11434");
    await fill(user, url, "http://host.docker.internal:11434");
    await user.click(within(dialog).getByRole("button", { name: "Detect settings" }));

    expect(await within(dialog).findByRole("combobox", { name: "Server" })).toHaveTextContent("Ollama");
    expect(within(dialog).getByRole("textbox", { name: "Id" })).toHaveValue("ollama");
    await user.click(within(dialog).getByRole("button", { name: "Add custom provider" }));

    expect(await notifications().findByText("Ollama added")).toBeInTheDocument();
    expect(requests("POST", DETECT)[0]?.body).toEqual({ base_url: "http://host.docker.internal:11434", key: null, server: "ollama" });
    expect(requests("POST", LIST)[0]?.body).toMatchObject({ id: "ollama", auth: "none", server: "ollama" });
  });

  it("names the chosen software beside its mark, with a link to its own site, and Docker's symbol only there", async () => {
    signedIn();
    const runner = customProvider({ id: "build-02", name: "Model Runner on build-02", server: "docker_model_runner" });
    withCustom([runner, customProvider({ id: "gpu-01", name: "Xinference on gpu-01", server: "xinference" })]);
    on(
      "GET",
      "orgs/:org/custom-provider-servers",
      page<ServerView>([
        ...SERVERS,
        { server: "docker_model_runner", name: "Docker Model Runner", port: 12434, path: "/engines", detected: true, media: [] },
        { server: "xinference", name: "Xinference", port: 9997, path: "", detected: true, media: [] },
      ]),
    );
    const symbols = () => document.querySelectorAll('img[src*="/brands/docker"]');
    const { user } = await renderApp(PATH);
    const row = (await within(await table()).findByText("Model Runner on build-02")).closest('[role="row"]') as HTMLElement;
    await waitFor(() => expect(row).toHaveTextContent("Docker Model Runner"));
    expect(symbols()).toHaveLength(0);

    await user.click(await screen.findByRole("button", { name: "Add custom provider" }));
    const dialog = await screen.findByRole("dialog", { name: "Add custom provider" });
    await within(dialog).findByRole("radio", { name: "Docker Model Runner" });
    expect(symbols()).toHaveLength(0);
    await pickSoftware(user, dialog, "Docker Model Runner");
    expect(await within(dialog).findByRole("link", { name: /^Docker Model Runner/ })).toHaveAttribute("href", MODEL_SERVER_SITES["docker-model-runner"]);
    await waitFor(() => expect(symbols()).toHaveLength(picturesOf("docker-model-runner")));
    await user.click(within(dialog).getByRole("button", { name: "Back" }));
    await pickSoftware(user, dialog, "Xinference");
    expect(await within(dialog).findByRole("link", { name: /^Xinference/ })).toHaveAttribute("href", "https://xinference.co");
    expect(symbols()).toHaveLength(0);
  });

  it("starts a provider for known software with the media APIs its docs list, and every switch explains its path", async () => {
    signedIn();
    withCustom([]);
    on(
      "POST",
      DETECT,
      detected({
        base_url: "http://gpus.example.com:8000/",
        generation: "openai_chat",
        auth: "bearer",
        count_tokens: null,
        server: "vllm",
        media: ["transcriptions"],
      }),
    );
    on("POST", LIST, customProvider({ server: "vllm", media: ["transcriptions", "videos"] }));
    const { user } = await renderApp(PATH);

    await user.click(await screen.findByRole("button", { name: "Add custom provider" }));
    const dialog = await screen.findByRole("dialog", { name: "Add custom provider" });
    await pickSoftware(user, dialog, "vLLM");
    await fill(user, within(dialog).getByRole("textbox", { name: "Base URL" }), "http://gpus.example.com:8000");
    await user.click(within(dialog).getByRole("button", { name: "Detect settings" }));
    expect(await within(dialog).findByRole("switch", { name: "Serves transcriptions" })).toBeChecked();
    for (const hint of [
      "In OpenAI's Images API format, at /v1/images/generations and /v1/images/edits.",
      "In OpenAI's format, at /v1/audio/transcriptions and /v1/audio/translations.",
      "In OpenAI's Videos API format, at /v1/videos.",
    ])
      expect(within(dialog).getByText(hint)).toBeInTheDocument();
    const server = within(dialog).getByRole("combobox", { name: "Server" });
    await user.click(server);
    await user.click(await screen.findByRole("option", { name: "Other server or proxy" }));
    expect(within(dialog).getByRole("switch", { name: "Serves transcriptions" })).not.toBeChecked();
    await user.click(within(dialog).getByRole("switch", { name: "Serves videos" }));
    await user.click(within(dialog).getByRole("switch", { name: "Serves transcriptions" }));
    await user.click(within(dialog).getByRole("button", { name: "Add custom provider" }));
    await waitFor(() => expect(requests("POST", LIST)[0]?.body).toMatchObject({ server: null, media: ["transcriptions", "videos"] }));
  });

  it("turns OpenAI's media APIs on and off for a provider, in a fixed order", async () => {
    signedIn();
    withCustom([customProvider({ server: "vllm", media: ["transcriptions"] })]);
    on("PATCH", ONE, customProvider({ server: "vllm", media: ["images", "transcriptions"] }));
    const { user } = await renderApp(PATH);

    const row = (await within(await table()).findByText("Research vLLM")).closest('[role="row"]') as HTMLElement;
    await user.click(within(row).getByRole("button", { name: "Actions for Research vLLM" }));
    await user.click(await screen.findByRole("menuitem", { name: "Edit" }));
    const dialog = await screen.findByRole("dialog", { name: "Edit Research vLLM" });
    expect(within(dialog).getByRole("switch", { name: "Serves transcriptions" })).toBeChecked();
    expect(within(dialog).getByRole("switch", { name: "Serves videos" })).not.toBeChecked();
    expect(within(dialog).getByText("In OpenAI's speech format, at /v1/audio/speech.")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("switch", { name: "Serves images" }));
    await user.click(within(dialog).getByRole("switch", { name: "Serves speech" }));
    await user.click(within(dialog).getByRole("switch", { name: "Serves speech" }));
    await user.click(within(dialog).getByRole("button", { name: "Save" }));
    await waitFor(() => expect(requests("PATCH", ONE)[0]?.body).toMatchObject({ media: ["images", "transcriptions"] }));
  });

  it("turns decisions on with the format, path and image placement the server takes", async () => {
    signedIn();
    withCustom([customProvider({ server: "vllm", media: ["transcriptions"] })]);
    on(
      "PATCH",
      ONE,
      customProvider({
        server: "vllm",
        media: ["transcriptions", "decisions"],
        decisions: { format: "system_one", path: "/decisions/v1/systemone", media: "root" },
      }),
    );
    const { user } = await renderApp(PATH);

    await user.click(await screen.findByRole("button", { name: "Actions for Research vLLM" }));
    await user.click(await screen.findByRole("menuitem", { name: "Edit" }));
    const dialog = await screen.findByRole("dialog", { name: "Edit Research vLLM" });
    const decisions = within(dialog).getByRole("switch", { name: "Serves decisions" });
    expect(decisions).not.toBeChecked();
    expect(within(dialog).getByText("In System One's or OpenAI's Decisions format, at the path you set.")).toBeInTheDocument();
    expect(within(dialog).queryByRole("textbox", { name: "Decisions path" })).not.toBeInTheDocument();
    await user.click(decisions);

    const format = within(dialog).getByRole("combobox", { name: "Decisions format" });
    expect(format).toHaveTextContent("System One");
    const path = within(dialog).getByRole("textbox", { name: "Decisions path" });
    expect(path).toHaveValue("/v1/systemone");
    const images = within(dialog).getByRole("combobox", { name: "Images" });
    expect(images).toHaveTextContent("In an assets map");
    expect(within(dialog).getByText("As TypeSafe takes them, each image named where it is used.")).toBeInTheDocument();
    for (const [label, hint] of [
      ["In the state", "As OpenRouter and Perplexity take them, as image parts in the state."],
      ["No images", "The server takes text only; Kaeso refuses requests with images."],
      ["In an images list", "As Cloudflare, vLLM and llama.cpp take them, in a top-level images list."],
    ] as const) {
      await user.click(images);
      await user.click(await screen.findByRole("option", { name: label }));
      expect(within(dialog).getByText(hint)).toBeInTheDocument();
    }

    await user.clear(path);
    await hoverReason(user, within(dialog).getByRole("button", { name: "Save" }), "Give the decisions path, starting with /");
    await user.type(path, "/decisions/v1/systemone");
    await user.click(within(dialog).getByRole("button", { name: "Save" }));
    await waitFor(() =>
      expect(requests("PATCH", ONE)[0]?.body).toMatchObject({
        media: ["transcriptions", "decisions"],
        decisions: { format: "system_one", path: "/decisions/v1/systemone", media: "root" },
      }),
    );
  });

  it("sends OpenAI Decisions at its own path without an image placement, and turns decisions off again", async () => {
    signedIn();
    withCustom([customProvider({ media: ["decisions"], decisions: { format: "system_one", path: "/v1/systemone", media: "state" } })]);
    on("PATCH", ONE, customProvider());
    const { user } = await renderApp(PATH);

    const open = async () => {
      await user.click(await screen.findByRole("button", { name: "Actions for Research vLLM" }));
      await user.click(await screen.findByRole("menuitem", { name: "Edit" }));
      return screen.findByRole("dialog", { name: "Edit Research vLLM" });
    };
    let dialog = await open();
    expect(within(dialog).getByRole("switch", { name: "Serves decisions" })).toBeChecked();
    expect(within(dialog).getByRole("combobox", { name: "Images" })).toHaveTextContent("In the state");
    await user.click(within(dialog).getByRole("combobox", { name: "Decisions format" }));
    await user.click(await screen.findByRole("option", { name: "OpenAI Decisions" }));
    expect(within(dialog).getByRole("textbox", { name: "Decisions path" })).toHaveValue("/v1/decisions");
    expect(within(dialog).getByText("OpenAI's own format, which LM Studio and vLLM also serve at /v1/decisions.")).toBeInTheDocument();
    expect(within(dialog).queryByRole("combobox", { name: "Images" })).not.toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Save" }));
    await waitFor(() =>
      expect(requests("PATCH", ONE)[0]?.body).toMatchObject({ media: ["decisions"], decisions: { format: "openai_decisions", path: "/v1/decisions" } }),
    );
    expect(requests("PATCH", ONE)[0]?.body).not.toHaveProperty("decisions.media");

    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Edit Research vLLM" })).not.toBeInTheDocument());
    dialog = await open();
    await user.click(within(dialog).getByRole("switch", { name: "Serves decisions" }));
    expect(within(dialog).queryByRole("combobox", { name: "Decisions format" })).not.toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Save" }));
    await waitFor(() => expect(requests("PATCH", ONE)[1]?.body).toMatchObject({ media: [], decisions: null }));
  });

  it("keeps a decisions path of its own when the format changes, and starts System One with images as assets", async () => {
    signedIn();
    withCustom([customProvider({ media: ["decisions"], decisions: { format: "openai_decisions", path: "/house/decisions", media: null } })]);
    const { user } = await renderApp(PATH);

    await user.click(await screen.findByRole("button", { name: "Actions for Research vLLM" }));
    await user.click(await screen.findByRole("menuitem", { name: "Edit" }));
    const dialog = await screen.findByRole("dialog", { name: "Edit Research vLLM" });
    await user.click(within(dialog).getByRole("combobox", { name: "Decisions format" }));
    await user.click(await screen.findByRole("option", { name: "System One" }));
    expect(within(dialog).getByRole("textbox", { name: "Decisions path" })).toHaveValue("/house/decisions");
    expect(within(dialog).getByRole("combobox", { name: "Images" })).toHaveTextContent("In an assets map");
  });

  it("offers server software of a newer gateway that the console has no mark for", async () => {
    signedIn();
    withCustom([]);
    on("GET", "orgs/:org/custom-provider-servers", page([...SERVERS, { ...SERVERS[0], server: "tomorrow_server", name: "Tomorrow Server" }]));
    on("POST", DETECT, detected());
    const { user } = await renderApp(PATH);

    await user.click(await screen.findByRole("button", { name: "Add custom provider" }));
    const dialog = await screen.findByRole("dialog", { name: "Add custom provider" });
    await pickSoftware(user, dialog, "Tomorrow Server");
    await fill(user, within(dialog).getByRole("textbox", { name: "Base URL" }), "https://gpus.example.com");
    await user.click(within(dialog).getByRole("button", { name: "Detect settings" }));
    await waitFor(() => expect(requests("POST", DETECT)[0]?.body).toMatchObject({ server: "tomorrow_server" }));
  });

  it("shows the gateway's refusal of a decisions setting beside its field", async () => {
    signedIn();
    withCustom([customProvider({ media: ["decisions"], decisions: { format: "system_one", path: "/v1/systemone", media: "assets" } })]);
    on(
      "PATCH",
      ONE,
      apiError(400, "invalid_request", "`decisions.path` must be a path such as `/v1/systemone`, without a query or `..`.", { param: "decisions.path" }),
    );
    const { user } = await renderApp(PATH);

    await user.click(await screen.findByRole("button", { name: "Actions for Research vLLM" }));
    await user.click(await screen.findByRole("menuitem", { name: "Edit" }));
    const dialog = await screen.findByRole("dialog", { name: "Edit Research vLLM" });
    const path = within(dialog).getByRole("textbox", { name: "Decisions path" });
    await user.type(path, "/../admin");
    await user.click(within(dialog).getByRole("button", { name: "Save" }));
    await waitFor(() => expect(path).toHaveAccessibleDescription(/without a query/));
  });

  it("keeps decisions on when a new provider's server changes, and sends them with it", async () => {
    signedIn();
    withCustom([]);
    on(
      "POST",
      DETECT,
      detected({
        base_url: "http://gpus.example.com:8000/",
        generation: "openai_chat",
        auth: "bearer",
        count_tokens: null,
        server: "vllm",
        media: ["transcriptions"],
      }),
    );
    on("POST", LIST, customProvider({ server: "llama_cpp", media: ["decisions"] }));
    const { user } = await renderApp(PATH);

    await user.click(await screen.findByRole("button", { name: "Add custom provider" }));
    const dialog = await screen.findByRole("dialog", { name: "Add custom provider" });
    await pickSoftware(user, dialog, "vLLM");
    await fill(user, within(dialog).getByRole("textbox", { name: "Base URL" }), "http://gpus.example.com:8000");
    await user.click(within(dialog).getByRole("button", { name: "Detect settings" }));
    await user.click(await within(dialog).findByRole("switch", { name: "Serves decisions" }));
    await user.click(within(dialog).getByRole("combobox", { name: "Server" }));
    await user.click(await screen.findByRole("option", { name: /llama\.cpp/ }));
    expect(within(dialog).getByRole("switch", { name: "Serves decisions" })).toBeChecked();
    expect(within(dialog).getByRole("switch", { name: "Serves transcriptions" })).not.toBeChecked();
    await user.click(within(dialog).getByRole("button", { name: "Add custom provider" }));
    await waitFor(() =>
      expect(requests("POST", LIST)[0]?.body).toMatchObject({
        server: "llama_cpp",
        media: ["decisions"],
        decisions: { format: "system_one", path: "/v1/systemone", media: "assets" },
      }),
    );
    expect(requests("POST", DETECT)[0]?.body).not.toHaveProperty("decisions");
  });

  it("turns on the media APIs a new provider's server software documents, and none for another server", async () => {
    signedIn();
    withCustom([]);
    on("POST", DETECT, detected({ base_url: "http://host.docker.internal:11434/", name: "Ollama", id: "ollama", auth: "none", server: "ollama" }));
    const { user } = await renderApp(PATH);

    await user.click(await screen.findByRole("button", { name: "Add custom provider" }));
    const dialog = await screen.findByRole("dialog", { name: "Add custom provider" });
    await pickSoftware(user, dialog, "Ollama");
    await fill(user, within(dialog).getByRole("textbox", { name: "Base URL" }), "http://host.docker.internal:11434");
    await user.click(within(dialog).getByRole("button", { name: "Detect settings" }));
    const server = await within(dialog).findByRole("combobox", { name: "Server" });
    expect(within(dialog).getByRole("switch", { name: "Serves transcriptions" })).not.toBeChecked();

    await user.click(server);
    await user.click(await screen.findByRole("option", { name: /vLLM/ }));
    expect(within(dialog).getByRole("switch", { name: "Serves transcriptions" })).toBeChecked();
    await user.click(server);
    await user.click(await screen.findByRole("option", { name: "Other server or proxy" }));
    expect(within(dialog).getByRole("switch", { name: "Serves transcriptions" })).not.toBeChecked();
  });

  it("shows a provider's server software next to its id and lets an edit change it", async () => {
    signedIn();
    withCustom([customProvider({ server: "vllm" })]);
    on("PATCH", ONE, customProvider({ server: null }));
    const { user } = await renderApp(PATH);

    const row = (await within(await table()).findByText("Research vLLM")).closest('[role="row"]') as HTMLElement;
    await waitFor(() => expect(row).toHaveTextContent("Research vLLMresearch-vllmvllm.example.com"));
    await user.click(within(row).getByRole("button", { name: "Actions for Research vLLM" }));
    await user.click(await screen.findByRole("menuitem", { name: "Edit" }));
    const dialog = await screen.findByRole("dialog", { name: "Edit Research vLLM" });
    const server = within(dialog).getByRole("combobox", { name: "Server" });
    expect(server).toHaveTextContent("vLLM");
    // The servers' names are there by now, and this one's isn't said a second time beside a name that has it.
    expect(row).toHaveTextContent("Research vLLMresearch-vllmvllm.example.com");
    await user.click(server);
    await user.click(await screen.findByRole("option", { name: "Other server or proxy" }));
    await user.click(within(dialog).getByRole("button", { name: "Save" }));
    await waitFor(() => expect(requests("PATCH", ONE)[0]?.body).toMatchObject({ server: null }));
  });

  it("detects a server's settings from its base URL and key, then adds it with its key", async () => {
    signedIn();
    withCustom([]);
    on("POST", DETECT, detected());
    on("POST", LIST, customProvider({ id: "gpus-example-com", name: "gpus.example.com", in_use: { keys: 0, models: 0, projects: 0 } }));
    on("POST", KEYS, {});
    const { user } = await renderApp(PATH);

    await user.click(await screen.findByRole("button", { name: "Add custom provider" }));
    const dialog = await screen.findByRole("dialog", { name: "Add custom provider" });
    await pickSoftware(user, dialog);
    expect(dialog).toHaveAccessibleDescription("Step 2 of 3");
    await hoverReason(user, within(dialog).getByRole("button", { name: "Detect settings" }), "Give the server's base URL");
    await fill(user, within(dialog).getByRole("textbox", { name: "Base URL" }), "https://gpus.example.com/v1");
    expect(within(dialog).getByLabelText("API key")).toHaveAccessibleDescription(/saved as the provider's key/);
    await fill(user, within(dialog).getByLabelText("API key"), LAB_KEY);
    await user.click(within(dialog).getByRole("button", { name: "Detect settings" }));

    expect(await within(dialog).findByRole("heading", { name: "Check what Kaeso found" })).toBeVisible();
    expect(within(dialog).getByText("The server lists 1 model: lab-sonnet.")).toBeInTheDocument();
    expect(within(dialog).getByRole("textbox", { name: "Name" })).toHaveValue("gpus.example.com");
    expect(within(dialog).getByRole("textbox", { name: "Id" })).toHaveValue("gpus-example-com");
    expect(within(dialog).getByRole("textbox", { name: "Base URL" })).toHaveValue("https://gpus.example.com/");
    expect(within(dialog).getByRole("combobox", { name: "API format" })).toHaveTextContent("Anthropic Messages");
    expect(within(dialog).getByRole("switch", { name: "Counts tokens" })).toBeChecked();
    expect(within(dialog).getByRole("combobox", { name: "Key" })).toHaveTextContent("x-api-key header");
    await user.click(within(dialog).getByRole("button", { name: "Add custom provider" }));

    expect(await notifications().findByText("gpus.example.com added")).toBeInTheDocument();
    expect(requests("POST", DETECT).map((r) => r.body)).toEqual([{ base_url: "https://gpus.example.com/v1", key: LAB_KEY }]);
    expect(requests("POST", LIST).map((r) => r.body)).toEqual([
      {
        id: "gpus-example-com",
        name: "gpus.example.com",
        base_url: "https://gpus.example.com/",
        auth: "x_api_key",
        generation: "anthropic_messages",
        more_formats: [],
        embeddings: null,
        count_tokens: "anthropic_messages",
        server: null,
        media: [],
        decisions: null,
      },
    ]);
    expect(requests("POST", KEYS).map((r) => r.body)).toEqual([{ provider: "gpus-example-com", name: "gpus.example.com", secret: LAB_KEY }]);
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Add custom provider" })).not.toBeInTheDocument());
  });

  it("checks changed settings with the server before adding and shows its refusal beside the field", async () => {
    signedIn();
    withCustom([]);
    const found = detected({ auth: "bearer", generation: "openai_chat", count_tokens: null, embeddings: "openai_embeddings", models: null });
    on("POST", DETECT, (r: { body: unknown }) =>
      (r.body as { generation?: string }).generation === "openai_responses"
        ? apiError(400, "invalid_request", "The server has no `/v1/responses`; choose another API format.", { param: "generation" })
        : found,
    );
    on("POST", LIST, customProvider({ id: "gpus-example-com", name: "gpus.example.com" }));
    on("POST", KEYS, {});
    const { user } = await renderApp(PATH);

    await user.click(await screen.findByRole("button", { name: "Add custom provider" }));
    const dialog = await screen.findByRole("dialog", { name: "Add custom provider" });
    await pickSoftware(user, dialog);
    await fill(user, within(dialog).getByRole("textbox", { name: "Base URL" }), "gpus.example.com");
    await fill(user, within(dialog).getByLabelText("API key"), LAB_KEY);
    await user.keyboard("{Enter}");
    expect(await within(dialog).findByText("The server has no model listing; type each model's id when you add it to a project.")).toBeInTheDocument();
    expect(within(dialog).getByRole("switch", { name: "Also serves embeddings" })).toBeChecked();
    await user.click(within(dialog).getByRole("combobox", { name: "API format" }));
    await user.click(await screen.findByRole("option", { name: "OpenAI Responses" }));
    await user.click(within(dialog).getByRole("button", { name: "Add custom provider" }));

    const format = within(dialog).getByRole("combobox", { name: "API format" });
    await waitFor(() => expect(format).toHaveAccessibleDescription(/has no `\/v1\/responses`/));
    expect(requests("POST", LIST)).toEqual([]);
    expect(requests("POST", DETECT).at(-1)?.body).toEqual({
      base_url: "https://gpus.example.com/",
      key: LAB_KEY,
      auth: "bearer",
      generation: "openai_responses",
      more_formats: [],
      embeddings: "openai_embeddings",
      count_tokens: null,
      server: null,
    });

    await user.click(format);
    await user.click(await screen.findByRole("option", { name: "OpenAI Chat Completions" }));
    await waitFor(() => expect(format).not.toHaveAccessibleDescription(/has no/));
    await user.click(within(dialog).getByRole("button", { name: "Add custom provider" }));
    expect(await notifications().findByText("gpus.example.com added")).toBeInTheDocument();
    expect(requests("POST", DETECT)).toHaveLength(2);
    expect(requests("POST", LIST)[0]?.body).toMatchObject({ auth: "bearer", generation: "openai_chat", embeddings: "openai_embeddings" });
  });

  it("ticks every format the server answers, counts tokens per format and keeps the old one when the first changes", async () => {
    signedIn();
    withCustom([]);
    const more_formats = [
      { format: "openai_responses" as const, count_tokens: false },
      { format: "anthropic_messages" as const, count_tokens: true },
    ];
    on("POST", DETECT, detected({ auth: "bearer", generation: "openai_chat", more_formats, count_tokens: null }));
    on("POST", LIST, customProvider({ id: "gpus-example-com", name: "gpus.example.com" }));
    on("POST", KEYS, {});
    const { user } = await renderApp(PATH);

    await user.click(await screen.findByRole("button", { name: "Add custom provider" }));
    const dialog = await screen.findByRole("dialog", { name: "Add custom provider" });
    await pickSoftware(user, dialog);
    await fill(user, within(dialog).getByRole("textbox", { name: "Base URL" }), "https://gpus.example.com");
    await fill(user, within(dialog).getByLabelText("API key"), LAB_KEY);
    await user.click(within(dialog).getByRole("button", { name: "Detect settings" }));

    const others = within(await within(dialog).findByRole("group", { name: "Other API formats" }));
    expect(others.getByRole("checkbox", { name: "OpenAI Responses" })).toBeChecked();
    expect(others.getByRole("checkbox", { name: "Anthropic Messages" })).toBeChecked();
    expect(within(dialog).getByRole("switch", { name: "Counts tokens in OpenAI Responses" })).not.toBeChecked();
    expect(within(dialog).getByRole("switch", { name: "Counts tokens in Anthropic Messages" })).toBeChecked();
    await user.click(others.getByRole("checkbox", { name: "OpenAI Responses" }));
    expect(within(dialog).queryByRole("switch", { name: "Counts tokens in OpenAI Responses" })).not.toBeInTheDocument();

    await user.click(within(dialog).getByRole("combobox", { name: "API format" }));
    await user.click(await screen.findByRole("option", { name: "Anthropic Messages" }));
    expect(others.getByRole("checkbox", { name: "OpenAI Chat Completions" })).toBeChecked();
    expect(others.queryByRole("checkbox", { name: "Anthropic Messages" })).not.toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Add custom provider" }));

    expect(await notifications().findByText("gpus.example.com added")).toBeInTheDocument();
    const sent = { generation: "anthropic_messages", count_tokens: "anthropic_messages", more_formats: [{ format: "openai_chat", count_tokens: false }] };
    expect(requests("POST", DETECT).at(-1)?.body).toMatchObject(sent);
    expect(requests("POST", LIST)[0]?.body).toMatchObject(sent);
  });

  it("checks changed formats and token counts with the server before adding, and swaps only the first format", async () => {
    signedIn();
    withCustom([]);
    const more_formats = [
      { format: "openai_responses" as const, count_tokens: false },
      { format: "anthropic_messages" as const, count_tokens: true },
    ];
    on("POST", DETECT, detected({ auth: "none", generation: "openai_chat", more_formats, count_tokens: null }));
    on("POST", LIST, apiError(409, "conflict", "This organization already has a custom provider `gpus-example-com`."));
    const { user } = await renderApp(PATH);

    await user.click(await screen.findByRole("button", { name: "Add custom provider" }));
    const dialog = await screen.findByRole("dialog", { name: "Add custom provider" });
    await pickSoftware(user, dialog);
    await fill(user, within(dialog).getByRole("textbox", { name: "Base URL" }), "https://gpus.example.com");
    await user.click(within(dialog).getByRole("button", { name: "Detect settings" }));
    await user.click(await within(dialog).findByRole("switch", { name: "Counts tokens in OpenAI Responses" }));
    await user.click(within(dialog).getByRole("button", { name: "Add custom provider" }));
    await waitFor(() => expect(requests("POST", LIST)).toHaveLength(1));
    const counting = more_formats.map((m) => ({ ...m, count_tokens: true }));
    expect(requests("POST", DETECT).at(-1)?.body).toMatchObject({ generation: "openai_chat", more_formats: counting });
    expect(requests("POST", DETECT)).toHaveLength(2);

    await user.click(within(dialog).getByRole("combobox", { name: "API format" }));
    await user.click(await screen.findByRole("option", { name: "OpenAI Responses" }));
    await user.click(within(dialog).getByRole("button", { name: "Add custom provider" }));
    await waitFor(() => expect(requests("POST", LIST)).toHaveLength(2));
    expect(requests("POST", LIST)[1]?.body).toMatchObject({
      generation: "openai_responses",
      count_tokens: "openai_responses",
      more_formats: [
        { format: "openai_chat", count_tokens: false },
        { format: "anthropic_messages", count_tokens: true },
      ],
    });
  });

  it("shows and edits a provider of a gateway that doesn't know other formats yet", async () => {
    signedIn();
    const { more_formats: _, ...older } = customProvider();
    withCustom([]);
    on("GET", LIST, page([older]));
    const { user } = await renderApp(PATH);

    await user.click(await within(await table()).findByText("Research vLLM"));
    const sheet = await screen.findByRole("dialog", { name: "Research vLLM" });
    expect(sheet).not.toHaveTextContent("Other API formats");
    await user.click(within(sheet).getByRole("button", { name: "Edit" }));
    const dialog = await screen.findByRole("dialog", { name: "Edit Research vLLM" });
    for (const box of within(within(dialog).getByRole("group", { name: "Other API formats" })).getAllByRole("checkbox")) expect(box).not.toBeChecked();
  });

  it("names a provider's other formats in its sheet and says beside them which model still needs one", async () => {
    signedIn();
    withCustom([customProvider({ more_formats: [{ format: "anthropic_messages", count_tokens: true }] })]);
    const refusal = "Keep `anthropic_messages`: 2 models are sent in it, such as `lab-sonnet`.";
    on("PATCH", ONE, apiError(400, "invalid_request", refusal, { param: "more_formats" }));
    const { user } = await renderApp(PATH);

    await user.click(await within(await table()).findByText("Research vLLM"));
    const sheet = await screen.findByRole("dialog", { name: "Research vLLM" });
    expect(sheet).toHaveTextContent("Other API formatsAnthropic Messages");
    expect(sheet).toHaveTextContent("Counts tokens");
    await user.click(within(sheet).getByRole("button", { name: "Edit" }));
    const dialog = await screen.findByRole("dialog", { name: "Edit Research vLLM" });
    const others = within(dialog).getByRole("group", { name: "Other API formats" });
    await user.click(within(others).getByRole("checkbox", { name: "Anthropic Messages" }));
    await user.click(within(dialog).getByRole("button", { name: "Save" }));
    await waitFor(() => expect(others).toHaveAccessibleDescription(/2 models are sent in it, such as `lab-sonnet`/));
    expect(requests("PATCH", ONE)[0]?.body).toMatchObject({ generation: "openai_chat", more_formats: [], count_tokens: null });
  });

  it("lists the first models it found and takes a corrected address and token counting before adding", async () => {
    signedIn();
    withCustom([]);
    const models = ["lab-a", "lab-b", "lab-c", "lab-d", "lab-e", "lab-f"].map((model_id) => ({ model_id, context_limit: null, output_limit: null }));
    on("POST", DETECT, detected({ models }));
    on("POST", LIST, customProvider({ id: "gpus-example-com", name: "gpus.example.com" }));
    on("POST", KEYS, {});
    const { user } = await renderApp(PATH);

    await user.click(await screen.findByRole("button", { name: "Add custom provider" }));
    const dialog = await screen.findByRole("dialog", { name: "Add custom provider" });
    await pickSoftware(user, dialog);
    await fill(user, within(dialog).getByRole("textbox", { name: "Base URL" }), "https://gpus.example.com");
    await fill(user, within(dialog).getByLabelText("API key"), LAB_KEY);
    await user.click(within(dialog).getByRole("button", { name: "Detect settings" }));
    expect(await within(dialog).findByText("The server lists 6 models: lab-a, lab-b, lab-c, lab-d, 2 more.")).toBeInTheDocument();

    const url = within(dialog).getByRole("textbox", { name: "Base URL" });
    await user.clear(url);
    await hoverReason(user, within(dialog).getByRole("button", { name: "Add custom provider" }), "Give the base URL, starting with https://");
    await user.type(url, "https://gpus-2.example.com/");
    await user.click(within(dialog).getByRole("switch", { name: "Counts tokens" }));
    await user.click(within(dialog).getByRole("button", { name: "Add custom provider" }));

    expect(await notifications().findByText("gpus.example.com added")).toBeInTheDocument();
    expect(requests("POST", DETECT).at(-1)?.body).toEqual({
      base_url: "https://gpus-2.example.com/",
      key: LAB_KEY,
      auth: "x_api_key",
      generation: "anthropic_messages",
      more_formats: [],
      embeddings: null,
      count_tokens: null,
      server: null,
    });
    expect(requests("POST", LIST)[0]?.body).toMatchObject({ base_url: "https://gpus-2.example.com/", count_tokens: null });
  });

  it("shows the gateway's refusal of an address beside the base URL and stays on the first step", async () => {
    signedIn();
    withCustom([]);
    on("POST", DETECT, apiError(400, "invalid_request", "`base_url` points to an address this install does not allow.", { param: "base_url" }));
    const { user } = await renderApp(PATH);

    await user.click(await screen.findByRole("button", { name: "Add custom provider" }));
    const dialog = await screen.findByRole("dialog", { name: "Add custom provider" });
    await pickSoftware(user, dialog);
    await fill(user, within(dialog).getByRole("textbox", { name: "Base URL" }), "http://169.254.169.254");
    await user.click(within(dialog).getByRole("button", { name: "Detect settings" }));

    const url = within(dialog).getByRole("textbox", { name: "Base URL" });
    await waitFor(() => expect(url).toHaveAccessibleDescription(/points to an address this install does not allow/));
    expect(dialog).toHaveAccessibleDescription("Step 2 of 3");
    await user.type(url, "1");
    await waitFor(() => expect(url).not.toHaveAccessibleDescription(/points to an address/));
    expect(requests("POST", LIST)).toEqual([]);
  });

  it("takes over the address that works for a server on this computer with one press and detects again", async () => {
    signedIn();
    withCustom([]);
    on(
      "POST",
      DETECT,
      apiError(400, "invalid_request", "`127.0.0.1` is Kaeso's own container; enter `http://host.docker.internal:1234` instead.", {
        param: "base_url",
        host: "host.docker.internal",
      }),
    );
    const { user } = await renderApp(PATH);

    await user.click(await screen.findByRole("button", { name: "Add custom provider" }));
    const dialog = await screen.findByRole("dialog", { name: "Add custom provider" });
    await pickSoftware(user, dialog);
    const url = () => within(dialog).getByRole("textbox", { name: "Base URL" });
    await fill(user, url(), "http://127.0.0.1:1234/v1");
    await user.click(within(dialog).getByRole("button", { name: "Detect settings" }));

    await waitFor(() => expect(url()).toHaveAccessibleDescription(/is Kaeso's own container/));
    expect(within(dialog).getByText("127.0.0.1", { selector: "code" })).toBeInTheDocument();
    const use = within(dialog).getByRole("button", { name: "Use http://host.docker.internal:1234/v1" });
    await user.clear(url());
    await fill(user, url(), "localhost:1234");
    expect(use).not.toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Detect settings" }));
    const again = await within(dialog).findByRole("button", { name: "Use host.docker.internal:1234" });

    on("POST", DETECT, detected({ base_url: "http://host.docker.internal:1234/" }));
    await user.click(again);

    await waitFor(() => expect(dialog).toHaveAccessibleDescription("Step 3 of 3"));
    expect(requests("POST", DETECT).at(-1)?.body).toMatchObject({ base_url: "host.docker.internal:1234" });
    expect(requests("POST", LIST)).toEqual([]);
  });

  it("offers no other address when Kaeso may not reach this computer's servers", async () => {
    signedIn();
    withCustom([]);
    on(
      "POST",
      DETECT,
      apiError(
        400,
        "invalid_request",
        "Let Kaeso reach this computer's servers with `kaeso local servers on`, then enter `http://host.docker.internal:1234`.",
        { param: "base_url" },
      ),
    );
    const { user } = await renderApp(PATH);

    await user.click(await screen.findByRole("button", { name: "Add custom provider" }));
    const dialog = await screen.findByRole("dialog", { name: "Add custom provider" });
    await pickSoftware(user, dialog);
    const url = within(dialog).getByRole("textbox", { name: "Base URL" });
    await fill(user, url, "http://localhost:1234");
    await user.click(within(dialog).getByRole("button", { name: "Detect settings" }));

    await waitFor(() => expect(url).toHaveAccessibleDescription(/kaeso local servers on/));
    expect(within(dialog).queryByRole("button", { name: /^Use / })).not.toBeInTheDocument();
  });

  it("takes an id typed by hand, explains each key style and clears a refusal once the field changes", async () => {
    signedIn();
    withCustom([]);
    on(
      "POST",
      DETECT,
      detected({
        base_url: "http://10.0.0.8:1234/",
        name: "10.0.0.8",
        id: "10-0-0-8",
        auth: "none",
        generation: "openai_chat",
        count_tokens: null,
        models: [],
      }),
    );
    on("POST", LIST, apiError(400, "invalid_request", "`lmstudio` is a provider listed in KPMR that Kaeso may add; choose another id.", { param: "id" }));
    const { user } = await renderApp(PATH);

    await user.click(await screen.findByRole("button", { name: "Add custom provider" }));
    const dialog = await screen.findByRole("dialog", { name: "Add custom provider" });
    await pickSoftware(user, dialog);
    await fill(user, within(dialog).getByRole("textbox", { name: "Base URL" }), "http://10.0.0.8:1234");
    await user.click(within(dialog).getByRole("button", { name: "Detect settings" }));
    expect(await within(dialog).findByText("The server lists no models yet.")).toBeInTheDocument();
    expect(within(dialog).getByText("Requests go out without a key, for a server on your own network.")).toBeInTheDocument();
    const name = within(dialog).getByRole("textbox", { name: "Name" });
    await user.clear(name);
    await user.type(name, "LM Studio");
    const id = within(dialog).getByRole("textbox", { name: "Id" });
    expect(id).toHaveValue("lm-studio");
    await user.clear(id);
    await user.type(id, "My Lab");
    await hoverReason(
      user,
      within(dialog).getByRole("button", { name: "Add custom provider" }),
      "Give the provider an id of lowercase letters, digits and hyphens",
    );
    await user.clear(id);
    await user.type(id, "LMSTUDIO");
    expect(id).toHaveValue("lmstudio");
    await user.click(within(dialog).getByRole("combobox", { name: "Key" }));
    await user.click(await screen.findByRole("option", { name: "Bearer token" }));
    expect(within(dialog).getByText("Sent as Authorization: Bearer, as OpenAI-compatible servers expect.")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("combobox", { name: "Key" }));
    await user.click(await screen.findByRole("option", { name: "No key" }));
    await user.click(within(dialog).getByRole("button", { name: "Add custom provider" }));
    await waitFor(() => expect(id).toHaveAccessibleDescription(/listed in KPMR/));
    await user.type(id, "-local");
    await waitFor(() => expect(id).not.toHaveAccessibleDescription(/listed in KPMR/));
    expect(requests("POST", DETECT)).toHaveLength(1);
    expect(requests("POST", LIST)[0]?.body).toMatchObject({ id: "lmstudio", name: "LM Studio", auth: "none", base_url: "http://10.0.0.8:1234/" });
    expect(requests("POST", KEYS)).toEqual([]);
  });

  it("uses the key only to detect settings for someone who can't add provider keys, and says when a key wasn't saved", async () => {
    withRights(ADMIN_ORG_RIGHTS.filter((r) => r !== "provider_credentials.create"));
    withCustom([]);
    on("POST", DETECT, detected());
    on("POST", LIST, customProvider({ id: "gpus-example-com", name: "gpus.example.com" }));
    const { user } = await renderApp(PATH);

    await user.click(await screen.findByRole("button", { name: "Add custom provider" }));
    const dialog = await screen.findByRole("dialog", { name: "Add custom provider" });
    await pickSoftware(user, dialog);
    expect(within(dialog).getByLabelText("API key")).toHaveAccessibleDescription(/used only to detect settings/);
    await fill(user, within(dialog).getByRole("textbox", { name: "Base URL" }), "https://gpus.example.com");
    await fill(user, within(dialog).getByLabelText("API key"), LAB_KEY);
    await user.click(within(dialog).getByRole("button", { name: "Detect settings" }));
    await user.click(await within(dialog).findByRole("button", { name: "Add custom provider" }));
    expect(await notifications().findByText("gpus.example.com added")).toBeInTheDocument();
    expect(requests("POST", KEYS)).toEqual([]);
  });

  it("adds the provider even when its key is refused, and says to add the key by hand", async () => {
    signedIn();
    withCustom([]);
    on("POST", DETECT, detected());
    on("POST", LIST, customProvider({ id: "gpus-example-com", name: "gpus.example.com" }));
    on("POST", KEYS, apiError(400, "invalid_request", "The secret must be 8 to 4096 characters.", { param: "secret" }));
    const { user } = await renderApp(PATH);

    await user.click(await screen.findByRole("button", { name: "Add custom provider" }));
    const dialog = await screen.findByRole("dialog", { name: "Add custom provider" });
    await pickSoftware(user, dialog);
    await fill(user, within(dialog).getByRole("textbox", { name: "Base URL" }), "https://gpus.example.com");
    await fill(user, within(dialog).getByLabelText("API key"), LAB_KEY);
    await user.click(within(dialog).getByRole("button", { name: "Detect settings" }));
    await user.click(await within(dialog).findByRole("button", { name: "Add custom provider" }));
    expect(await notifications().findByText("gpus.example.com added; add its key under Provider keys.")).toBeInTheDocument();
    expect(requests("POST", LIST)).toHaveLength(1);
  });

  it("changes a provider under its revision and never its id", async () => {
    signedIn();
    const research = customProvider();
    withCustom([research]);
    on("PATCH", ONE, customProvider({ name: "Research cluster", revision: 5 }));
    const { user } = await renderApp(PATH);

    await user.click(await screen.findByRole("button", { name: "Actions for Research vLLM" }));
    await user.click(await screen.findByRole("menuitem", { name: "Edit" }));
    const dialog = await screen.findByRole("dialog", { name: "Edit Research vLLM" });
    expect(within(dialog).getByRole("textbox", { name: "Id" })).toBeDisabled();
    const name = within(dialog).getByRole("textbox", { name: "Name" });
    await user.clear(name);
    await user.type(name, "Research cluster");
    await user.click(within(dialog).getByRole("switch", { name: "Also serves embeddings" }));
    await user.click(within(dialog).getByRole("button", { name: "Save" }));

    expect(await notifications().findByText("Research cluster saved")).toBeInTheDocument();
    const [sent] = requests("PATCH", ONE);
    expect(sent?.headers.get("if-match")).toBe('"4"');
    expect(sent?.body).toEqual({
      name: "Research cluster",
      base_url: "https://vllm.example.com/",
      auth: "bearer",
      generation: "openai_chat",
      more_formats: [],
      embeddings: "openai_embeddings",
      count_tokens: null,
      server: null,
      media: [],
      decisions: null,
    });
  });

  it("says a refused option's reason under it, beside what it is for", async () => {
    signedIn();
    withCustom([customProvider()]);
    on("PATCH", ONE, apiError(400, "invalid_request", "The server answers no embeddings.", { param: "embeddings" }));
    const { user } = await renderApp(PATH);

    await user.click(await screen.findByRole("button", { name: "Actions for Research vLLM" }));
    await user.click(await screen.findByRole("menuitem", { name: "Edit" }));
    const dialog = await screen.findByRole("dialog", { name: "Edit Research vLLM" });
    const option = within(dialog).getByRole("switch", { name: "Also serves embeddings" });
    expect(option).not.toHaveAttribute("aria-invalid");
    await user.click(option);
    await user.click(within(dialog).getByRole("button", { name: "Save" }));
    await waitFor(() => expect(option).toHaveAttribute("aria-invalid", "true"));
    expect(option).toHaveAccessibleDescription("In the OpenAI Embeddings format, at /v1/embeddings. The server answers no embeddings.");
  });

  it("keeps an edit's refusal beside its field until the field changes, and closes on Cancel", async () => {
    signedIn();
    withCustom([customProvider()]);
    on("PATCH", ONE, apiError(400, "invalid_request", "The name must be 1 to 100 characters, without control characters.", { param: "name" }));
    const { user } = await renderApp(PATH);

    await user.click(await screen.findByRole("button", { name: "Actions for Research vLLM" }));
    await user.click(await screen.findByRole("menuitem", { name: "Edit" }));
    const dialog = await screen.findByRole("dialog", { name: "Edit Research vLLM" });
    expect(dialog).toHaveAccessibleDescription("Kaeso calls it with these settings; a new address, key style or format marks its models unchecked.");
    await user.click(within(dialog).getByRole("button", { name: "Save" }));
    const name = within(dialog).getByRole("textbox", { name: "Name" });
    await waitFor(() => expect(name).toHaveAccessibleDescription(/1 to 100 characters/));
    await user.type(name, "s");
    await waitFor(() => expect(name).not.toHaveAccessibleDescription(/1 to 100 characters/));
    await user.click(within(dialog).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Edit Research vLLM" })).not.toBeInTheDocument());
  });

  it("draws the address to enter as code when an edit's base URL is refused", async () => {
    signedIn();
    withCustom([customProvider()]);
    on("PATCH", ONE, apiError(400, "invalid_request", "`localhost` is Kaeso's own container; enter `host.docker.internal` instead.", { param: "base_url" }));
    const { user } = await renderApp(PATH);

    await user.click(await screen.findByRole("button", { name: "Actions for Research vLLM" }));
    await user.click(await screen.findByRole("menuitem", { name: "Edit" }));
    const dialog = await screen.findByRole("dialog", { name: "Edit Research vLLM" });
    await user.click(within(dialog).getByRole("button", { name: "Save" }));

    expect(await within(dialog).findByText("host.docker.internal", { selector: "code" })).toBeInTheDocument();
    expect(within(dialog).getByRole("textbox", { name: "Base URL" })).toHaveAccessibleDescription(
      /localhost is Kaeso's own container; enter host\.docker\.internal instead\.$/,
    );
  });

  it("shows in a provider's sheet its server, how it is called and what else it serves, and closes it again", async () => {
    signedIn();
    withCustom([
      customProvider({ server: "vllm", embeddings: "openai_embeddings", count_tokens: "anthropic_messages", media: ["transcriptions"] }),
      customProvider({ id: "plain", name: "Plain proxy" }),
    ]);
    const { user, router } = await renderApp(PATH);
    await user.click(await within(await table()).findByText("Research vLLM"));
    const sheet = await screen.findByRole("dialog", { name: "Research vLLM" });
    expect(await within(sheet).findByRole("link", { name: /^vLLM/ })).toBeInTheDocument();
    expect(sheet).toHaveTextContent("https://vllm.example.com/");
    expect(
      within(sheet)
        .getAllByRole("listitem")
        .map((l) => l.textContent),
    ).toEqual(["Serves embeddings", "Counts tokens", "Serves transcriptions"]);
    await user.click(within(await table()).getByText("Plain proxy"));
    const plain = await screen.findByRole("dialog", { name: "Plain proxy" });
    expect(within(plain).queryByText("Server")).not.toBeInTheDocument();
    expect(within(plain).queryByRole("listitem")).not.toBeInTheDocument();
    await user.click(within(plain).getByRole("button", { name: "Close" }));
    await waitFor(() => expect(router.state.location.search).toEqual({ tab: "custom" }));
  });

  it("closes a provider's sheet once the provider is deleted from it", async () => {
    signedIn();
    withCustom([customProvider()]);
    on("DELETE", ONE, noContent());
    const { user, router } = await renderApp(PATH);
    await user.click(await within(await table()).findByText("Research vLLM"));
    const sheet = await screen.findByRole("dialog", { name: "Research vLLM" });
    await user.click(within(sheet).getByRole("button", { name: "Actions for Research vLLM" }));
    await user.click(await screen.findByRole("menuitem", { name: "Delete" }));
    withCustom([]);
    await user.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Delete provider" }));
    await waitFor(() => expect(router.state.location.search).toEqual({ tab: "custom" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Research vLLM" })).not.toBeInTheDocument());
  });

  it("says what deleting removes before it deletes", async () => {
    signedIn();
    withCustom([customProvider()]);
    on("DELETE", ONE, noContent);
    const { user } = await renderApp(PATH);

    await user.click(await screen.findByRole("button", { name: "Actions for Research vLLM" }));
    await user.click(await screen.findByRole("menuitem", { name: "Delete" }));
    const confirm = await screen.findByRole("alertdialog", { name: "Delete custom provider?" });
    expect(confirm).toHaveTextContent("Research vLLM is deleted with its 1 key and 3 models in 2 projects; requests to them fail.");
    await user.click(within(confirm).getByRole("button", { name: "Delete provider" }));

    expect(await notifications().findByText("Research vLLM deleted")).toBeInTheDocument();
    expect(requests("DELETE", ONE)[0]?.headers.get("if-match")).toBe('"4"');
  });

  it("says that nothing changes while nothing uses it", () => {
    const { container } = render(<>{deleteConsequence(customProvider({ in_use: { keys: 0, models: 0, projects: 0 } }))}</>);
    expect(container).toHaveTextContent("Nothing uses Research vLLM yet; requests are not affected.");
  });

  it("hides the tab from members who can't see custom providers and explains a missing manage right", async () => {
    withRights(ADMIN_ORG_RIGHTS.filter((r) => !r.startsWith("providers.custom")));
    withCustom([customProvider()]);
    await renderApp(PATH);
    expect(await screen.findByRole("grid", { name: "Provider keys" })).toBeInTheDocument();
    expect(screen.queryByRole("tab", { name: /Custom providers/ })).not.toBeInTheDocument();
    expect(requests("GET", LIST)).toEqual([]);
  });

  it("offers no adding without the manage right", async () => {
    withRights(ADMIN_ORG_RIGHTS.filter((r) => r !== "providers.custom.manage"));
    withCustom([]);
    await renderApp(PATH);
    await screen.findByRole("tab", { name: /Custom/, selected: true });
    expect(screen.queryByRole("button", { name: "Add custom provider" })).not.toBeInTheDocument();
  });

  it("offers the add action from the header, the create shortcut and the tab", async () => {
    signedIn();
    withCustom([customProvider()]);
    const { user } = await renderApp(`/orgs/${ORG}/providers`);

    await user.click(await screen.findByRole("tab", { name: /Custom providers/ }));
    expect(await within(await table()).findByText("Research vLLM")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Add custom provider" }));
    const dialog = await screen.findByRole("dialog", { name: "Add custom provider" });
    await user.click(within(dialog).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Add custom provider" })).not.toBeInTheDocument());

    await user.keyboard("c");
    expect(await screen.findByRole("dialog", { name: "Add custom provider" })).toBeInTheDocument();
  });

  it("says a provider's keys go first before it takes no key", async () => {
    signedIn();
    withCustom([customProvider()]);
    const { user } = await renderApp(PATH);

    await user.click(await screen.findByRole("button", { name: "Actions for Research vLLM" }));
    await user.click(await screen.findByRole("menuitem", { name: "Edit" }));
    const dialog = await screen.findByRole("dialog", { name: "Edit Research vLLM" });
    expect(within(dialog).queryByText(/Delete its keys under Provider keys first/)).not.toBeInTheDocument();
    await user.click(within(dialog).getByRole("combobox", { name: "Key" }));
    await user.click(await screen.findByRole("option", { name: "No key" }));
    expect(within(dialog).getByText("Delete its keys under Provider keys first; a provider without a key can't keep any.")).toBeInTheDocument();
  });

  it("closes the confirmation when the provider changed in the meantime and reloads it", async () => {
    signedIn();
    withCustom([customProvider()]);
    on("DELETE", ONE, apiError(412, "conflict", "This custom provider was changed since you loaded it; reload it and try again."));
    const { user } = await renderApp(PATH);

    await user.click(await screen.findByRole("button", { name: "Actions for Research vLLM" }));
    await user.click(await screen.findByRole("menuitem", { name: "Delete" }));
    const confirm = await screen.findByRole("alertdialog", { name: "Delete custom provider?" });
    await user.click(within(confirm).getByRole("button", { name: "Delete provider" }));
    expect(await notifications().findByText("This custom provider was changed since you loaded it; reload it and try again.")).toBeInTheDocument();
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
    expect(requests("GET", LIST).length).toBeGreaterThan(1);
  });

  it("shows viewers the providers without actions and says when the list can't load", async () => {
    withRights(ADMIN_ORG_RIGHTS.filter((r) => r !== "providers.custom.manage"));
    withCustom([customProvider()]);
    const { user } = await renderApp(PATH);
    expect(await within(await table()).findByText("Research vLLM")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Actions for Research vLLM" })).not.toBeInTheDocument();
    await user.click(screen.getByText("Research vLLM"));
    const sheet = await screen.findByRole("dialog", { name: "Research vLLM" });
    expect(sheet).toHaveTextContent("1 key · 3 models");
    expect(within(sheet).queryByRole("button", { name: "Edit" })).not.toBeInTheDocument();
  });

  it("offers to load the list again when it fails", async () => {
    signedIn();
    withCustom([]);
    let calls = 0;
    // The route's loader asks first and the page asks again as it opens; both are refused.
    on("GET", LIST, () => (++calls <= 2 ? apiError(400, "invalid_request", "The custom providers are locked.") : page([customProvider()])));
    const { user } = await renderApp(PATH);
    expect(await screen.findByText("The custom providers couldn't load")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Try again" }));
    expect(await within(await table()).findByText("Research vLLM")).toBeInTheDocument();
  });

  it("on a phone, says a provider's address under its name and what uses it at the end", async () => {
    asPhone();
    signedIn();
    withCustom([customProvider({ base_url: "http://gpus.example.com:8000/" })]);
    await renderApp(PATH);
    const row = (await within(await table()).findByText("Research vLLM")).closest('[role="row"]') as HTMLElement;
    expect(row).toHaveTextContent("Research vLLMhttp://gpus.example.com:8000");
    expect(row).toHaveTextContent("1 key · 3 models");
    expect(within(await table()).queryByText("Base URL")).not.toBeInTheDocument();
  });

  it("derives ids the gateway accepts from any name", () => {
    expect(idFromName("  Research vLLM (GPU) ")).toBe("research-vllm-gpu");
    expect(idFromName("Ünïcode Lab")).toBe("unicode-lab");
    expect(idFromName("a".repeat(50))).toHaveLength(40);
  });
});

describe("a custom provider's models", () => {
  it("offers the ids it lists and takes every value by hand", async () => {
    signedIn();
    projectData();
    modelsApi({ models: [catalogueModel()] });
    const research = customProvider();
    on("GET", "orgs/:org/providers", page([...providers, listed(research)]));
    on("GET", "orgs/:org/projects/:project/models/offered", {
      data: [
        { model_id: "meta-llama/Llama-3.3-70B", catalogue_model_id: null, detected: {} },
        { model_id: "qwen/qwen3-32b", catalogue_model_id: "cm_qwen", detected: {} },
      ],
    });
    on(
      "POST",
      "orgs/:org/projects/:project/models",
      catalogueModel({ id: "cm_llama", provider: "research-vllm", model_id: "meta-llama/Llama-3.3-70B", custom: true }),
    );
    const { user } = await renderApp(projectPath("models?add=true"));
    const dialog = await screen.findByRole("dialog", { name: /Add models/ });
    await user.click(within(dialog).getByRole("button", { description: "Provider" }));
    expect((await screen.findAllByRole("option"))[0]).toHaveAttribute("aria-posinset", "1");
    await user.keyboard("Research vLLM");
    await user.click(await screen.findByRole("option", { name: /^Research vLLM/ }));

    expect(await within(dialog).findByText("meta-llama/Llama-3.3-70B")).toBeInTheDocument();
    expect(within(dialog).queryByText("qwen/qwen3-32b")).not.toBeInTheDocument();
    expect(within(dialog).queryByRole("switch", { name: "Include deprecated" })).not.toBeInTheDocument();
    expect(requests("GET", "orgs/:org/projects/:project/models/search").filter((r) => r.query.get("provider") === "research-vllm")).toEqual([]);
    await user.click(within(dialog).getByRole("gridcell", { name: /Llama-3.3-70B/ }));

    const custom = await findStep(/Add a model from Research vLLM/);
    expect(within(custom).getByText(/Kaeso can't know these values for Research vLLM/)).toBeInTheDocument();
    expect(within(custom).queryByText("Saved values override KPMR for this project only.")).not.toBeInTheDocument();
    await user.click(within(custom).getAllByRole("checkbox", { name: "Text" })[0] as HTMLElement);
    await user.click(within(custom).getAllByRole("checkbox", { name: "Text" })[1] as HTMLElement);
    await fill(user, within(custom).getByRole("spinbutton", { name: "Context" }), "131072");
    await fill(user, within(custom).getByRole("spinbutton", { name: "Output limit" }), "8192");
    await fill(user, within(custom).getByRole("spinbutton", { name: "Input price" }), "0.2");
    await fill(user, within(custom).getByRole("spinbutton", { name: "Output price" }), "0.6");
    await user.click(within(custom).getByRole("button", { name: "Add model" }));

    expect(await notifications().findByText("Added meta-llama/Llama-3.3-70B")).toBeInTheDocument();
    expect(requests("POST", "orgs/:org/projects/:project/models").map((r) => r.body)).toEqual([
      {
        provider: "research-vllm",
        model_id: "meta-llama/Llama-3.3-70B",
        custom: true,
        overrides: {
          input_modalities: ["text"],
          output_modalities: ["text"],
          context_limit: 131072,
          output_limit: 8192,
          input_price: "0.2",
          output_price: "0.6",
          egress_dialect: "openai_chat",
          tool_call: false,
          reasoning: false,
          structured_output: false,
          temperature: false,
        },
      },
    ]);
  });

  it("fills in the limits and capabilities Kaeso found and leaves the prices to the person", async () => {
    signedIn();
    projectData();
    modelsApi({ models: [] });
    const research = customProvider();
    on("GET", "orgs/:org/providers", page([...providers, listed(research)]));
    on("GET", "orgs/:org/projects/:project/models/offered", {
      data: [
        {
          model_id: "meta-llama/Llama-3.3-70B-Instruct",
          catalogue_model_id: null,
          detected: {
            display_name: "Llama 3.3 70B Instruct",
            input_modalities: ["text"],
            output_modalities: ["text"],
            context_limit: 131072,
            output_limit: 16384,
            tool_call: true,
            structured_output: true,
          },
        },
        { model_id: "qwen/qwen3-32b", catalogue_model_id: null, detected: { context_limit: 40960 } },
      ],
    });
    on(
      "POST",
      "orgs/:org/projects/:project/models",
      catalogueModel({ id: "cm_llama", provider: "research-vllm", model_id: "meta-llama/Llama-3.3-70B-Instruct", custom: true }),
    );
    const { user } = await renderApp(projectPath("models?add=true"));
    const dialog = await screen.findByRole("dialog", { name: /Add models/ });
    await user.click(within(dialog).getByRole("button", { description: "Provider" }));
    expect((await screen.findAllByRole("option"))[0]).toHaveAttribute("aria-posinset", "1");
    await user.keyboard("Research vLLM");
    await user.click(await screen.findByRole("option", { name: /^Research vLLM/ }));
    expect(
      await within(dialog).findByText("Kaeso fills in the limits, capabilities and prices it can find for Research vLLM's models; you check them next."),
    ).toBeInTheDocument();
    await user.click(await within(dialog).findByRole("gridcell", { name: /Llama-3.3-70B-Instruct/ }));

    const custom = await findStep(/Add a model from Research vLLM/);
    expect(
      within(custom).getByText("Kaeso filled in what Research vLLM and KPMR say about meta-llama/Llama-3.3-70B-Instruct; check it and set its prices."),
    ).toBeInTheDocument();
    expect(within(custom).getByRole("spinbutton", { name: "Context" })).toHaveValue("131,072");
    expect(within(custom).getByRole("spinbutton", { name: "Output limit" })).toHaveValue("16,384");
    expect(within(custom).getByRole("spinbutton", { name: "Input price" })).toHaveValue("");
    const modelId = within(custom).getByRole("combobox", { name: "Model id" });
    await user.clear(modelId);
    await user.type(modelId, "qwen/qwen3-32b");
    expect(within(custom).getByLabelText("Context")).toHaveValue("40,960");
    await user.clear(modelId);
    await user.type(modelId, "meta-llama/Llama-3.3-70B-Instruct");
    expect(within(custom).getByLabelText("Context")).toHaveValue("131,072");
    await user.click(within(custom).getByLabelText("Context"));
    await hoverReason(user, within(custom).getByRole("button", { name: "Add model" }), "A custom model needs its input and output prices.");
    await fill(user, within(custom).getByRole("spinbutton", { name: "Input price" }), "0");
    await fill(user, within(custom).getByRole("spinbutton", { name: "Output price" }), "0");
    await user.click(within(custom).getByRole("button", { name: "Add model" }));

    expect(await notifications().findByText("Added meta-llama/Llama-3.3-70B-Instruct")).toBeInTheDocument();
    expect(requests("POST", "orgs/:org/projects/:project/models")[0]?.body).toMatchObject({
      provider: "research-vllm",
      model_id: "meta-llama/Llama-3.3-70B-Instruct",
      custom: true,
      overrides: {
        display_name: "Llama 3.3 70B Instruct",
        input_modalities: ["text"],
        output_modalities: ["text"],
        context_limit: 131072,
        output_limit: 16384,
        input_price: "0",
        output_price: "0",
        egress_dialect: "openai_chat",
        structured_output: true,
      },
    });
  });

  it("fills in the prices its list names, says where they are from, and never leaves them for another model", async () => {
    signedIn();
    projectData();
    modelsApi({ models: [] });
    const research = customProvider();
    on("GET", "orgs/:org/providers", page([...providers, listed(research)]));
    on("GET", "orgs/:org/projects/:project/models/offered", {
      data: [
        {
          model_id: "lab/chat",
          catalogue_model_id: null,
          detected: {
            input_modalities: ["text"],
            output_modalities: ["text"],
            context_limit: 400_000,
            output_limit: 128_000,
            input_price: "0.1",
            output_price: "0.5",
            price_tiers: [{ context_above: 272_000, input_price: "0.2", output_price: "0.75" }],
            unit_prices: [{ per: "search", of: "input", usd: "0.01" }],
          },
          from_listing: ["context_limit", "input_price", "output_price", "price_tiers", "unit_prices"],
          prices_left_out: ["audio", "image_output"],
        },
        { model_id: "lab/plain", catalogue_model_id: null, detected: {}, from_listing: [], prices_left_out: [] },
      ],
    });
    on("POST", "orgs/:org/projects/:project/models", catalogueModel({ id: "cm_chat", provider: "research-vllm", model_id: "lab/chat", custom: true }));
    const { user } = await renderApp(projectPath("models?add=true"));
    const dialog = await screen.findByRole("dialog", { name: /Add models/ });
    await user.click(within(dialog).getByRole("button", { description: "Provider" }));
    expect((await screen.findAllByRole("option"))[0]).toHaveAttribute("aria-posinset", "1");
    await user.keyboard("Research vLLM");
    await user.click(await screen.findByRole("option", { name: /^Research vLLM/ }));
    await user.click(await within(dialog).findByRole("gridcell", { name: /lab\/chat/ }));

    const custom = await findStep(/Add a model from Research vLLM/);
    expect(within(custom).getByText(/The prices are from Research vLLM's list, read as US dollars per token or web search; check them/)).toBeInTheDocument();
    const more = within(custom).getByText(/has more prices for this model: audio and image_output\. Kaeso doesn't count them/);
    const name = within(custom).getByRole("textbox", { name: "Display name" });
    expect(more.compareDocumentPosition(name) & Node.DOCUMENT_POSITION_FOLLOWING, "said before the form, not after it").toBeTruthy();
    const input = within(custom).getByRole("spinbutton", { name: "Input price" });
    expect(input).toHaveValue("0.1");
    expect(input).toHaveAccessibleDescription(/From Research vLLM's list/);
    expect(within(custom).getByRole("spinbutton", { name: "Price per web search" })).toHaveValue("0.01");
    expect(within(custom).getByRole("spinbutton", { name: "Price per web search" })).toHaveAccessibleDescription(/From Research vLLM's list/);
    expect(within(custom).getByRole("spinbutton", { name: "Context" })).toHaveAccessibleDescription(/From Research vLLM's list/);
    expect(within(custom).getByRole("spinbutton", { name: "Output limit" })).not.toHaveAccessibleDescription(/From Research vLLM's list/);
    const longPrompts = within(custom).getByRole("checkbox", { name: "Long prompts cost more" });
    expect(longPrompts).toBeChecked();
    expect(within(custom).getByText("Above 272K: $0.20 / $0.75")).toBeInTheDocument();
    await user.click(longPrompts);
    expect(longPrompts).not.toBeChecked();
    await user.click(longPrompts);
    expect(longPrompts).toBeChecked();

    const modelId = within(custom).getByRole("combobox", { name: "Model id" });
    await user.clear(modelId);
    await user.type(modelId, "lab/plain");
    expect(within(custom).getByRole("spinbutton", { name: "Input price" })).toHaveValue("");
    expect(within(custom).queryByRole("checkbox", { name: "Long prompts cost more" })).not.toBeInTheDocument();
    const search = () => within(custom).queryByRole("spinbutton", { name: "Price per web search" });
    expect(search(), "nothing says that it can't search").toHaveValue("");
    await user.click(within(within(custom).getByRole("group", { name: "Outputs" })).getByRole("checkbox", { name: "Images" }));
    expect(search()).not.toBeInTheDocument();
    await user.clear(modelId);
    await user.type(modelId, "lab/chat");

    const again = within(custom).getByRole("spinbutton", { name: "Input price" });
    await user.clear(again);
    await fill(user, again, "0.3");
    expect(again).not.toHaveAccessibleDescription(/From Research vLLM's list/);
    await user.click(within(custom).getByRole("button", { name: "Add model" }));
    expect(await notifications().findByText("Added lab/chat")).toBeInTheDocument();
    expect(requests("POST", "orgs/:org/projects/:project/models")[0]?.body).toMatchObject({
      model_id: "lab/chat",
      overrides: {
        input_price: "0.3",
        output_price: "0.5",
        price_tiers: [{ context_above: 272_000, input_price: "0.2", output_price: "0.75" }],
        unit_prices: [{ per: "search", of: "input", usd: "0.01" }],
      },
    });
  });

  it("keeps a refused model's values and another provider's ticks, and goes on to those once it is added", async () => {
    signedIn();
    projectData();
    modelsApi({ hits: [searchHit({ provider: "openai", model_id: "gpt-5" })] });
    const research = customProvider();
    on("GET", "orgs/:org/providers", page([...providers, listed(research)]));
    const detected = {
      input_modalities: ["text"],
      output_modalities: ["text"],
      context_limit: 400_000,
      output_limit: 128_000,
      input_price: "0.1",
      output_price: "0.5",
    };
    on("GET", "orgs/:org/projects/:project/models/offered", {
      data: [{ model_id: "lab/chat", catalogue_model_id: null, detected, from_listing: ["input_price", "output_price"], prices_left_out: [] }],
    });
    let refuse = true;
    on("POST", "orgs/:org/projects/:project/models", () =>
      refuse
        ? apiError(409, "conflict", "The catalogue already has `research-vllm/lab/chat`.")
        : catalogueModel({ id: "cm_chat", provider: "research-vllm", model_id: "lab/chat", custom: true }),
    );
    const { user } = await renderApp(projectPath("models?add=true"));
    const dialog = await screen.findByRole("dialog", { name: /Add models/ });
    await user.click(await within(dialog).findByRole("checkbox", { name: "Select gpt-5" }));
    await user.click(within(dialog).getByRole("button", { description: "Provider" }));
    expect((await screen.findAllByRole("option"))[0]).toHaveAttribute("aria-posinset", "1");
    await user.keyboard("Research vLLM");
    await user.click(await screen.findByRole("option", { name: /^Research vLLM/ }));
    expect(await within(dialog).findByText("Also ticked: 1 from OpenAI")).toBeInTheDocument();
    await user.click(await within(dialog).findByRole("gridcell", { name: /lab\/chat/ }));

    const custom = await findStep(/Add a model from Research vLLM/);
    await user.click(within(custom).getByRole("button", { name: "Add model" }));
    expect((await notifications().findAllByText(/The catalogue already has/)).length).toBeGreaterThan(0);
    const input = within(custom).getByRole("spinbutton", { name: "Input price" });
    expect(input).toHaveValue("0.1");
    expect(input).toHaveAccessibleDescription(/From Research vLLM's list/);

    refuse = false;
    await user.click(within(custom).getByRole("button", { name: "Add model" }));
    expect(await notifications().findByText("Added lab/chat")).toBeInTheDocument();
    expect(await screen.findByText("Also ticked: 1 from OpenAI")).toBeInTheDocument();
    expect(requests("POST", "orgs/:org/projects/:project/models").map((r) => r.body)).toEqual([
      expect.objectContaining({ provider: "research-vllm", model_id: "lab/chat" }),
      expect.objectContaining({ provider: "research-vllm", model_id: "lab/chat" }),
    ]);
    expect(requests("POST", "orgs/:org/projects/:project/models/batch")).toEqual([]);
  });

  it("starts a model in the format its list names, and one whose list says nothing in the provider's first", async () => {
    signedIn();
    projectData();
    modelsApi({ models: [] });
    const research = customProvider({ more_formats: [{ format: "anthropic_messages", count_tokens: false }] });
    on("GET", "orgs/:org/providers", page([...providers, listed(research)]));
    const offered = { catalogue_model_id: null, from_listing: [], prices_left_out: [] };
    on("GET", "orgs/:org/projects/:project/models/offered", {
      data: [
        { ...offered, model_id: "lab/claude", detected: { egress_dialect: "anthropic_messages" } },
        { ...offered, model_id: "lab/embed", detected: { egress_dialect: "openai_embeddings" } },
      ],
    });
    const { user } = await renderApp(projectPath("models?add=true"));
    const dialog = await screen.findByRole("dialog", { name: /Add models/ });
    await user.click(within(dialog).getByRole("button", { description: "Provider" }));
    expect((await screen.findAllByRole("option"))[0]).toHaveAttribute("aria-posinset", "1");
    await user.keyboard("Research vLLM");
    await user.click(await screen.findByRole("option", { name: /^Research vLLM/ }));
    await user.click(await within(dialog).findByRole("gridcell", { name: /lab\/claude/ }));

    const custom = await findStep(/Add a model from Research vLLM/);
    const format = () => within(custom).getByRole("combobox", { name: "Sends as" });
    expect(format()).toHaveTextContent("Anthropic Messages");
    const modelId = within(custom).getByRole("combobox", { name: "Model id" });
    await user.clear(modelId);
    // The provider serves no embeddings, so the format KPMR knows for the name isn't one it takes.
    await user.type(modelId, "lab/embed");
    expect(format()).toHaveTextContent("OpenAI Chat Completions");
  });

  it("falls back to typing an id when the provider lists nothing", async () => {
    signedIn();
    projectData();
    modelsApi({ models: [] });
    const research = customProvider({ auth: "none" });
    on("GET", "orgs/:org/providers", page([...providers, listed(research)]));
    on(
      "GET",
      "orgs/:org/projects/:project/models/offered",
      apiError(404, "not_found", "The custom provider `research-vllm` has no model listing; type the model id instead."),
    );
    const { user } = await renderApp(projectPath("models?add=true"));
    const dialog = await screen.findByRole("dialog", { name: /Add models/ });
    await user.click(within(dialog).getByRole("button", { description: "Provider" }));
    expect((await screen.findAllByRole("option"))[0]).toHaveAttribute("aria-posinset", "1");
    await user.keyboard("Research vLLM");
    await user.click(await screen.findByRole("option", { name: /^Research vLLM/ }));

    expect(await within(dialog).findByText("The custom provider `research-vllm` has no model listing; type the model id instead.")).toBeInTheDocument();
    expect(within(dialog).queryByText(/fail until someone adds a key/)).not.toBeInTheDocument();
    await user.click(within(dialog).getAllByRole("button", { name: "Type a model id" })[0] as HTMLElement);
    expect(await findStep(/Add a model from Research vLLM/)).toBeInTheDocument();
  });

  it("narrows the listed ids by the search, says when none match, and takes an id typed by hand", async () => {
    signedIn();
    projectData();
    modelsApi({ models: [] });
    const research = customProvider();
    on("GET", "orgs/:org/providers", page([...providers, listed(research)]));
    on("GET", "orgs/:org/projects/:project/models/offered", { data: [{ model_id: "meta-llama/Llama-3.3-70B", catalogue_model_id: null, detected: {} }] });
    const { user } = await renderApp(projectPath("models?add=true"));
    const dialog = await screen.findByRole("dialog", { name: /Add models/ });
    await user.click(within(dialog).getByRole("button", { description: "Provider" }));
    expect((await screen.findAllByRole("option"))[0]).toHaveAttribute("aria-posinset", "1");
    await user.keyboard("Research vLLM");
    await user.click(await screen.findByRole("option", { name: /^Research vLLM/ }));
    expect(await within(dialog).findByText("meta-llama/Llama-3.3-70B")).toBeInTheDocument();

    await user.type(within(dialog).getByRole("searchbox", { name: "Search models" }), "qwen");
    expect(await within(dialog).findByText("Research vLLM lists no model with that name; type its id instead.")).toBeInTheDocument();
    await user.keyboard("{Meta>}{Enter}{/Meta}");
    const custom = await findStep(/Add a model from Research vLLM/);
    const id = within(custom).getByRole("combobox", { name: "Model id" });
    await user.type(id, "qwen3-32b");
    expect(within(custom).getByText(/Kaeso can't know these values for Research vLLM/)).toBeInTheDocument();
    expect(within(custom).getByText("OpenAI Chat Completions")).toBeInTheDocument();
  });

  it("adds the models ticked at another provider from the organization's own one too", async () => {
    signedIn();
    projectData();
    modelsApi({ models: [], hits: [searchHit()] });
    on("GET", "orgs/:org/providers", page([...providers, listed(customProvider())]));
    on("GET", "orgs/:org/projects/:project/models/offered", { data: [] });
    on("POST", "orgs/:org/projects/:project/models/batch", { added: [catalogueModel({ model_id: "gpt-5" })], skipped: [] });
    const { user } = await renderApp(projectPath("models?add=true"));
    const dialog = await screen.findByRole("dialog", { name: /Add models/ });
    await user.click(await within(dialog).findByRole("checkbox", { name: "Select gpt-5" }));
    await user.click(within(dialog).getByRole("button", { description: "Provider" }));
    expect((await screen.findAllByRole("option"))[0]).toHaveAttribute("aria-posinset", "1");
    await user.keyboard("Research vLLM");
    await user.click(await screen.findByRole("option", { name: /^Research vLLM/ }));
    expect(await within(dialog).findByText("Also ticked: 1 from OpenAI")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Add 1 model" }));
    await waitFor(() =>
      expect(requests("POST", "orgs/:org/projects/:project/models/batch").map((r) => r.body)).toEqual([{ provider: "openai", model_ids: ["gpt-5"] }]),
    );
  });

  it("says when every model the provider lists is in the catalogue", async () => {
    signedIn();
    projectData();
    modelsApi({ models: [] });
    const research = customProvider();
    on("GET", "orgs/:org/providers", page([...providers, listed(research)]));
    on("GET", "orgs/:org/projects/:project/models/offered", { data: [{ model_id: "qwen/qwen3-32b", catalogue_model_id: "cm_qwen", detected: {} }] });
    const { user } = await renderApp(projectPath("models?add=true"));
    const dialog = await screen.findByRole("dialog", { name: /Add models/ });
    await user.click(within(dialog).getByRole("button", { description: "Provider" }));
    expect((await screen.findAllByRole("option"))[0]).toHaveAttribute("aria-posinset", "1");
    await user.keyboard("Research vLLM");
    await user.click(await screen.findByRole("option", { name: /^Research vLLM/ }));
    expect(await within(dialog).findByText("Every model Research vLLM lists is in the catalogue already.")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Type a model id" }));
    expect(await findStep(/Add a model from Research vLLM/)).toBeInTheDocument();
  });

  it("leaves a provider without a key out of the provider key dialog", async () => {
    signedIn();
    const open = customProvider({ id: "open-lab", name: "Open lab", auth: "none" });
    const keyed = customProvider({ id: "keyed-lab", name: "Keyed lab" });
    on("GET", "orgs/:org/providers", page([...providers, listed(open), listed(keyed)]));
    on("GET", "orgs/:org/credentials", { data: [] });
    const { user } = await renderApp(`/orgs/${ORG}/providers`);

    await user.click((await screen.findAllByRole("button", { name: "Add provider key" }))[0] as HTMLElement);
    const dialog = await screen.findByRole("dialog", { name: /Add provider key/ });
    expect(within(dialog).queryByRole("radio", { name: /^Open lab/ })).not.toBeInTheDocument();
    await user.click(within(dialog).getByRole("radio", { name: /^Keyed lab/ }));
    expect(await within(dialog).findByText("Paste the key that Keyed lab expects.")).toBeInTheDocument();
  });
});
