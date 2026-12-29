import { QueryClient } from "@tanstack/react-query";
import { screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { logEntryQuery } from "~/api/queries/logs";
import { Route as LogsRoute } from "~/routes/_app/orgs/$org/projects/$project/logs";
import { ALL_ORG_RIGHTS, ALL_PROJECT_RIGHTS, ORG, PROJECT, USER, signedIn, whoAmI, withRights, without } from "~/test/fixtures";
import { alias, apiKey, catalogueModel, externalSource, me, projectData, projectPath, serviceAccount } from "~/test/fixtures/project";
import { logContent, logEntry, logRow, logsData, playgroundModel } from "~/test/fixtures/project-logs";
import { notifications } from "~/test/fixtures/org";
import { readRecent } from "~/shell/recent";
import { apiError, on, page, requests } from "~/test/network";
import { asPhone } from "~/test/phone";
import { renderApp } from "~/test/render";

const sheet = () => screen.findByRole("dialog", { name: /^\d{3}/ });
const section = (container: HTMLElement, name: string) => within(container).getByRole("heading", { name }).closest("section") as HTMLElement;
const noSection = (container: HTMLElement, name: string) => expect(within(container).queryByRole("heading", { name })).not.toBeInTheDocument();
const openTab = async (user: { click: (el: Element) => Promise<void> }, name: string) => {
  await user.click(await within(await sheet()).findByRole("tab", { name }));
  return within(await sheet()).findByRole("tabpanel");
};

const chatRequest = {
  model: "gpt-5.4-mini",
  temperature: 0.2,
  max_tokens: 300,
  messages: [
    { role: "system", content: "Be brief." },
    { role: "user", content: "Where is order 7?" },
  ],
  tools: [
    { type: "function", function: { name: "lookup_order", description: "Find an order by number", parameters: { type: "object" } } },
    { type: "web_search" },
  ],
};
const kppReply = {
  blocks: [{ text: { text: "Order 7 shipped yesterday." } }, { unknown: { kind: "citation", url: "https://example.com" } }],
  id: "resp_1",
  model: "gpt-5.4-mini",
  stop: "end_turn",
};

describe("LogInspector", () => {
  it("on a phone, says under the title that a request streamed, where a wide sheet has a badge", async () => {
    asPhone();
    signedIn();
    projectData({ models: [catalogueModel()] });
    logsData({ rows: [logRow()], entries: [logEntry({ id: "req_0042", endpoint: "/v1/messages", stream: true })] });
    await renderApp(projectPath("logs?log=req_0042"));
    await waitFor(async () => expect(await sheet()).toHaveTextContent("/v1/messages · Streamed · req_0042"));
  });

  it("names the model a router chose beside the router that was asked, and nothing for other requests", async () => {
    signedIn();
    projectData({ models: [catalogueModel()] });
    const asked = logEntry({ id: "req_routed", provider: "openrouter", model: "openrouter/auto", chosen_model: "openai/gpt-5.4-mini" });
    logsData({ rows: [logRow()], entries: [asked, { ...asked, id: "req_plain", chosen_model: null }] });
    const { unmount } = await renderApp(projectPath("logs?log=req_routed"));
    const row = (await within(await sheet()).findByText("Chosen by the router")).parentElement as HTMLElement;
    expect(row).toHaveTextContent("openai/gpt-5.4-mini");
    expect(await sheet()).toHaveTextContent("openrouter/auto");
    unmount();

    await renderApp(projectPath("logs?log=req_plain"));
    expect(await sheet()).toHaveTextContent("openrouter/auto");
    expect(within(await sheet()).queryByText("Chosen by the router")).not.toBeInTheDocument();
  });

  it("heads a request with its model's name, or with the id of one without a name in the ids' typeface", async () => {
    signedIn();
    projectData({ models: [catalogueModel()] });
    const named = logEntry({ id: "req_named", provider: "anthropic", model: "claude-sonnet-4-5" });
    logsData({
      rows: [logRow()],
      entries: [named, { ...named, id: "req_plain", model: "text-embedding-3" }, { ...named, id: "req_none", model: "", endpoint: "/v1/files" }],
    });
    const first = await renderApp(projectPath("logs?log=req_named"));
    expect(await within(await sheet()).findByText("Claude Sonnet 4.5", { selector: "h2 *" })).not.toHaveClass("mono");
    first.unmount();
    const second = await renderApp(projectPath("logs?log=req_plain"));
    expect(await within(await sheet()).findByText("text-embedding-3", { selector: "h2 *" })).toHaveClass("mono");
    second.unmount();
    // A request without a model is headed by its endpoint, which isn't an id.
    await renderApp(projectPath("logs?log=req_none"));
    expect(await within(await sheet()).findByText("/v1/files", { selector: "h2 *" })).not.toHaveClass("mono");
  });

  it("sums up a failed streamed request from the playground", async () => {
    signedIn();
    projectData({ accounts: [serviceAccount()], models: [catalogueModel()] });
    logsData({
      rows: [logRow()],
      entries: [
        logEntry({
          id: "req_0042",
          status: 502,
          endpoint: "/v1/messages",
          provider: "anthropic",
          model: "claude-sonnet-4-5",
          requested_model: "fast",
          ingress_dialect: "openai_chat",
          egress_dialect: "anthropic_messages",
          error_kind: "stream_interrupted",
          error_message: "The provider closed the stream.",
          stream: true,
          stream_progress: { events: 12, bytes: 2048, first_byte_ms: null, keepalives: 3, processing_us: 180 },
          ttfb_ms: null,
          overhead_us: 14_000,
          request_upload_us: 40,
          key_id: null,
          source: "playground",
          has_content: false,
          upstream_request_id: "",
          user_agent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Safari/605.1.15",
          principal_kind: "service_account",
          principal_id: "sa_deploy",
          usage: { input_tokens: 100, output_tokens: 40, cache_read_tokens: 20, cache_write_tokens: 0, reasoning_tokens: 10, estimated: true },
        }),
      ],
    });
    await renderApp(projectPath("logs?log=req_0042"));

    const dialog = await sheet();
    expect(dialog).toHaveAccessibleName(/^502.*Claude Sonnet 4\.5$/);
    expect(dialog).toHaveTextContent("/v1/messages · req_0042");
    expect(within(dialog).getByText("Streamed")).toBeInTheDocument();
    expect(dialog).toHaveTextContent("Content not logged: logging was off for the organization or the project, or the content has passed its retention.");
    const outcome = section(dialog, "Outcome");
    expect(outcome).toHaveTextContent("Stream interrupted");
    expect(outcome).toHaveTextContent("Message from AnthropicThe provider closed the stream.");
    expect(within(dialog).getByRole("group", { name: "Summary" })).toHaveTextContent("None arrived");
    expect(dialog).toHaveTextContent("120 in · 30 out · 10 reasoning");
    const timing = section(dialog, "Timing");
    expect(within(timing).queryByRole("img")).not.toBeInTheDocument();
    expect(timing).toHaveTextContent("Request upload40 µs");
    expect(timing).toHaveTextContent("Kaeso overhead14 ms");
    expect(timing).toHaveTextContent("Stream processing180 µs");
    const route = section(dialog, "Route");
    expect(route).toHaveTextContent("OpenAI Chat Completions → Anthropic Messages");
    expect(route).toHaveTextContent("Requested asfast");
    expect(route).toHaveTextContent("Claude Sonnet 4.5claude-sonnet-4-5");
    expect(route).toHaveTextContent("Anthropic");
    const sentBy = section(dialog, "Sent by");
    expect(sentBy).toHaveTextContent("Service account");
    expect(sentBy).toHaveTextContent("ci-deploy");
    expect(sentBy).toHaveTextContent("Playground");
    expect(sentBy).toHaveTextContent("Safari on macOS");
    const stream = section(dialog, "Stream");
    expect(stream).toHaveTextContent("12");
    expect(stream).toHaveTextContent("2.0 KB");
    expect(stream).toHaveTextContent("None");
    const usage = section(dialog, "Usage");
    expect(usage).toHaveTextContent("Estimated");
    expect(usage).toHaveTextContent("The stream ended before the provider's final count; cost and limits use these numbers.");
  });

  it("leads from a refused provider key to replacing it, for those who may", async () => {
    signedIn();
    const refused = { status: 502, error_kind: "authentication", error_message: "Incorrect API key provided.", billed_to: "cred_openai" };
    logsData({ rows: [logRow(refused)], entries: [logEntry(refused)] });
    await renderApp(projectPath("logs?log=req_0001"));
    const outcome = section(await sheet(), "Outcome");
    expect(within(outcome).getByRole("link", { name: "Replace it" })).toHaveAttribute("href", `/orgs/${ORG}/providers?replace=cred_openai`);
  });

  it.each([
    ["someone who may not replace it", { billed_to: "cred_openai" }, ["provider_credentials.replace"]] as const,
    ["a request no provider got", { billed_to: null }, []] as const,
  ])("offers no replacement of the provider key to %s", async (_, entry, missing) => {
    withRights(ALL_ORG_RIGHTS.filter((r) => !(missing as readonly string[]).includes(r)));
    const refused = { status: 502, error_kind: "authentication", error_message: "Incorrect API key provided.", ...entry };
    logsData({ rows: [logRow(refused)], entries: [logEntry(refused)] });
    await renderApp(projectPath("logs?log=req_0001"));
    const outcome = section(await sheet(), "Outcome");
    expect(outcome).toHaveTextContent("Incorrect API key provided.");
    expect(within(outcome).queryByRole("link", { name: "Replace it" })).not.toBeInTheDocument();
  });

  it("remembers a request opened by a link with its project's name, before the organization's list of projects is in", async () => {
    signedIn();
    projectData();
    logsData({ rows: [logRow()], entries: [logEntry()] });
    on("GET", "orgs/:org/projects", () => new Promise(() => {}));
    await renderApp(projectPath("logs?log=req_0001"));
    await waitFor(() => expect(readRecent().find((r) => r.kind === "request")?.detail).toMatch(/^Checkout assistant, /));
  });

  it("names a replaced key as replaced", async () => {
    signedIn();
    projectData({ keys: [apiKey({ replaced_by: "key_next" })] });
    logsData({ rows: [logRow()], entries: [logEntry()] });
    await renderApp(projectPath("logs?log=req_0001"));

    expect(section(await sheet(), "Sent by")).toHaveTextContent("checkout-web (replaced)");
  });

  it("shows the timing and the key of a plain request", async () => {
    signedIn();
    projectData({ keys: [apiKey()] });
    logsData({
      rows: [logRow()],
      entries: [logEntry({ usage: { input_tokens: 0, output_tokens: 0, cache_read_tokens: 0, cache_write_tokens: 0, reasoning_tokens: 0, estimated: false } })],
    });
    await renderApp(projectPath("logs?log=req_0001"));

    const dialog = await sheet();
    expect(dialog).toHaveTextContent("/v1/chat/completions · req_0001");
    const timing = section(dialog, "Timing");
    expect(within(timing).getByRole("img")).toHaveAccessibleName("Time to first byte 420 ms of 1.3 s total");
    expect(timing).toHaveTextContent("Request upload40 ms");
    expect(timing).toHaveTextContent("Kaeso overhead3 ms");
    expect(timing).not.toHaveTextContent("Stream processing");
    expect(within(dialog).getByRole("group", { name: "Summary" })).toHaveTextContent("From the provider");
    expect(within(dialog).getByRole("group", { name: "Summary" })).toHaveTextContent("None counted");
    noSection(dialog, "Outcome");
    noSection(dialog, "Usage");
    noSection(dialog, "Stream");
    const route = section(dialog, "Route");
    expect(route).toHaveTextContent("OpenAI Chat Completions");
    expect(route).not.toHaveTextContent("→");
    expect(route).toHaveTextContent("chatcmpl-abc123");
    const sentBy = section(dialog, "Sent by");
    expect(sentBy).toHaveTextContent("Member");
    expect(sentBy).toHaveTextContent("Ada Okafor (you)");
    expect(sentBy).toHaveTextContent("checkout-web");
    expect(sentBy).toHaveTextContent("openai-python/1.40.0");
  });

  it("says how much of the input came from the cache and marks a request sent without a breakpoint", async () => {
    signedIn();
    projectData();
    const usage = { input_tokens: 563_000, output_tokens: 40, cache_read_tokens: 0, cache_write_tokens: 0, reasoning_tokens: 0, estimated: false };
    logsData({
      rows: [logRow()],
      entries: [logEntry({ ingress_dialect: "openai_responses", egress_dialect: "anthropic_messages", provider: "anthropic", cache_breakpoints: 0, usage })],
    });
    await renderApp(projectPath("logs?log=req_0001"));

    const usageSection = section(await sheet(), "Usage");
    expect(usageSection).toHaveTextContent("No cache breakpoint");
    expect(usageSection).toHaveTextContent(
      "Sent without cache_control, and nothing was read from or written to the cache; Anthropic caches only the prompt a request marks.",
    );
    expect(usageSection).toHaveTextContent("Read from the cache0%");
    expect(usageSection).toHaveTextContent("Cache breakpoints0");
  });

  it("says when Kaeso capped a web search for a spend budget", async () => {
    signedIn();
    projectData();
    logsData({ rows: [logRow()], entries: [logEntry({ endpoint: "/v1/responses", ingress_dialect: "openai_responses", search_cap: 5 })] });
    await renderApp(projectPath("logs?log=req_0001"));

    const route = section(await sheet(), "Route");
    expect(route).toHaveTextContent("Web searchesCapped by Kaeso at 5 searches for the spend budget");
  });

  it("leaves the breakpoint mark out when an Anthropic-format provider cached a prompt sent without marks", async () => {
    signedIn();
    projectData();
    const usage = { input_tokens: 1_000, output_tokens: 40, cache_read_tokens: 9_000, cache_write_tokens: 0, reasoning_tokens: 0, estimated: false };
    logsData({
      rows: [logRow()],
      entries: [
        logEntry({
          ingress_dialect: "anthropic_messages",
          egress_dialect: "anthropic_messages",
          provider: "anthropic-compatible",
          cache_breakpoints: 0,
          usage,
        }),
      ],
    });
    await renderApp(projectPath("logs?log=req_0001"));

    const usageSection = section(await sheet(), "Usage");
    expect(usageSection).toHaveTextContent("Read from the cache90%");
    expect(usageSection).toHaveTextContent("Cache breakpoints0");
    expect(usageSection).not.toHaveTextContent("No cache breakpoint");
    expect(usageSection).not.toHaveTextContent("nothing was read");
  });

  it.each([
    ["hit", "Response cacheAnswered from the cache, at no provider cost"],
    ["miss", "Response cacheNot in the cache; sent to the provider"],
    ["bypass", "Response cacheNot cacheable, or skipped by the app"],
  ] as const)("says what the response cache did with the request: %s", async (result, text) => {
    signedIn();
    projectData();
    logsData({ rows: [logRow()], entries: [logEntry({ response_cache: result })] });
    await renderApp(projectPath("logs?log=req_0001"));
    expect(section(await sheet(), "Usage")).toHaveTextContent(text);
  });

  it("counts the images an image request sent and made, with the size and quality", async () => {
    signedIn();
    projectData();
    logsData({
      rows: [logRow()],
      entries: [logEntry({ endpoint: "images/edits", media: { unit: "image", input: 2, output: 1, detail: "1024x1024 high" } })],
    });
    await renderApp(projectPath("logs?log=req_0001"));
    expect(section(await sheet(), "Route")).toHaveTextContent("Images2 sent · 1 made1024x1024 high");
  });

  it("says a cost no price covers is unknown, not $0", async () => {
    signedIn();
    projectData();
    logsData({
      rows: [logRow({ cost: "0", cost_known: false })],
      entries: [logEntry({ endpoint: "videos/completed", cost: "0", cost_known: false, media: { unit: "video", input: 1, output: 8000, detail: "720p" } })],
    });
    await renderApp(projectPath("logs?log=req_0001"));
    const sheetEl = await sheet();
    expect(await within(sheetEl).findByText("No price for what it made")).toBeInTheDocument();
    expect(within(sheetEl).getAllByText("Unknown").length).toBeGreaterThan(0);
  });

  describe("a web search without a price", () => {
    const searched = (overrides = {}) =>
      logEntry({
        endpoint: "/v1/responses",
        provider: "lab",
        model: "gpt-6.2-sol",
        cost: "0.0198807",
        cost_known: false,
        converted_cost: null,
        prices: { input_price: "2", output_price: "10" } as never,
        ...overrides,
      });
    const model = (unit_prices: { per: string; of: string; usd: string }[] = []) =>
      catalogueModel({ id: "cm_sol", provider: "lab", model_id: "gpt-6.2-sol", custom: true, effective: { ...catalogueModel().effective, unit_prices } });

    it("says so with what the tokens cost, and leads to the dialog that sets it", async () => {
      signedIn();
      projectData({ models: [model()] });
      logsData({ rows: [logRow({ cost_known: false })], entries: [searched()] });
      await renderApp(projectPath("logs?log=req_0001"));
      const summary = within(await sheet()).getByRole("group", { name: "Summary" });
      expect(summary).toHaveTextContent("At least $0.0199The model had no price per web search · Set price");
      const link = await within(summary).findByRole("link", { name: "Set price" });
      expect(link).toHaveAttribute("href", projectPath("models?tab=prices&set=lab%2Fgpt-6.2-sol"));
    });

    it("says it in words alone to who can't set prices", async () => {
      signedIn({ projectRights: ALL_PROJECT_RIGHTS.filter((r) => r !== "prices.manage") });
      projectData({ models: [model()] });
      logsData({ rows: [logRow({ cost_known: false })], entries: [searched()] });
      await renderApp(projectPath("logs?log=req_0001"));
      expect(await within(await sheet()).findByText("The model had no price per web search")).toBeInTheDocument();
      expect(within(await sheet()).queryByRole("link", { name: "Set price" })).not.toBeInTheDocument();
    });

    it("leads nowhere once the model has a price, and names no amount where the tokens cost nothing", async () => {
      signedIn();
      projectData({ models: [model([{ per: "search", of: "input", usd: "0.01" }])] });
      logsData({ rows: [logRow({ cost_known: false })], entries: [searched({ cost: "0" })] });
      await renderApp(projectPath("logs?log=req_0001"));
      expect(await within(await sheet()).findByText("The model had no price per web search")).toBeInTheDocument();
      expect(within(await sheet()).queryByRole("link", { name: "Set price" })).not.toBeInTheDocument();
      expect(within(await sheet()).getByRole("group", { name: "Summary" })).toHaveTextContent("CostUnknown");
    });

    it("names a web search as an example where the provider may have billed another rate", async () => {
      signedIn();
      projectData({ models: [catalogueModel({ id: "cm_sol", provider: "openai", model_id: "gpt-6.2-sol" })] });
      logsData({ rows: [logRow({ cost_known: false })], entries: [searched({ provider: "openai" })] });
      await renderApp(projectPath("logs?log=req_0001"));
      const summary = within(await sheet()).getByRole("group", { name: "Summary" });
      expect(await within(summary).findByRole("link", { name: "Set price" })).toHaveAttribute(
        "href",
        projectPath("models?tab=prices&set=openai%2Fgpt-6.2-sol"),
      );
      expect(summary).toHaveTextContent("CostUnknownNo price for all it used, such as a web search · Set price");
    });

    it.each([
      ["the output had no price either", { prices: { input_price: "2" } }],
      ["Kaeso capped its searches, which it does only with a price for them", { search_cap: 5 }],
      ["the provider may have billed another rate and the model isn't in the catalogue", { provider: "openai" }],
      ["it made something else as well", { media: { unit: "image", input: 0, output: 1, detail: "" } }],
    ])("names only a missing price when %s", async (_why, overrides) => {
      signedIn();
      projectData({ models: [model()] });
      logsData({ rows: [logRow({ cost_known: false })], entries: [searched(overrides)] });
      await renderApp(projectPath("logs?log=req_0001"));
      expect(await within(await sheet()).findByText("No price for what it made")).toBeInTheDocument();
    });
  });

  it("says the cost of a job Kaeso ended without hearing from its provider is unknown, and why", async () => {
    signedIn();
    projectData();
    logsData({
      rows: [logRow({ cost: "0", cost_known: false, status: 504 })],
      entries: [
        logEntry({
          endpoint: "videos/expired",
          status: 504,
          error_kind: "timeout",
          error_message: "Kaeso stopped waiting a day after the video started; it couldn't ask its provider.",
          cost: "0",
          cost_known: false,
          cost_basis: "reported",
        }),
      ],
    });
    await renderApp(projectPath("logs?log=req_0001"));
    const sheetEl = await sheet();
    expect(await within(sheetEl).findByText("Kaeso couldn't ask the provider how the job ended")).toBeInTheDocument();
    expect(within(sheetEl).getAllByText("Unknown").length).toBeGreaterThan(0);
    expect(within(section(sheetEl, "Outcome")).queryByText(/Message from/)).toBeNull();
    expect(within(sheetEl).getByText("Kaeso stopped waiting a day after the video started; it couldn't ask its provider.")).toBeInTheDocument();
  });

  it("says when a cost comes from the audio length Kaeso read from the file", async () => {
    signedIn();
    projectData();
    logsData({
      rows: [logRow({ cost: "0.00015" })],
      entries: [
        logEntry({
          endpoint: "audio/transcriptions",
          cost: "0.00015",
          cost_basis: "measured",
          media: { unit: "millisecond", input: 1500, output: 0, detail: "srt" },
        }),
      ],
    });
    await renderApp(projectPath("logs?log=req_0001"));
    expect(await within(await sheet()).findByText("From the audio's length, which Kaeso read from the file")).toBeInTheDocument();
  });

  it("tells why an observed request has no content without blaming logging", async () => {
    signedIn();
    projectData({ sources: [externalSource()] });
    const observed = { source: "observed" as const, source_id: "src_claude", key_id: null, has_content: false, content: null };
    logsData({ rows: [logRow(observed)], entries: [logEntry(observed)] });
    const { user } = await renderApp(projectPath("logs?log=req_0001"));
    await openTab(user, "Request");
    const panel = await sheet();
    expect(await within(panel).findByText("Content not kept")).toBeInTheDocument();
    expect(within(panel).getByText("The source keeps no content, its client sent none, or its retention has passed.")).toBeInTheDocument();
    expect(within(panel).queryByText(/Logging was off/)).not.toBeInTheDocument();
  });

  it("says a source reported an observed request, names the source and the cost it reported", async () => {
    signedIn();
    projectData({ sources: [externalSource()] });
    const observed = { source: "observed" as const, source_id: "src_claude", key_id: null, cost: "0.5", cost_basis: "source" as const, has_content: false };
    logsData({ rows: [logRow(observed)], entries: [logEntry(observed)] });
    const { user, router } = await renderApp(projectPath("logs?log=req_0001"));
    const panel = await sheet();
    expect(await within(panel).findByText("Observed, not routed")).toBeInTheDocument();
    expect(panel).toHaveTextContent("Claude Code, Ada's laptop reported this request; it went straight to the provider");
    expect(within(panel).getByText("As the source reported it; Kaeso has no price for the model")).toBeInTheDocument();
    expect(within(panel).getByText("Content not kept: the source keeps none, or its client sent none.")).toBeInTheDocument();
    const sent = section(panel, "Sent by");
    expect(within(sent).getByRole("link", { name: "Claude Code, Ada's laptop" })).toHaveAttribute(
      "href",
      expect.stringContaining("/sources?source=src_claude"),
    );
    await user.click(within(sent).getByRole("button", { name: "Show only requests this source reported" }));
    await waitFor(() => expect(router.state.location.search).toMatchObject({ source_id: "src_claude" }));
  });

  it("says the provider reported the cost of a video job the catalogue couldn't price", async () => {
    signedIn();
    projectData();
    const video = { endpoint: "/v1/videos", cost: "0.5", cost_basis: "source" as const };
    logsData({ rows: [logRow(video)], entries: [logEntry(video)] });
    await renderApp(projectPath("logs?log=req_0001"));
    const panel = await sheet();
    expect(await within(panel).findByText("As the provider reported it; Kaeso has no price that matches")).toBeInTheDocument();
    expect(within(panel).queryByText(/As the source reported it/)).not.toBeInTheDocument();
  });

  it("shows a dash for the time of an observed request its source didn't time, and the effort it asked for", async () => {
    signedIn();
    projectData({ sources: [externalSource()] });
    const observed = {
      source: "observed" as const,
      source_id: "src_claude",
      key_id: null,
      duration_ms: null,
      ttfb_ms: null,
      request_upload_us: null,
      overhead_us: null,
      reasoning_effort: "high",
    };
    logsData({ rows: [logRow(observed)], entries: [logEntry(observed)] });
    await renderApp(projectPath("logs?log=req_0001"));
    const panel = await sheet();
    const summary = await within(panel).findByRole("group", { name: "Summary" });
    expect(summary).toHaveTextContent(/Duration—/);
    expect(summary).not.toHaveTextContent("0 ms");
    noSection(panel, "Timing");
    expect(section(panel, "Route")).toHaveTextContent("Reasoning efforthigh");
  });

  it("leaves the effort out of a request that asked for none", async () => {
    signedIn();
    projectData();
    logsData({ rows: [logRow()], entries: [logEntry({ reasoning_effort: null })] });
    await renderApp(projectPath("logs?log=req_0001"));
    expect(section(await sheet(), "Route")).not.toHaveTextContent("Reasoning effort");
  });

  it("names a source the person can't see as a source", async () => {
    signedIn({ projectRights: without("sources.view") });
    projectData();
    const observed = { source: "observed" as const, source_id: "src_claude", key_id: null };
    logsData({ rows: [logRow(observed)], entries: [logEntry(observed)] });
    await renderApp(projectPath("logs?log=req_0001"));
    const panel = await sheet();
    expect(await within(panel).findByText("Observed, not routed")).toBeInTheDocument();
    expect(panel).toHaveTextContent("A source reported this request");
    expect(within(section(panel, "Sent by")).queryByRole("link", { name: "A source" })).not.toBeInTheDocument();
  });

  it("names a source it doesn't know as a source", async () => {
    signedIn();
    const observed = { source: "observed" as const, source_id: null, key_id: null };
    logsData({ rows: [logRow(observed)], entries: [logEntry(observed)] });
    await renderApp(projectPath("logs?log=req_0001"));
    const panel = await sheet();
    expect(await within(panel).findByText("Observed, not routed")).toBeInTheDocument();
    expect(panel).toHaveTextContent("A source reported this request");
    expect(section(panel, "Sent by")).toHaveTextContent("Reported byA source");
    expect(section(panel, "Sent by")).not.toHaveTextContent("Playground");
  });

  it("calls a request without a key from the Playground only when it came from there", async () => {
    signedIn();
    projectData();
    logsData({ rows: [logRow({ key_id: null })], entries: [logEntry({ key_id: null })] });
    await renderApp(projectPath("logs?log=req_0001"));
    const sentBy = section(await sheet(), "Sent by");
    expect(sentBy).toHaveTextContent("Key—");
    expect(sentBy).not.toHaveTextContent("Playground");
  });

  it("says a request that cost nothing wasn't billed", async () => {
    signedIn();
    logsData({ rows: [logRow()], entries: [logEntry({ status: 404, error_kind: "not_found", cost: "0", cost_basis: "none" })] });
    await renderApp(projectPath("logs?log=req_0001"));
    expect(await within(await sheet()).findByText("Not billed")).toBeInTheDocument();
  });

  it("shows the characters of speech and the length of transcribed audio", async () => {
    signedIn();
    projectData();
    logsData({
      rows: [logRow()],
      entries: [logEntry({ endpoint: "audio/speech", media: { unit: "character", input: 42, output: 0, detail: "mp3" } })],
    });
    await renderApp(projectPath("logs?log=req_0001"));
    expect(section(await sheet(), "Route")).toHaveTextContent("Speech42 charactersmp3");
  });

  it("shows how long the transcribed audio was", async () => {
    signedIn();
    projectData();
    logsData({
      rows: [logRow()],
      entries: [logEntry({ endpoint: "audio/transcriptions", media: { unit: "millisecond", input: 3320, output: 0, detail: "verbose_json" } })],
    });
    await renderApp(projectPath("logs?log=req_0001"));
    expect(section(await sheet(), "Route")).toHaveTextContent("Audio");
    expect(section(await sheet(), "Route")).toHaveTextContent("of audio sent");
  });

  it("shows the length of speech and sound a provider made", async () => {
    signedIn();
    projectData();
    logsData({
      rows: [logRow()],
      entries: [logEntry({ endpoint: "audio/speech", media: { unit: "character", input: 42, output: 2500, detail: "mp3" } })],
    });
    await renderApp(projectPath("logs?log=req_0001"));
    expect(section(await sheet(), "Route")).toHaveTextContent(/Speech42 characters · .+ made/);
  });

  it("shows the length of a made sound without characters", async () => {
    signedIn();
    projectData();
    logsData({
      rows: [logRow()],
      entries: [logEntry({ endpoint: "sound-generation", media: { unit: "millisecond", input: 0, output: 5000, detail: "mp3" } })],
    });
    await renderApp(projectPath("logs?log=req_0001"));
    expect(section(await sheet(), "Route")).toHaveTextContent(/Audio.+ mademp3/);
    expect(section(await sheet(), "Route")).not.toHaveTextContent("of audio sent");
  });

  it("shows the videos a job made, their length and resolution", async () => {
    signedIn();
    projectData();
    logsData({
      rows: [logRow()],
      entries: [logEntry({ endpoint: "videos/completed", media: { unit: "video", input: 1, output: 8000, detail: "1280x720 720p" } })],
    });
    await renderApp(projectPath("logs?log=req_0001"));
    expect(section(await sheet(), "Route")).toHaveTextContent(/Video1 video · .+1280x720 720p/);
  });

  it("shows the videos a request asked for before they were made", async () => {
    signedIn();
    projectData();
    logsData({
      rows: [logRow()],
      entries: [logEntry({ endpoint: "videos", media: { unit: "video", input: 2, output: 0, detail: "" } })],
    });
    await renderApp(projectPath("logs?log=req_0001"));
    expect(section(await sheet(), "Route")).toHaveTextContent("Video2 videos");
  });

  it("names the alias and the steps its route tried before the model that answered", async () => {
    signedIn();
    projectData();
    logsData({
      rows: [logRow()],
      entries: [
        logEntry({
          requested_model: "sturdy",
          alias: "sturdy",
          fallbacks: [
            {
              catalogue_model_id: "cm_sonnet",
              path: "route",
              model: "anthropic/claude-sonnet-4-5",
              status: 529,
              error_kind: "overloaded",
              error_message: "Overloaded",
              duration_ms: 1200,
              skipped: false,
              retried: false,
            },
          ],
          route_choices: [
            {
              path: "route",
              by: "latency",
              branch: 1,
              explored: false,
              branches: [
                { model: "anthropic/claude-sonnet-4-5", value: 812, samples: 37 },
                { model: "openai/gpt-5", value: 304, samples: 52 },
              ],
            },
            { path: "route.fallback", by: "cost", branch: 0, explored: true, branches: [{ model: null, value: null, samples: null }] },
          ],
        }),
      ],
    });
    await renderApp(projectPath("logs?log=req_0001"));
    const route = section(await sheet(), "Route");
    expect(route).toHaveTextContent("Aliassturdy");
    expect(route).toHaveTextContent("Lowest latency: branch 2");
    expect(route).toHaveTextContent("Branch 1, anthropic/claude-sonnet-4-5: 812 ms over 37 requests");
    expect(route).toHaveTextContent("Branch 2, openai/gpt-5: 304 ms over 52 requests");
    expect(route).toHaveTextContent("Lowest cost: branch 1, tried to be measured");
    expect(route).toHaveTextContent("Branch 1, —: No number yet");
    expect(route).toHaveTextContent("Tried first529Overloadedanthropic/claude-sonnet-4-5Failed after 1.2 s");
  });

  it("names the label each classify step gave, and opens the decision request", async () => {
    signedIn();
    projectData();
    logsData({
      rows: [logRow(), logRow({ id: "req_0002", source: "route", routed_for: "req_0001" })],
      entries: [
        logEntry({
          requested_model: "smart",
          alias: "smart",
          route_labels: [
            {
              path: "route",
              model: "openai/gpt-6-luna",
              label: "complex",
              probability: 91.25,
              cached: false,
              duration_ms: 212,
              request_id: "req_0002",
            },
            { path: "route.branches.1.step", model: "openai/gpt-6-luna", label: "else", unclassified: "timeout", cached: false, duration_ms: 1500 },
            { path: "route.else", model: "openai/gpt-6-luna", label: "short", cached: true, duration_ms: 0 },
          ],
        }),
      ],
    });
    const { user, router } = await renderApp(projectPath("logs?log=req_0001"));
    const route = section(await sheet(), "Route");
    expect(route).toHaveTextContent("Route labelcomplexopenai/gpt-6-luna, 91.3% sure, in 212 ms");
    expect(route).toHaveTextContent("Route labelElseNo label in time");
    expect(route).toHaveTextContent("Route labelshortopenai/gpt-6-luna, as an earlier request with the same text");
    await user.click(within(route).getByRole("link", { name: "Open the decision request" }));
    await waitFor(() => expect(router.state.location.search).toMatchObject({ log: "req_0002" }));
  });

  it("filters by a route's label from the inspector", async () => {
    signedIn();
    projectData();
    logsData({
      rows: [logRow()],
      entries: [logEntry({ alias: "smart", route_labels: [{ path: "route", model: null, label: "simple", cached: false, duration_ms: 90 }] })],
    });
    const { user, router } = await renderApp(projectPath("logs?log=req_0001"));
    const route = section(await sheet(), "Route");
    expect(route).toHaveTextContent("A removed decision model, in 90 ms");
    await user.click(within(route).getByRole("button", { name: "Show only requests with this label" }));
    await waitFor(() => expect(router.state.location.search).toMatchObject({ route_label: "simple" }));
  });

  it("names the groups of the person who sent a request and filters by one", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/groups", {
      data: [
        {
          id: "grp_platform",
          name: "Platform",
          external_id: null,
          source: "manual",
          members: 3,
          synced_at: null,
          created_at: "2026-10-01T10:00:00Z",
          updated_at: "2026-10-01T10:00:00Z",
        },
      ],
      has_more: false,
      next_cursor: null,
    });
    logsData({ rows: [logRow()], entries: [logEntry({ groups: ["grp_platform", "grp_gone"] })] });
    const { user, router } = await renderApp(projectPath("logs?log=req_0001"));
    const sent = section(await sheet(), "Sent by");
    expect(await within(sent).findByText("Platform")).toBeInTheDocument();
    expect(within(sent).getByText("grp_gone")).toBeInTheDocument();
    await user.click(within(sent).getAllByRole("button", { name: "Show only requests from this group" })[0] as HTMLElement);
    await waitFor(() => expect(router.state.location.search).toMatchObject({ group: "grp_platform" }));
  });

  it("links a decision request to the request it labelled", async () => {
    signedIn();
    projectData();
    logsData({
      rows: [logRow({ source: "route" })],
      entries: [logEntry({ source: "route", routed_for: "req_0009", key_id: null })],
    });
    const { user, router } = await renderApp(projectPath("logs?log=req_0001"));
    const link = await within(await sheet()).findByRole("link", { name: "A route labelling another request" });
    await user.click(link);
    await waitFor(() => expect(router.state.location.search).toMatchObject({ log: "req_0009" }));
  });

  it("names a decision request's source without a link when the request it labelled isn't known", async () => {
    signedIn();
    projectData();
    logsData({ rows: [logRow({ source: "route" })], entries: [logEntry({ source: "route", routed_for: null, key_id: null })] });
    await renderApp(projectPath("logs?log=req_0001"));
    expect(section(await sheet(), "Sent by")).toHaveTextContent("SourceRoute");
    expect(screen.queryByRole("link", { name: "A route labelling another request" })).not.toBeInTheDocument();
  });

  it("says which tries the step made again after a short-lived failure", async () => {
    signedIn();
    projectData();
    logsData({
      rows: [logRow()],
      entries: [
        logEntry({
          fallbacks: [
            {
              catalogue_model_id: "cm_sonnet",
              path: "",
              model: "anthropic/claude-sonnet-4-5",
              status: 502,
              error_kind: "provider_error",
              error_message: "The connection to the provider failed before the response was complete.",
              duration_ms: 300,
              skipped: false,
              retried: true,
            },
          ],
        }),
      ],
    });
    await renderApp(projectPath("logs?log=req_0001"));
    expect(section(await sheet(), "Route")).toHaveTextContent("Tried first502Bad gatewayanthropic/claude-sonnet-4-5Failed after 300 ms; tried again");
  });

  it("says which steps the route skipped because they failed moments ago", async () => {
    signedIn();
    projectData();
    logsData({
      rows: [logRow()],
      entries: [
        logEntry({
          requested_model: "save",
          alias: "save",
          fallbacks: [
            {
              catalogue_model_id: "cm_fable",
              path: "route",
              model: "anthropic/claude-fable-5-1",
              status: 402,
              error_kind: "billing",
              error_message: "Your credit balance is too low to access the Anthropic API.",
              duration_ms: 0,
              skipped: true,
              retried: false,
            },
          ],
        }),
      ],
    });
    await renderApp(projectPath("logs?log=req_0001"));
    const route = section(await sheet(), "Route");
    expect(route).toHaveTextContent("Tried first402Payment requiredanthropic/claude-fable-5-1Skipped; it failed moments ago");
    expect(route).not.toHaveTextContent("Failed after");
  });

  it("leaves the alias out for a request that named a model", async () => {
    signedIn();
    projectData();
    logsData({ rows: [logRow()], entries: [logEntry()] });
    await renderApp(projectPath("logs?log=req_0001"));
    const route = section(await sheet(), "Route");
    expect(route).not.toHaveTextContent("Alias");
    expect(route).not.toHaveTextContent("Tried first");
  });

  it("leaves the response cache out when the project had it off", async () => {
    signedIn();
    projectData();
    logsData({ rows: [logRow()], entries: [logEntry({ response_cache: null })] });
    await renderApp(projectPath("logs?log=req_0001"));
    expect(section(await sheet(), "Usage")).not.toHaveTextContent("Response cache");
  });

  it("leaves the breakpoint mark out for a provider that caches by itself", async () => {
    signedIn();
    projectData();
    const usage = { input_tokens: 20, output_tokens: 40, cache_read_tokens: 60, cache_write_tokens: 20, reasoning_tokens: 0, estimated: false };
    logsData({ rows: [logRow()], entries: [logEntry({ usage })] });
    await renderApp(projectPath("logs?log=req_0001"));

    const usageSection = section(await sheet(), "Usage");
    expect(usageSection).toHaveTextContent("Read from the cache60%");
    expect(usageSection).not.toHaveTextContent("breakpoint");
  });

  it("opens the model, alias, sender and key it names, and narrows the list to each without closing", async () => {
    signedIn();
    projectData({
      keys: [apiKey()],
      members: [me()],
      models: [catalogueModel({ id: "cm_mini", provider: "openai", model_id: "gpt-5.4-mini" })],
      aliases: [alias({ id: "al_fast", name: "fast" })],
    });
    logsData({ rows: [logRow()], entries: [logEntry({ alias: "fast", status: 429, error_kind: "rate_limited" })] });
    const { user, router } = await renderApp(projectPath("logs?log=req_0001"));

    const dialog = await sheet();
    const base = `/orgs/${ORG}/projects/${PROJECT}`;
    await waitFor(() =>
      expect(
        within(dialog)
          .getAllByRole("link")
          .map((a) => a.getAttribute("href")),
      ).toEqual([`${base}/models?model=cm_mini`, `${base}/models/aliases/al_fast`, `${base}/members?member=${USER}`, `${base}/keys?key=key_web`]),
    );
    for (const label of [
      "Show only requests with this status",
      "Show only requests to this model",
      "Show only requests to this alias",
      "Show only requests from this sender",
      "Show only requests with this key",
    ]) {
      await user.click(within(dialog).getByRole("button", { name: label }));
    }
    await waitFor(() =>
      expect(router.state.location.search).toEqual({
        log: "req_0001",
        status: 429,
        model: "gpt-5.4-mini",
        provider: "openai",
        alias: "fast",
        member: `user:${USER}`,
        key: "key_web",
      }),
    );
    expect(await sheet()).toBeInTheDocument();

    await user.click(within(dialog).getByRole("link", { name: /checkout-web/ }));
    await waitFor(() => expect(router.state.location.pathname).toBe(`${base}/keys`));
    expect(router.state.location.search).toEqual({ key: "key_web" });
  });

  it("names the prompt a request was filled in from, opens it and narrows the list to its version", async () => {
    signedIn();
    projectData();
    const prompt = { id: "prompt_support", name: "support-reply", version: 3 };
    logsData({
      rows: [logRow({ prompt }), logRow({ id: "req_0002", prompt: { ...prompt, version: 2 } }), logRow({ id: "req_0003" })],
      entries: [logEntry({ prompt })],
    });
    const { user, router } = await renderApp(projectPath("logs?log=req_0001"));
    const route = section(await sheet(), "Route");
    expect(route).toHaveTextContent("Promptsupport-reply v3");
    expect(within(route).getByRole("link", { name: "support-reply v3" })).toHaveAttribute(
      "href",
      `/orgs/${ORG}/projects/${PROJECT}/prompts?prompt=prompt_support`,
    );
    await user.click(within(route).getByRole("button", { name: "Show only requests with this prompt version" }));
    await waitFor(() => expect(router.state.location.search).toEqual({ log: "req_0001", prompt: "prompt_support", prompt_version: 3 }));
    const toolbar = screen.getByRole("toolbar", { name: "Filter requests" });
    expect(await within(toolbar).findByRole("group", { name: "Filter: Prompt" })).toHaveTextContent("support-reply");
    expect(within(toolbar).getByRole("group", { name: "Filter: Prompt version" })).toHaveTextContent("v3");
  });

  it("shows a prompt it can't open as text", async () => {
    signedIn({ projectRights: without("prompts.view") });
    projectData();
    logsData({ rows: [logRow()], entries: [logEntry({ prompt: { id: "prompt_support", name: "support-reply", version: 1 } })] });
    await renderApp(projectPath("logs?log=req_0001"));
    const route = section(await sheet(), "Route");
    expect(route).toHaveTextContent("Promptsupport-reply v1");
    expect(within(route).queryByRole("link", { name: "support-reply v1" })).not.toBeInTheDocument();
  });

  it("names the client app the user agent names, with its version, and narrows the list to it", async () => {
    signedIn();
    projectData();
    logsData({
      rows: [logRow(), logRow({ id: "req_0002" }), logRow({ id: "req_0003" })],
      entries: [
        logEntry({ client: "codex", client_name: "Codex", client_version: "0.59.0" }),
        logEntry({ id: "req_0002", client: "other", client_name: null, client_version: null }),
        logEntry({ id: "req_0003", client: "other", client_name: "Studio Desktop", client_version: "2.1" }),
      ],
    });
    const { user, router } = await renderApp(projectPath("logs?log=req_0001"));
    expect(section(await sheet(), "Sent by")).toHaveTextContent("ClientCodex 0.59.0");
    await router.navigate({ to: projectPath("logs"), search: { log: "req_0002" } } as never);
    await waitFor(async () => expect(section(await sheet(), "Sent by")).toHaveTextContent("ClientOther client"));
    await router.navigate({ to: projectPath("logs"), search: { log: "req_0003" } } as never);
    await waitFor(async () => expect(section(await sheet(), "Sent by")).toHaveTextContent("ClientStudio Desktop 2.1"));
    await user.click(within(await sheet()).getByRole("button", { name: "Show only requests from Other client" }));
    await waitFor(() => expect(router.state.location.search).toEqual({ log: "req_0003", client: "other" }));
  });

  it("names the repository and branch a coding tool worked in, and narrows the list to them", async () => {
    signedIn();
    projectData();
    logsData({ rows: [logRow()], entries: [logEntry({ repository: "git.example.com/acme/shop", branch: "feat/totals" })] });
    const { user, router } = await renderApp(projectPath("logs?log=req_0001"));
    const dialog = await sheet();
    expect(section(dialog, "Sent by")).toHaveTextContent("Repositorygit.example.com/acme/shop");
    expect(section(dialog, "Sent by")).toHaveTextContent("Branchfeat/totals");
    await user.click(within(dialog).getByRole("button", { name: "Show only requests from this branch" }));
    await waitFor(() => expect(router.state.location.search).toEqual({ log: "req_0001", branch: "feat/totals" }));
  });

  it("shows the request's tags, and narrows the list to the requests with one", async () => {
    signedIn();
    projectData();
    logsData({ rows: [logRow()], entries: [logEntry({ tags: ["checkout", "eval-42"] })] });
    const { user, router } = await renderApp(projectPath("logs?log=req_0001"));
    const dialog = await sheet();
    expect(section(dialog, "Sent by")).toHaveTextContent("Tagscheckouteval-42");
    await user.click(within(dialog).getByRole("button", { name: "Show only requests tagged eval-42" }));
    await waitFor(() => expect(router.state.location.search).toEqual({ log: "req_0001", tag: "eval-42" }));
  });

  it("lists the guardrails that checked the request, with their verdicts", async () => {
    signedIn();
    projectData();
    logsData({
      rows: [logRow()],
      entries: [
        logEntry({
          guardrails: [
            {
              guardrail: "grd_pii",
              name: "PII check",
              phase: "request",
              action: "replace",
              category: "pii",
              failure: null,
              status: null,
              duration_ms: 18,
              found: {},
            },
            {
              guardrail: "grd_out",
              name: "Output check",
              phase: "reply",
              action: "allow",
              category: null,
              failure: "status",
              status: 502,
              duration_ms: 1200,
              found: {},
            },
            {
              guardrail: "grd_slow",
              name: "Slow check",
              phase: "request",
              action: "block",
              category: null,
              failure: "timeout",
              status: null,
              duration_ms: 2000,
              found: { api_key: 1, order_id: 2 },
            },
          ],
        }),
      ],
    });
    await renderApp(projectPath("logs?log=req_0001"));
    const guardrails = section(await sheet(), "Guardrails");
    expect(guardrails).toHaveTextContent("PII checkRequest: Rewritten in 18 msCategory pii");
    expect(guardrails).toHaveTextContent("Output checkReply: Allowed in 1.2 sAnswered with an error (502)");
    expect(guardrails).toHaveTextContent("Slow checkRequest: Blocked in 2.0 sFound 1 API key, 2 matches of order_idNo answer in time");
  });

  it("names what it can't open as plain text, and opens a service account's sheet", async () => {
    signedIn({ projectRights: without("models.view", "keys.all.view") });
    projectData({ keys: [apiKey()], accounts: [serviceAccount()], aliases: [alias({ id: "al_fast", name: "fast" })] });
    logsData({ rows: [logRow()], entries: [logEntry({ alias: "gone", principal_kind: "service_account", principal_id: "sa_deploy" })] });
    await renderApp(projectPath("logs?log=req_0001"));

    const dialog = await sheet();
    await waitFor(() =>
      expect(
        within(dialog)
          .getAllByRole("link")
          .map((a) => a.getAttribute("href")),
      ).toEqual([`/orgs/${ORG}/projects/${PROJECT}/service-accounts?account=sa_deploy`]),
    );
    expect(section(dialog, "Route")).toHaveTextContent("gone");
    expect(section(dialog, "Sent by")).toHaveTextContent("key_web");
  });

  it("names the model line a request reached its model through", async () => {
    signedIn();
    projectData();
    logsData({ rows: [logRow()], entries: [logEntry({ line: "gpt-latest", model: "gpt-5.5" })] });
    await renderApp(projectPath("logs?log=req_0001"));
    const dialog = await sheet();
    expect(await within(dialog).findByText("Model line")).toBeInTheDocument();
    expect(within(dialog).getByText("gpt-latest")).toBeInTheDocument();
  });

  it("shows dashes for a request that never reached a model, and the stream's first byte", async () => {
    signedIn();
    projectData();
    logsData({
      rows: [logRow()],
      entries: [
        logEntry({
          status: 404,
          model: "",
          provider: "",
          requested_model: "",
          error_kind: "model_not_found",
          error_message: null,
          upstream_request_id: "",
          user_agent: "",
          stream: true,
          stream_progress: { events: 1, bytes: 300, first_byte_ms: 320, keepalives: 0 },
          ttfb_ms: null,
          overhead_us: null,
          request_upload_us: null,
        }),
      ],
    });
    await renderApp(projectPath("logs?log=req_0001"));

    const dialog = await sheet();
    expect(dialog).toHaveAccessibleName(/\/v1\/chat\/completions$/);
    const route = section(dialog, "Route");
    expect(route).toHaveTextContent("Model—Provider—Upstream request—");
    const sentBy = section(dialog, "Sent by");
    expect(sentBy).toHaveTextContent("User agent—");
    // No copy button for an empty user agent; only the filters.
    expect(
      within(sentBy)
        .queryAllByRole("button")
        .map((b) => b.getAttribute("aria-label")),
    ).toEqual(["Show only requests from this sender", "Show only requests with this key"]);
    expect(within(route).queryAllByRole("button")).toHaveLength(0);
    expect(section(dialog, "Stream")).toHaveTextContent("320 ms");
    noSection(dialog, "Timing");
  });

  it("tells a stream the app stopped reading apart from a disconnect", async () => {
    signedIn();
    projectData();
    logsData({
      rows: [logRow()],
      entries: [
        logEntry({
          status: 499,
          stream: true,
          error_kind: "client_stalled",
          error_message: "The app stopped reading the stream for too long; Kaeso ended it.",
          stream_progress: { events: 40, bytes: 9000, first_byte_ms: 300, keepalives: 0, processing_us: 2000 },
        }),
      ],
    });
    await renderApp(projectPath("logs?log=req_0001"));

    const outcome = section(await sheet(), "Outcome");
    expect(outcome).toHaveTextContent("Client stalled");
    expect(outcome).toHaveTextContent("The app stopped reading the stream for too long; Kaeso ended it.");
  });

  it("says when a request is gone and goes back to the list", async () => {
    signedIn();
    projectData();
    logsData({ rows: [logRow()] });
    const { user, router } = await renderApp(projectPath("logs?log=req_gone"));

    const dialog = await screen.findByRole("dialog", { name: "Request" });
    expect(await within(dialog).findByText("This request doesn't exist or was removed.")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Back to requests" }));
    await waitFor(() => expect(router.state.location.search).toEqual({}));
  });

  it("says when a request couldn't load", async () => {
    signedIn();
    projectData();
    logsData({ rows: [logRow()] });
    on("GET", "orgs/:org/projects/:project/logs/:log", apiError(403, "permission_denied", "You can't open this request."));
    await renderApp(projectPath("logs?log=req_0001"));

    const dialog = await sheet();
    expect(await within(dialog).findByText("Couldn't load this request.")).toBeInTheDocument();
  });

  it("waits in the route for a request its address opens, and not for one opened from the list", async () => {
    logsData({ rows: [logRow()], entries: [logEntry()] });
    const queryClient = new QueryClient();
    const loader = LogsRoute.options.loader as unknown as (ctx: unknown) => Promise<void>;
    const ctx = (search: Record<string, unknown>) => ({ context: { queryClient }, params: { org: ORG, project: PROJECT }, deps: {}, location: { search } });
    await loader(ctx({}));
    expect(queryClient.getQueryData(logEntryQuery(ORG, PROJECT, "req_0001").queryKey)).toBeUndefined();
    await loader(ctx({ log: "req_0001" }));
    expect(queryClient.getQueryData(logEntryQuery(ORG, PROJECT, "req_0001").queryKey)).toMatchObject({ id: "req_0001" });
    // A filter changed with the request open runs the loader again; the request it already has doesn't hold it.
    await loader(ctx({ log: "req_0001" }));
    expect(requests("GET", "orgs/:org/projects/:project/logs/:log").filter((r) => r.path.endsWith("/req_0001"))).toHaveLength(1);
  });

  it("draws the header from the list's row while a request opened from the list loads", async () => {
    signedIn();
    projectData();
    logsData({ rows: [logRow()] });
    on("GET", "orgs/:org/projects/:project/logs/:log", () => new Promise(() => {}));
    const { user } = await renderApp(projectPath("logs"));
    await user.click((await within(await screen.findByRole("grid", { name: "Requests" })).findAllByRole("gridcell"))[0] as HTMLElement);

    const dialog = await sheet();
    expect(within(dialog).getByText("/v1/chat/completions · req_0001")).toBeInTheDocument();
    expect(within(dialog).getByRole("button", { name: "Open in Playground" })).toBeDisabled();
    expect(within(dialog).queryByRole("tab", { name: "Request" })).not.toBeInTheDocument();
  });

  it("keeps Open in Playground for a request it can't open, disabled with the reason, and has a linked request in the first frame", async () => {
    signedIn();
    projectData();
    logsData({ rows: [logRow()], entries: [logEntry()] });
    await renderApp(projectPath("logs?log=req_0001"));

    // The route waited for the request its address opens, so the sheet's header is final as soon as the page is drawn.
    const dialog = screen.getByRole("dialog", { name: /^\d{3}/ });
    expect(within(dialog).getByText("/v1/chat/completions · req_0001")).toBeInTheDocument();
    await within(dialog).findByRole("tab", { name: "Request" });
    const open = within(dialog).getByRole("button", { name: "Open in Playground" });
    expect(open).toHaveAttribute("aria-disabled", "true");
    expect(open).toHaveAttribute("aria-description", "This request's content wasn't logged");
  });

  it("keeps Open in Playground disabled, with the reason, for a model this person can't use there", async () => {
    signedIn();
    projectData();
    on(
      "GET",
      "orgs/:org/projects/:project/playground/models",
      page([playgroundModel({ provider: "anthropic", model: "claude-haiku-4-5", model_id: "claude-haiku-4-5" })]),
    );
    logsData({ rows: [logRow()], entries: [logEntry({ content: logContent(chatRequest, kppReply) })] });
    await renderApp(projectPath("logs?log=req_0001"));
    const dialog = await sheet();
    await waitFor(() => expect(within(dialog).getByRole("button", { name: "Open in Playground" })).toHaveAttribute("aria-disabled", "true"));
    expect(within(dialog).getByRole("button", { name: "Open in Playground" })).toHaveAttribute(
      "aria-description",
      "You can't use this request's model in the Playground",
    );
  });

  it("keeps Add to a dataset disabled, with the reason, for a request whose content wasn't logged", async () => {
    signedIn();
    projectData();
    logsData({
      rows: [logRow({ id: "req_0001" }), logRow({ id: "req_0002", has_content: false, source: "observed", key_id: null })],
      entries: [
        logEntry({ id: "req_0001", content: logContent(null, kppReply) }),
        logEntry({ id: "req_0002", has_content: false, source: "observed", key_id: null }),
      ],
    });
    const { router } = await renderApp(projectPath("logs?log=req_0001"));
    let dialog = await sheet();
    let add = await within(dialog).findByRole("button", { name: "Add to a dataset" });
    await waitFor(() => expect(add).toHaveAttribute("aria-disabled", "true"));
    expect(add).toHaveAttribute("aria-description", "This request's content wasn't logged");
    await router.navigate({ to: ".", search: (s: Record<string, unknown>) => ({ ...s, log: "req_0002" }) });
    dialog = await sheet();
    add = await within(dialog).findByRole("button", { name: "Add to a dataset" });
    await waitFor(() => expect(add).toHaveAttribute("aria-description", "This request's content wasn't logged"));
    expect(add).toHaveAttribute("aria-disabled", "true");
  });

  it("lets someone who may not read content add a request whose content the log kept, and not one it didn't", async () => {
    signedIn({ projectRights: without("logs.content.view") });
    projectData();
    logsData({
      rows: [logRow({ id: "req_0001" }), logRow({ id: "req_0002", has_content: false })],
      entries: [logEntry({ id: "req_0001", content: null }), logEntry({ id: "req_0002", has_content: false, content: null })],
    });
    const { router } = await renderApp(projectPath("logs?log=req_0001"));
    let add = await within(await sheet()).findByRole("button", { name: "Add to a dataset" });
    await waitFor(() => expect(add).not.toHaveAttribute("aria-disabled"));
    expect(add).toBeEnabled();
    await router.navigate({ to: ".", search: (s: Record<string, unknown>) => ({ ...s, log: "req_0002" }) });
    add = await within(await sheet()).findByRole("button", { name: "Add to a dataset" });
    await waitFor(() => expect(add).toHaveAttribute("aria-disabled", "true"));
  });

  it("opens the request in the Playground with its model and settings, its last message in the composer", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/playground/models", page([playgroundModel()]));
    logsData({ rows: [logRow()], entries: [logEntry({ content: logContent(chatRequest, kppReply) })] });
    const { user, router } = await renderApp(projectPath("logs?log=req_0001"));
    await user.click(await within(await sheet()).findByRole("button", { name: "Open in Playground" }));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${PROJECT}/playground`));
    expect(router.state.location.search).toEqual({ models: "openai/gpt-5.4-mini", system: "Be brief.", temperature: 0.2, max_tokens: 300 });
    expect(await screen.findByRole("textbox", { name: "Prompt" })).toHaveValue("Where is order 7?");
  });

  it("on a phone, keeps Open in Playground as an icon with its name, so the model's name has room", async () => {
    vi.stubGlobal("matchMedia", (query: string) => ({
      matches: query === "(max-width: 639px)",
      media: query,
      addEventListener() {},
      removeEventListener() {},
    }));
    try {
      signedIn();
      projectData();
      on("GET", "orgs/:org/projects/:project/playground/models", page([playgroundModel()]));
      logsData({ rows: [logRow()], entries: [logEntry({ content: logContent(chatRequest, kppReply) })] });
      const { user, router } = await renderApp(projectPath("logs?log=req_0001"));
      const open = await within(await sheet()).findByRole("button", { name: "Open in Playground" });
      expect(open).not.toHaveTextContent("Open in Playground");
      await user.click(open);
      await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${PROJECT}/playground`));
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it("asks before replacing an unsent Playground prompt, and keeps it on Cancel", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/playground/models", page([playgroundModel()]));
    window.localStorage.setItem(`kaeso:playground-draft:${PROJECT}`, "Half a question");
    logsData({ rows: [logRow()], entries: [logEntry({ content: logContent(chatRequest, kppReply) })] });
    const { user, router } = await renderApp(projectPath("logs?log=req_0001"));
    const open = await within(await sheet()).findByRole("button", { name: "Open in Playground" });
    await user.click(open);
    const ask = await screen.findByRole("alertdialog", { name: "Replace your unsent prompt?" });
    await user.click(within(ask).getByRole("button", { name: "Cancel" }));
    expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${PROJECT}/logs`);
    expect(window.localStorage.getItem(`kaeso:playground-draft:${PROJECT}`)).toBe("Half a question");

    await user.click(open);
    await user.click(within(await screen.findByRole("alertdialog", { name: "Replace your unsent prompt?" })).getByRole("button", { name: "Replace" }));
    expect(await screen.findByRole("textbox", { name: "Prompt" })).toHaveValue("Where is order 7?");
  });

  it("says when the system prompt was too long to take along, and keeps an unsent prompt when the request had no text", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/playground/models", page([playgroundModel()]));
    window.localStorage.setItem(`kaeso:playground-draft:${PROJECT}`, "Half a question");
    const long = { model: "gpt-5.4-mini", messages: [{ role: "system", content: "x".repeat(8001) }] };
    logsData({ rows: [logRow()], entries: [logEntry({ content: logContent(long, kppReply) })] });
    const { user, router } = await renderApp(projectPath("logs?log=req_0001"));
    await user.click(await within(await sheet()).findByRole("button", { name: "Open in Playground" }));
    expect(await notifications().findByText("System prompt left out; it's over 8,000 characters")).toBeInTheDocument();
    expect(router.state.location.search).toEqual({ models: "openai/gpt-5.4-mini" });
    expect(await screen.findByRole("textbox", { name: "Prompt" })).toHaveValue("Half a question");
  });

  it("offers the Playground only to someone who may use it, for a request it can read", async () => {
    signedIn({ projectRights: without("playground.use") });
    projectData();
    logsData({ rows: [logRow()], entries: [logEntry({ content: logContent(chatRequest, kppReply) })] });
    await renderApp(projectPath("logs?log=req_0001"));
    const dialog = await sheet();
    await within(dialog).findByRole("tab", { name: "Request" });
    expect(within(dialog).queryByRole("button", { name: "Open in Playground" })).not.toBeInTheDocument();
  });

  it("draws the request as a conversation with its tools and parameters", async () => {
    signedIn();
    projectData();
    logsData({ rows: [logRow()], entries: [logEntry({ content: logContent(chatRequest, kppReply) })] });
    const { user } = await renderApp(projectPath("logs?log=req_0001"));

    const panel = await openTab(user, "Request");
    expect(panel).toHaveTextContent("The app's body as sent, in OpenAI Chat Completions.");
    expect(await within(panel).findByRole("region", { name: "System" })).toHaveTextContent("Be brief.");
    expect(within(panel).getByRole("region", { name: "User" })).toHaveTextContent("Where is order 7?");
    const params = section(panel, "Parameters");
    expect(params).toHaveTextContent("Max tokens");
    expect(params).toHaveTextContent("300");
    expect(params).toHaveTextContent("Temperature");
    await user.click(within(panel).getByRole("button", { name: /Tools/ }));
    expect(await within(panel).findByText("lookup_order")).toBeInTheDocument();
    expect(within(panel).getByText("Find an order by number")).toBeInTheDocument();
    expect(within(panel).getByText("web_search")).toBeInTheDocument();

    await user.click(within(panel).getByRole("switch", { name: "Show raw" }));
    await waitFor(() => expect(within(panel).queryByRole("region", { name: "System" })).not.toBeInTheDocument());
    expect(panel).toHaveTextContent("messages");
  });

  it("copies the curl command with the model API's own address when it has one", async () => {
    signedIn({ session: whoAmI({ api_url: "https://llm.example.com" }) });
    projectData();
    logsData({ rows: [logRow()], entries: [logEntry({ endpoint: "chat/completions", content: logContent(chatRequest, kppReply) })] });
    const writeText = vi.spyOn(navigator.clipboard, "writeText");
    const { user } = await renderApp(projectPath("logs?log=req_0001"));
    const panel = await openTab(user, "Request");
    await user.click(within(panel).getByRole("button", { name: "Copy as curl" }));
    await waitFor(() => expect(writeText).toHaveBeenCalledTimes(1));
    expect(writeText.mock.calls[0]?.[0]).toMatch(/^curl 'https:\/\/llm\.example\.com\/v1\/chat\/completions'/);
  });

  it("copies a request it can send again as a curl command, and offers none for an upload", async () => {
    signedIn();
    projectData();
    logsData({
      rows: [logRow(), logRow({ id: "req_0002", endpoint: "audio/transcriptions" }), logRow({ id: "req_0003", endpoint: "rerank" })],
      entries: [
        // The endpoint as the gateway logs it.
        logEntry({ endpoint: "chat/completions", content: logContent(chatRequest, kppReply) }),
        logEntry({ id: "req_0002", endpoint: "audio/transcriptions", content: logContent({ model: "whisper-1" }, kppReply) }),
        logEntry({
          id: "req_0003",
          endpoint: "rerank",
          ingress_dialect: "cohere_rerank",
          content: logContent({ model: "rerank-v3.5", query: "q", documents: ["a"] }, kppReply),
        }),
      ],
    });
    const writeText = vi.spyOn(navigator.clipboard, "writeText");
    const { user, router } = await renderApp(projectPath("logs?log=req_0001"));
    let panel = await openTab(user, "Request");
    await user.click(within(panel).getByRole("button", { name: "Copy as curl" }));
    await waitFor(() => expect(writeText).toHaveBeenCalledTimes(1));
    const command = writeText.mock.calls[0]?.[0] ?? "";
    expect(command).toMatch(new RegExp(`^curl '${window.location.origin}/v1/chat/completions'`));
    expect(command).toContain('-H "Authorization: Bearer $KAESO_API_KEY"');
    expect(command).toContain("Where is order 7?");

    await router.navigate({ to: router.state.location.pathname, search: { log: "req_0002" } });
    panel = await openTab(user, "Request");
    expect(within(panel).queryByRole("button", { name: "Copy as curl" })).not.toBeInTheDocument();

    await router.navigate({ to: router.state.location.pathname, search: { log: "req_0003" } });
    panel = await openTab(user, "Request");
    expect(await within(panel).findByRole("button", { name: "Copy as curl" })).toBeInTheDocument();
    expect(within(panel).queryByRole("switch", { name: "Show raw" })).not.toBeInTheDocument();
  });

  it("shows a body it can't map as JSON", async () => {
    signedIn();
    projectData();
    logsData({
      rows: [logRow()],
      entries: [logEntry({ ingress_dialect: "custom", egress_dialect: "custom", content: logContent({ prompt: "Hello there" }, { text: "Hi" }) })],
    });
    const { user } = await renderApp(projectPath("logs?log=req_0001"));

    const request = await openTab(user, "Request");
    expect(request).toHaveTextContent("prompt");
    expect(within(request).queryByRole("switch", { name: "Show raw" })).not.toBeInTheDocument();
    const reply = await openTab(user, "Reply");
    expect(reply).toHaveTextContent("The reply in Kaeso's own format, which also keeps what the app's format can't show.");
    expect(within(reply).queryByRole("switch", { name: "Show raw" })).not.toBeInTheDocument();
  });

  it("counts embedded inputs and explains that vectors aren't kept", async () => {
    signedIn();
    projectData();
    logsData({
      rows: [logRow()],
      entries: [
        logEntry({
          endpoint: "/v1/embeddings",
          ingress_dialect: "openai_embeddings",
          egress_dialect: "openai_embeddings",
          usage: { input_tokens: 8, output_tokens: 0, cache_read_tokens: 0, cache_write_tokens: 0, reasoning_tokens: 0, estimated: false },
          content: logContent({ model: "text-embedding-3-small", input: ["one", "two"] }, null),
        }),
      ],
    });
    const { user } = await renderApp(projectPath("logs?log=req_0001"));

    const usage = section(await sheet(), "Usage");
    expect(within(usage).getByText("Input")).toBeInTheDocument();
    expect(within(usage).queryByText("Cache read")).toBeNull();
    expect(within(usage).queryByText("Reasoning")).toBeNull();

    const request = await openTab(user, "Request");
    expect(request).toHaveTextContent("2 inputs embedded.");
    const reply = await openTab(user, "Reply");
    expect(reply).toHaveTextContent("Vectors aren't kept");
  });

  it("shows a decision's questions and each answer with its probabilities", async () => {
    signedIn();
    projectData();
    const asked = {
      model: "jev-latest",
      state: "I was charged twice; refund me.",
      questions: {
        refund: { type: "noul", instructions: "Does the customer ask for a refund?" },
        team: { type: "choice", instructions: "Which team?", criteria: { billing: "Payments.", support: "Everything else." } },
      },
    };
    const decided = {
      format: 2,
      decide: {
        model: "gpt-6-luna",
        answers: [{ value: { predicate: { probability: 0.82 } } }, { value: { choice: { option: 1, probabilities: [0.1, 0.9] } }, confidence: 0.8 }],
        usage: { input_tokens: 120, output_tokens: 0, cache_read_tokens: 0, cache_write_tokens: 0 },
      },
    };
    logsData({
      rows: [logRow()],
      entries: [
        logEntry({
          endpoint: "systemone",
          ingress_dialect: "system_one",
          egress_dialect: "openai_decisions",
          usage: { input_tokens: 120, output_tokens: 0, cache_read_tokens: 0, cache_write_tokens: 0, reasoning_tokens: 0, estimated: false },
          content: logContent(asked, decided),
        }),
      ],
    });
    const { user } = await renderApp(projectPath("logs?log=req_0001"));

    const request = await openTab(user, "Request");
    expect(await within(request).findByText("I was charged twice; refund me.")).toBeInTheDocument();
    const asks = await within(request).findByRole("list", { name: "Questions" });
    const [refund, team] = within(asks).getAllByRole("listitem") as [HTMLElement, HTMLElement];
    expect(refund).toHaveAccessibleName("refund");
    expect(within(refund).getByText("Yes/no")).toBeInTheDocument();
    expect(within(refund).getByText("Does the customer ask for a refund?")).toBeInTheDocument();
    expect(team).toHaveAccessibleName("team");
    expect(
      within(team)
        .getAllByRole("term")
        .map((t) => t.textContent),
    ).toEqual(["billing", "support"]);
    expect(within(team).getByText("Payments.")).toBeInTheDocument();
    expect(within(team).getByText("Everything else.")).toBeInTheDocument();
    const reply = await openTab(user, "Reply");
    expect(reply).toHaveTextContent("Each answer with its probabilities, in the order the questions were asked.");
    const answers = await within(reply).findByRole("article", { name: "Answers" });
    const chosen = within(answers).getByRole("listitem", { name: "team" });
    expect(within(chosen).getByText("Which team?")).toBeInTheDocument();
    expect(within(chosen).getByRole("meter", { name: "support" })).toHaveAttribute("aria-valuetext", "90%, chosen");
    expect(within(chosen).getByText("Confidence 80%")).toBeInTheDocument();
    expect(within(answers).getByRole("meter", { name: "Yes" })).toHaveAttribute("aria-valuetext", "82%, chosen");
    await user.click(within(reply).getByRole("switch", { name: "Show raw" }));
    await waitFor(() => expect(within(reply).queryByRole("article", { name: "Answers" })).not.toBeInTheDocument());
    expect(reply).toHaveTextContent("decide");
  });

  it("names a decision's questions without a name by their place and its levels without a label by their number", async () => {
    signedIn();
    projectData();
    const asked = {
      model: "gpt-6-luna",
      input: [{ role: "user", content: [{ type: "input_text", text: "Export fails in Safari." }] }],
      questions: [
        { type: "score", levels: [{}, { label: "high" }] },
        { type: "predicate", name: "bug", instructions: "A bug?" },
      ],
    };
    logsData({ rows: [logRow()], entries: [logEntry({ ingress_dialect: "openai_decisions", content: logContent(asked, null) })] });
    const { user } = await renderApp(projectPath("logs?log=req_0001"));

    const request = await openTab(user, "Request");
    const asks = await within(request).findByRole("list", { name: "Questions" });
    const [first, bug] = within(asks).getAllByRole("listitem") as [HTMLElement, HTMLElement];
    expect(first).toHaveAccessibleName("Question 1");
    expect(within(first).getByText("No instructions")).toBeInTheDocument();
    expect(within(first).getByText("No description")).toBeInTheDocument();
    expect(within(first).getByText("high")).toBeInTheDocument();
    expect(within(bug).getByText("A bug?")).toBeInTheDocument();
    expect(request).toHaveTextContent(`"role": "user"`);
  });

  it("draws the reply with how it stopped and the blocks kept as they came", async () => {
    signedIn();
    projectData();
    logsData({ rows: [logRow()], entries: [logEntry({ stream: true, content: logContent(chatRequest, kppReply) })] });
    const { user } = await renderApp(projectPath("logs?log=req_0001"));

    const reply = await openTab(user, "Reply");
    expect(reply).toHaveTextContent("Assembled from the stream in Kaeso's own format, which also keeps what the app's format can't show.");
    expect(within(reply).getByText("End of turn")).toBeInTheDocument();
    const note = within(reply).getByText("Assembled from the stream in Kaeso's own format, which also keeps what the app's format can't show.");
    expect(note.parentElement).toHaveClass("items-baseline");
    expect(await within(reply).findByRole("region", { name: "Assistant" })).toHaveTextContent("Order 7 shipped yesterday.");
    expect(reply).toHaveTextContent("A block kept as it came:");
    await user.click(within(reply).getByRole("switch", { name: "Show raw" }));
    await waitFor(() => expect(within(reply).queryByRole("region", { name: "Assistant" })).not.toBeInTheDocument());
    expect(reply).toHaveTextContent("blocks");
  });

  it("shows a reply logged in a newer format as stored, with a note", async () => {
    signedIn();
    projectData();
    const newer = { format: 2, parts: [{ kind: "text", value: "Order 7 shipped yesterday." }], stop: "end_turn" };
    logsData({ rows: [logRow()], entries: [logEntry({ content: logContent(chatRequest, newer) })] });
    const { user } = await renderApp(projectPath("logs?log=req_0001"));

    const reply = await openTab(user, "Reply");
    expect(reply).toHaveTextContent("This reply was logged in a format this console can't read yet; it's shown as stored.");
    expect(reply).toHaveTextContent("parts");
    expect(within(reply).queryByRole("region", { name: "Assistant" })).not.toBeInTheDocument();
    expect(within(reply).queryByRole("switch", { name: "Show raw" })).not.toBeInTheDocument();
    expect(within(reply).queryByText("End of turn")).not.toBeInTheDocument();
  });

  it("marks the reply of a stream that stopped as incomplete", async () => {
    signedIn();
    projectData();
    logsData({
      rows: [logRow()],
      entries: [logEntry({ stream: true, status: 502, error_kind: "stream_interrupted", content: logContent(chatRequest, kppReply) })],
    });
    const { user } = await renderApp(projectPath("logs?log=req_0001"));

    const reply = await openTab(user, "Reply");
    expect(within(reply).getByText("Incomplete")).toBeInTheDocument();
    expect(reply).toHaveTextContent("Assembled from the stream until it stopped, in Kaeso's own format, which also keeps what the app's format can't show.");
  });

  it("explains a missing reply", async () => {
    signedIn();
    projectData();
    logsData({
      rows: [logRow()],
      entries: [
        logEntry({ id: "req_0001", status: 429, error_kind: "rate_limited", content: logContent(chatRequest, null) }),
        logEntry({ id: "req_0002", content: logContent(chatRequest, null) }),
      ],
    });
    const { user, router } = await renderApp(projectPath("logs?log=req_0001"));

    let reply = await openTab(user, "Reply");
    expect(reply).toHaveTextContent("No reply");
    expect(reply).toHaveTextContent("The request failed before a reply arrived.");

    await router.navigate({ to: "/orgs/$org/projects/$project/logs", params: { org: "org_northwind", project: "proj_checkout" }, search: { log: "req_0002" } });
    reply = await openTab(user, "Reply");
    expect(reply).toHaveTextContent("No reply was stored for this request.");
  });

  it("says when content wasn't logged", async () => {
    signedIn();
    projectData();
    logsData({ rows: [logRow()], entries: [logEntry({ has_content: false, content: null })] });
    const { user } = await renderApp(projectPath("logs?log=req_0001"));

    const request = await openTab(user, "Request");
    expect(request).toHaveTextContent("Content not logged");
    expect(request).toHaveTextContent("Logging was off when this request ran, or its content has passed the retention period.");
    expect(await openTab(user, "Reply")).toHaveTextContent("Content not logged");
  });

  it("remembers a request refused before a model was chosen by its status and endpoint", async () => {
    signedIn();
    projectData();
    logsData({ rows: [logRow()], entries: [logEntry({ status: 401, model: "", provider: "" })] });
    await renderApp(projectPath("logs?log=req_0001"));

    await sheet();
    await waitFor(() =>
      expect(JSON.parse(window.localStorage.getItem("kaeso:recent") ?? "[]")).toContainEqual(
        expect.objectContaining({ kind: "request", label: "401 /v1/chat/completions" }),
      ),
    );
  });

  it("hides the content without the right to see it", async () => {
    signedIn({ projectRights: without("logs.content.view") });
    projectData();
    logsData({ rows: [logRow()], entries: [logEntry({ content: logContent(chatRequest, kppReply) })] });
    const { user } = await renderApp(projectPath("logs?log=req_0001"));

    const request = await openTab(user, "Request");
    expect(request).toHaveTextContent("You can't see request content");
    expect(await within(request).findByText("You need View prompts and outputs; ask Lin Wei for it.")).toBeInTheDocument();
    expect(await openTab(user, "Reply")).toHaveTextContent("You can't see request content");
    const raw = await openTab(user, "Raw");
    expect(raw).toHaveTextContent("Metadata");
    expect(raw).not.toHaveTextContent("Order 7 shipped yesterday.");
  });

  it("shows the raw entry with its content", async () => {
    signedIn();
    projectData();
    logsData({ rows: [logRow()], entries: [logEntry({ content: logContent(chatRequest, kppReply) })] });
    const { user } = await renderApp(projectPath("logs?log=req_0001"));

    const raw = await openTab(user, "Raw");
    expect(raw).toHaveTextContent("The log entry as the API returns it.");
    expect(within(raw).getByRole("button", { name: "req_0001" })).toBeInTheDocument();
    expect(raw).toHaveTextContent("Metadata");
    expect(raw).toHaveTextContent("Order 7 shipped yesterday.");
    expect(raw).toHaveTextContent("Where is order 7?");
  });

  it("says an outcome once and shows the gateway's message in the person's language with its code", async () => {
    signedIn();
    projectData();
    logsData({
      rows: [logRow()],
      entries: [
        logEntry({
          status: 404,
          provider: "groq",
          model: "llama-3.1-8b-instant",
          error_kind: "not_found",
          error_message:
            "Groq does not serve the model `llama-3.1-8b-instant` to this project's provider key; check the key's access to it, or remove the model from the catalogue.",
        }),
      ],
    });
    await renderApp(projectPath("logs?log=req_0001"), { locale: "de" });

    const outcome = section(await sheet(), "Ergebnis");
    expect(outcome).toHaveTextContent("404Nicht gefunden");
    expect(within(outcome).queryByText("Fehler")).toBeNull();
    expect(within(outcome).getByText("Meldung")).toBeInTheDocument();
    expect(await within(outcome).findByText("llama-3.1-8b-instant", { selector: "code" })).toBeInTheDocument();
    expect(outcome).toHaveTextContent("Groq bietet das Modell llama-3.1-8b-instant dem Anbieter-Schlüssel dieses Projekts nicht an;");
  });

  it("names the provider whose own words a message is", async () => {
    signedIn();
    projectData();
    logsData({
      rows: [logRow()],
      entries: [logEntry({ status: 429, provider: "openrouter", error_kind: "provider_error", error_message: "Provider returned error" })],
    });
    await renderApp(projectPath("logs?log=req_0001"));
    const outcome = section(await sheet(), "Outcome");
    expect(outcome).toHaveTextContent("Provider error");
    expect(await within(outcome).findByText("Message from OpenRouter")).toBeInTheDocument();
    expect(outcome).toHaveTextContent("Provider returned error");
  });

  it("leaves out a message that only restates the status", async () => {
    signedIn();
    projectData();
    logsData({ rows: [logRow()], entries: [logEntry({ status: 529, provider: "anthropic", error_kind: "overloaded", error_message: "Overloaded" })] });
    await renderApp(projectPath("logs?log=req_0001"));
    const outcome = section(await sheet(), "Outcome");
    expect(outcome).toHaveTextContent(/^Outcome\s*Status529(Overloaded)+$/);
  });
});
