import { describe, expect, it } from "vitest";
import { decisionAnswers, decisionView, embeddingsView, isKnownReplyForm, replyView, requestView, stopLabel } from "./render";
import { isDecisionDialect } from "./decision-dialects";

const anthropicStream = {
  request: { max_tokens: 300, messages: [{ content: "Stream a short answer.", role: "user" }], model: "fast", stream: true },
  reply: {
    blocks: [{ text: { text: "Hello! It's nice to meet you. How can I help you today?" } }],
    id: "msg_01YPYNJ43PX3m1nxqjPEjfaw",
    model: "claude-opus-5-5",
    stop: "end_turn",
    usage: { cache_read_tokens: 0, cache_write_tokens: 0, input_tokens: 10, output_tokens: 18 },
  },
};
const responsesTools = {
  request: { input: "Look up the order. [mock:fixture=recorded-tools-function]", model: "gpt-6-sol" },
  reply: {
    blocks: [{ tool_call: { arguments: { location: "Boston, MA", unit: "fahrenheit" }, id: "call_wdEvTxRQoNKByBADWmlV9V9W", name: "get_current_weather" } }],
    id: "resp_1",
    model: "gpt-6-sol",
    stop: "tool_use",
    usage: { input_tokens: 10, output_tokens: 5 },
  },
};

describe("requestView", () => {
  it("maps Anthropic Messages with system, tools and parameters", () => {
    const v = requestView("anthropic_messages", {
      ...anthropicStream.request,
      system: "Be brief.",
      tools: [{ name: "lookup", description: "Find an order", input_schema: { type: "object" } }],
      messages: [
        {
          role: "user",
          content: [
            { type: "text", text: "Where is order 7?" },
            { type: "image", source: { type: "base64", media_type: "image/png", data: "iVBOR" } },
          ],
        },
        {
          role: "assistant",
          content: [
            { type: "thinking", thinking: "Look it up." },
            { type: "tool_use", id: "tu_1", name: "lookup", input: { order: 7 } },
          ],
        },
        { role: "user", content: [{ type: "tool_result", tool_use_id: "tu_1", content: "Shipped" }] },
      ],
    });
    expect(v?.messages.map((m) => m.role)).toEqual(["system", "user", "assistant", "user"]);
    expect(v?.messages[1]?.content).toContainEqual({ type: "image", src: "data:image/png;base64,iVBOR", media_type: "image/png" });
    expect(v?.messages[2]?.content).toContainEqual({ type: "tool_call", id: "tu_1", name: "lookup", arguments: { order: 7 } });
    expect(v?.tools).toEqual([{ name: "lookup", description: "Find an order", schema: { type: "object" } }]);
    expect(v?.params).toContainEqual({ label: "Max tokens", value: "300" });
    expect(v?.params).toContainEqual({ label: "Streamed", value: "true" });
  });
  it("maps OpenAI Chat tool calls with their JSON arguments, and tool results", () => {
    const v = requestView("openai_chat", {
      messages: [
        { role: "user", content: "Weather?" },
        { role: "assistant", content: null, tool_calls: [{ id: "c1", type: "function", function: { name: "weather", arguments: '{"city":"Oslo"}' } }] },
        { role: "tool", tool_call_id: "c1", content: "4°C" },
      ],
    });
    expect(v?.messages[1]?.content).toEqual([{ type: "tool_call", id: "c1", name: "weather", arguments: { city: "Oslo" } }]);
    expect(v?.messages[2]).toEqual({ role: "tool", content: [{ type: "tool_result", tool_call_id: "c1", content: "4°C" }] });
  });
  it("maps an OpenAI Responses string input", () => {
    expect(requestView("openai_responses", responsesTools.request)?.messages).toEqual([{ role: "user", content: responsesTools.request.input }]);
  });
  it("writes structured parameters as fields, not JSON", () => {
    const v = requestView("anthropic_messages", {
      messages: [{ role: "user", content: "Hi" }],
      thinking: { type: "enabled", budget_tokens: 2048 },
      output_config: { format: { type: "json_schema", schema: {} }, effort: null },
      stop_sequences: ["END", "STOP"],
      metadata: {},
    });
    expect(v?.params).toEqual(
      expect.arrayContaining([
        { label: "Thinking", value: "type: enabled, budget_tokens: 2048" },
        { label: "Output", value: "format: (type: json_schema, schema: {})" },
        { label: "Stop sequences", value: "END, STOP" },
        { label: "Metadata", value: "{}" },
      ]),
    );
  });

  it("returns null for anything it can't map, instead of guessing", () => {
    expect(requestView("anthropic_messages", { messages: [{ role: "user", content: [{ type: "server_tool_use" }] }] })).toBeNull();
    expect(requestView("openai_chat", { messages: [{ role: "robot", content: "x" }] })).toBeNull();
    expect(requestView("bedrock", {})).toBeNull();
  });
  it("counts embedding inputs", () => {
    expect(embeddingsView("openai_embeddings", { input: ["refund policy", "shipping times"] })).toEqual({ inputs: 2 });
    expect(embeddingsView("openai_embeddings", { input: "one" })).toEqual({ inputs: 1 });
    expect(embeddingsView("gemini_embeddings", { requests: [{ content: { parts: [{ text: "a" }] } }, { content: { parts: [{ text: "b" }] } }] })).toEqual({
      inputs: 2,
    });
    expect(embeddingsView("gemini_embeddings", { content: { parts: [{ text: "one" }] } })).toEqual({ inputs: 1 });
  });

  it("maps a Gemini request with its system instruction, signed tool call, function response, tools and settings", () => {
    const view = requestView("gemini", {
      systemInstruction: { parts: [{ text: "Answer briefly." }] },
      contents: [
        { role: "user", parts: [{ text: "Weather in Paris?" }, { inlineData: { mimeType: "image/png", data: "AAAA" } }] },
        {
          role: "model",
          parts: [
            { text: "Checking.", thought: true },
            { functionCall: { id: "call_1", name: "get_weather", args: { city: "Paris" } }, thoughtSignature: "c2ln" },
          ],
        },
        { role: "user", parts: [{ functionResponse: { id: "call_1", name: "get_weather", response: { output: "18 °C" } } }] },
        { role: "model", parts: [{ text: "18 °C." }, { thoughtSignature: "c2ln" }] },
      ],
      tools: [{ functionDeclarations: [{ name: "get_weather", description: "Weather now.", parametersJsonSchema: { type: "object" } }] }, { googleSearch: {} }],
      generationConfig: { maxOutputTokens: 256, thinkingConfig: { thinkingLevel: "LOW" } },
    });
    expect(view?.messages).toEqual([
      { role: "system", content: [{ type: "text", text: "Answer briefly." }] },
      {
        role: "user",
        content: [
          { type: "text", text: "Weather in Paris?" },
          { type: "image", src: "data:image/png;base64,AAAA", media_type: "image/png" },
        ],
      },
      {
        role: "assistant",
        content: [
          { type: "reasoning", text: "Checking." },
          { type: "tool_call", id: "call_1", name: "get_weather", arguments: { city: "Paris" } },
        ],
      },
      { role: "tool", content: [{ type: "tool_result", tool_call_id: "call_1", content: '{"output":"18 °C"}' }] },
      { role: "assistant", content: [{ type: "text", text: "18 °C." }] },
    ]);
    expect(view?.tools).toEqual([{ name: "get_weather", description: "Weather now.", schema: { type: "object" } }, { name: "googleSearch" }]);
    expect(view?.params).toEqual([
      { label: "Max output tokens", value: "256" },
      { label: "Thinking", value: "thinkingLevel: LOW" },
    ]);
    expect(
      requestView("gemini", {
        contents: [
          {
            parts: [
              { inlineData: { mimeType: "application/pdf", data: "JVBE" } },
              { inlineData: { data: "AAAA" } },
              { fileData: { mimeType: "image/jpeg", fileUri: "https://example.com/a.jpg" } },
              { fileData: { mimeType: "image/png" } },
              { fileData: { mimeType: "application/pdf", fileUri: "files/abc" } },
              { fileData: {} },
            ],
          },
          { role: "model", parts: [{ functionCall: { name: "now" } }] },
          { role: "user", parts: [{ functionResponse: { name: "now" } }] },
        ],
      })?.messages,
    ).toEqual([
      {
        role: "user",
        content: [
          { type: "document", media_type: "application/pdf" },
          { type: "document" },
          { type: "image", src: "https://example.com/a.jpg", media_type: "image/jpeg" },
          { type: "image", media_type: "image/png" },
          { type: "document", name: "files/abc", media_type: "application/pdf" },
          { type: "document" },
        ],
      },
      { role: "assistant", content: [{ type: "tool_call", name: "now", arguments: {} }] },
      { role: "tool", content: [{ type: "tool_result", content: "{}" }] },
    ]);
    expect(requestView("gemini", { contents: [{ role: "model", parts: [{ functionCall: { args: {} } }] }] })).toBeNull();
    expect(requestView("gemini", { contents: ["text"] })).toBeNull();
    expect(requestView("gemini", { contents: [{ parts: ["text"] }] })).toBeNull();
    expect(requestView("gemini", { tools: ["x"] })).toBeNull();
    expect(requestView("gemini", { tools: [{}] })).toBeNull();
    expect(requestView("gemini", { tools: [{ functionDeclarations: [{ name: "g", parameters: { type: "OBJECT" } }] }] })?.tools).toEqual([
      { name: "g", schema: { type: "OBJECT" } },
    ]);
    expect(requestView("gemini", { tools: [{ functionDeclarations: ["x"] }] })).toBeNull();
    expect(requestView("gemini", { tools: [{ functionDeclarations: [{ description: "Without a name." }] }] })).toBeNull();
    expect(requestView("gemini", { tools: [{ functionDeclarations: [{ name: "f" }] }], toolConfig: { functionCallingConfig: { mode: "ANY" } } })).toEqual({
      messages: [],
      tools: [{ name: "f" }],
      params: [{ label: "Tool choice", value: "functionCallingConfig: (mode: ANY)" }],
    });
    expect(requestView("gemini", { contents: [{ role: "model", parts: [{ executableCode: { code: "1" } }] }] })).toBeNull();
    expect(requestView("gemini", { contents: [{ role: "function", parts: [{ text: "x" }] }] })).toBeNull();
  });
});

const blob = (block: object) => "kpp:reasoning:v1:" + btoa(JSON.stringify(block)).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
const anthropic = { dialect: "anthropic_messages", provider: "anthropic" };

it("shows the goal Codex writes as a tool's output that answers no call", () => {
  const item = { type: "function_call_output", id: "fco_1", name: "goal_objective", namespace: "agent", output: "Fix the build" };
  expect(requestView("openai_responses", { input: [item, { role: "user", content: "Go on." }] })?.messages).toEqual([
    { role: "tool", content: [{ type: "tool_result", content: "Fix the build" }] },
    { role: "user", content: [{ type: "text", text: "Go on." }] },
  ]);
});

describe("reasoning", () => {
  const turn2 = {
    model: "claude-haiku-5-5",
    store: false,
    include: ["reasoning.encrypted_content"],
    reasoning: { effort: "high", summary: "auto" },
    input: [
      { role: "user", content: "Check the weather in Oslo with the tool first." },
      {
        id: "rs_kaeso_msg01Xq_0",
        type: "reasoning",
        summary: [{ type: "summary_text", text: "I'll check the weather in Oslo first." }],
        encrypted_content: blob({
          origin: anthropic,
          text: ["I'll check the weather in Oslo first."],
          opaque: [{ origin: anthropic, kind: "anthropic_thinking_signature", data: "c2lnbmF0dXJl" }],
        }),
      },
      { id: "rs_open", type: "reasoning", summary: [], content: [{ type: "reasoning_text", text: "Boiling point at sea level." }] },
      { id: "rs_hidden", type: "reasoning", summary: [], encrypted_content: "gAAAAABplaceholder" },
      {
        id: "rs_kaeso_msg01Xq_1",
        type: "reasoning",
        summary: [],
        encrypted_content: blob({ origin: anthropic, opaque: [{ origin: anthropic, kind: "anthropic_redacted_thinking", data: "cmVkYWN0ZWQ" }] }),
      },
      { type: "function_call", call_id: "toolu_01", name: "get_weather", arguments: '{"city":"Oslo"}' },
      { type: "function_call_output", call_id: "toolu_01", output: '{"temp_c": 3}' },
    ],
  };

  it("shows a Responses reasoning item's summary and reasoning text, and says why one has none", () => {
    const v = requestView("openai_responses", turn2);
    const shown = v?.messages.flatMap((m) => (typeof m.content === "string" ? [] : m.content)).filter((b) => b.type === "reasoning");
    expect(shown).toEqual([
      { type: "reasoning", text: "I'll check the weather in Oslo first." },
      { type: "reasoning", text: "Boiling point at sea level." },
      { type: "reasoning", text: "" },
      { type: "reasoning", text: "", redacted: true },
    ]);
    expect(v?.params).toContainEqual({ label: "Reasoning", value: "effort: high, summary: auto" });
    expect(v?.params).toContainEqual({ label: "Store", value: "false" });
    const json = JSON.stringify(v);
    expect(json).not.toContain("kpp:reasoning");
    expect(json).not.toContain("gAAAA");
    expect(json).not.toContain("c2lnbmF0dXJl");
  });

  it("tells hidden thinking from redacted thinking in Anthropic requests and KPP replies", () => {
    const v = requestView("anthropic_messages", {
      model: "claude-opus-5-5",
      max_tokens: 1000,
      messages: [
        { role: "user", content: "Hi" },
        {
          role: "assistant",
          content: [
            { type: "thinking", thinking: "", signature: "EqQBCkYIBhgC" },
            { type: "redacted_thinking", data: "EmwKAhgBEgy" },
            { type: "text", text: "Hello." },
          ],
        },
      ],
    });
    expect(v?.messages[1]?.content).toEqual([
      { type: "reasoning", text: "" },
      { type: "reasoning", text: "", redacted: true },
      { type: "text", text: "Hello." },
    ]);
    const r = replyView({
      blocks: [
        { reasoning: { origin: anthropic, text: [""], opaque: [{ origin: anthropic, kind: "anthropic_thinking_signature", data: "EqQB" }] } },
        { reasoning: { origin: anthropic, opaque: [{ origin: anthropic, kind: "anthropic_redacted_thinking", data: "EmwK" }] } },
      ],
      stop: "end_turn",
      model: "m",
      id: "r",
    });
    expect(r?.blocks).toEqual([
      { type: "reasoning", text: "" },
      { type: "reasoning", text: "", redacted: true },
    ]);
  });
});

describe("replyView", () => {
  it("reads KPP's externally tagged blocks and stop reason", () => {
    const v = replyView(anthropicStream.reply);
    expect(v?.blocks).toEqual([{ type: "text", text: "Hello! It's nice to meet you. How can I help you today?" }]);
    expect(v?.stop).toBe("End of turn");
    expect(replyView(responsesTools.reply)?.blocks[0]).toMatchObject({ type: "tool_call", name: "get_current_weather" });
  });
  it("shows reasoning text and says how much provider-signed data it can't read", () => {
    const v = replyView({
      blocks: [{ reasoning: { summary: ["Checked the order."], opaque: [{ origin: {}, kind: "signature", data: "abcd" }] } }],
      stop: "end_turn",
      model: "m",
      id: "r",
    });
    expect(v?.blocks[0]).toEqual({ type: "reasoning", text: "Checked the order.\n\n4 bytes of provider-signed data, not readable." });
  });
  it("keeps unknown blocks aside as JSON and names other stop reasons", () => {
    const v = replyView({ blocks: [{ unknown: { type: "web_search_tool_result" } }], stop: { stop_sequence: "END" }, model: "m", id: "r" });
    expect(v?.blocks).toEqual([]);
    expect(v?.unknown).toEqual([{ type: "web_search_tool_result" }]);
    expect(v?.stop).toBe("Stop sequence “END”");
    expect(stopLabel("max_tokens")).toBe("Max tokens reached");
  });
  it("is null for a missing reply", () => {
    expect(replyView(null)).toBeNull();
  });
  it("reads the form without a format field and refuses every form with one", () => {
    const blocks = [{ text: { text: "Hi" } }];
    expect(isKnownReplyForm({ blocks, stop: "end_turn", model: "m", id: "r" })).toBe(true);
    expect(isKnownReplyForm(null)).toBe(true);
    const rerank = { format: 2, rerank: { model: "rerank-v5.0-fast", results: [{ index: 1, relevance_score: 0.93 }], usage: { input_tokens: 61 } } };
    expect(isKnownReplyForm(rerank)).toBe(true);
    expect(replyView(rerank)).toBeNull();
    for (const format of [2, 1, "2", null]) {
      const reply = { format, blocks, stop: "end_turn", model: "m", id: "r" };
      expect(isKnownReplyForm(reply)).toBe(false);
      expect(replyView(reply)).toBeNull();
    }
  });
});

describe("requestView, every part", () => {
  it("maps Anthropic image and document sources, nested tool results and hosted tools", () => {
    const v = requestView("anthropic_messages", {
      system: [{ type: "text", text: "Be kind." }],
      tools: [{ type: "web_search_20250305" }],
      messages: [
        {
          role: "user",
          content: [
            { type: "image", source: { type: "url", url: "https://example.com/cat.png", media_type: "image/png" } },
            { type: "image", source: { type: "url", url: "https://example.com/dog.png" } },
            { type: "image", source: { type: "file", media_type: "image/webp" } },
            { type: "image", source: { type: "file" } },
            { type: "image", source: { type: "base64", data: "AAAA" } },
            { type: "image" },
            { type: "document", title: "Terms", source: { type: "base64", media_type: "application/pdf", data: "JVBE" } },
            { type: "document", source: { type: "text" } },
          ],
        },
        {
          role: "user",
          content: [
            { type: "tool_result", tool_use_id: "tu_1", content: [{ type: "text", text: "Found it" }], is_error: true },
            { type: "tool_result", content: undefined },
          ],
        },
        { role: "assistant", content: [{ type: "tool_use", name: "lookup", input: {} }] },
      ],
    });
    expect(v?.messages[0]).toEqual({ role: "system", content: [{ type: "text", text: "Be kind." }] });
    expect(v?.messages[1]?.content).toEqual([
      { type: "image", src: "https://example.com/cat.png", media_type: "image/png" },
      { type: "image", src: "https://example.com/dog.png" },
      { type: "image", media_type: "image/webp" },
      { type: "image" },
      { type: "image", src: "data:application/octet-stream;base64,AAAA" },
      { type: "image" },
      { type: "document", name: "Terms", media_type: "application/pdf" },
      { type: "document" },
    ]);
    expect(v?.messages[2]?.content).toEqual([
      { type: "tool_result", tool_call_id: "tu_1", content: [{ type: "text", text: "Found it" }], is_error: true },
      { type: "tool_result", content: [] },
    ]);
    expect(v?.messages[3]?.content).toEqual([{ type: "tool_call", name: "lookup", arguments: {} }]);
    expect(v?.tools).toEqual([{ name: "web_search_20250305" }]);
  });

  it("refuses Anthropic shapes it doesn't know", () => {
    expect(requestView("anthropic_messages", { messages: ["hi"] })).toBeNull();
    expect(requestView("anthropic_messages", { messages: [{ role: "user", content: ["hi"] }] })).toBeNull();
    expect(requestView("anthropic_messages", { messages: [{ role: "user", content: [{ type: "text" }] }] })).toBeNull();
    expect(requestView("anthropic_messages", { messages: [], tools: ["lookup"] })).toBeNull();
    expect(requestView("anthropic_messages", { messages: [], tools: [{ description: "no name" }] })).toBeNull();
    expect(requestView("anthropic_messages", "not an object")).toBeNull();
  });

  it("maps OpenAI Chat images, files, refusals and tool calls", () => {
    const v = requestView("openai_chat", {
      messages: [
        {
          role: "user",
          content: [
            { type: "text", text: "Look" },
            { type: "image_url", image_url: { url: "https://example.com/a.png" } },
            { type: "image_url" },
            { type: "file", file: { filename: "report.pdf" } },
            { type: "file" },
          ],
        },
        { role: "assistant", content: [{ type: "refusal", refusal: "No." }, { type: "refusal" }], refusal: "I can't help with that." },
        { role: "assistant", tool_calls: [{ function: { name: "draw", arguments: "not json" } }] },
        { role: "tool", content: [{ type: "text", text: "drawn" }] },
      ],
      tools: [{ type: "function", function: { name: "draw" } }, { type: "code_interpreter" }],
      stop: ["END"],
      seed: 7,
      metadata: null,
    });
    expect(v?.messages[0]?.content).toEqual([
      { type: "text", text: "Look" },
      { type: "image", src: "https://example.com/a.png" },
      { type: "image" },
      { type: "document", name: "report.pdf" },
      { type: "document" },
    ]);
    expect(v?.messages[1]?.content).toEqual([
      { type: "refusal", text: "No." },
      { type: "refusal", text: "" },
      { type: "refusal", text: "I can't help with that." },
    ]);
    expect(v?.messages[2]?.content).toEqual([{ type: "tool_call", name: "draw", arguments: "not json" }]);
    expect(v?.messages[3]).toEqual({ role: "tool", content: [{ type: "tool_result", content: [{ type: "text", text: "drawn" }] }] });
    expect(v?.tools).toEqual([{ name: "draw" }, { name: "code_interpreter" }]);
    expect(v?.params).toEqual([
      { label: "Stop", value: "END" },
      { label: "Seed", value: "7" },
    ]);
  });

  it("refuses OpenAI Chat shapes it doesn't know", () => {
    expect(requestView("openai_chat", { messages: ["hi"] })).toBeNull();
    expect(requestView("openai_chat", { messages: [{ role: "user", content: [{ type: "audio" }] }] })).toBeNull();
    expect(requestView("openai_chat", { messages: [{ role: "user", content: ["hi"] }] })).toBeNull();
    expect(requestView("openai_chat", { messages: [{ role: "user", content: [{ type: "text" }] }] })).toBeNull();
    expect(requestView("openai_chat", { messages: [{ role: "assistant", tool_calls: [{ id: "c1" }] }] })).toBeNull();
    expect(requestView("openai_chat", { messages: [], tools: [42] })).toBeNull();
    expect(requestView("openai_chat", { messages: [], tools: [{}] })).toBeNull();
  });

  it("maps OpenAI Responses messages, parts and tools", () => {
    const v = requestView("openai_responses", {
      instructions: "Answer in French.",
      input: [
        {
          role: "user",
          content: [
            { type: "input_text", text: "Bonjour" },
            { type: "input_image", image_url: "https://example.com/b.png" },
            { type: "input_image" },
            { type: "input_file", filename: "notes.txt" },
            { type: "input_file" },
          ],
        },
        { type: "message", role: "assistant", content: [{ type: "output_text", text: "Salut" }, { type: "refusal", refusal: "Non." }, { type: "refusal" }] },
        { role: "user", content: "Merci" },
        { type: "function_call", name: "translate", arguments: { text: "hi" } },
        { type: "function_call_output", output: { ok: true } },
      ],
      tools: [{ type: "function", name: "translate", description: "Translate text", parameters: { type: "object" } }, { type: "web_search" }],
      max_output_tokens: 100,
    });
    expect(v?.messages).toEqual([
      { role: "system", content: "Answer in French." },
      {
        role: "user",
        content: [
          { type: "text", text: "Bonjour" },
          { type: "image", src: "https://example.com/b.png" },
          { type: "image" },
          { type: "document", name: "notes.txt" },
          { type: "document" },
        ],
      },
      {
        role: "assistant",
        content: [
          { type: "text", text: "Salut" },
          { type: "refusal", text: "Non." },
          { type: "refusal", text: "" },
        ],
      },
      { role: "user", content: [{ type: "text", text: "Merci" }] },
      { role: "assistant", content: [{ type: "tool_call", name: "translate", arguments: { text: "hi" } }] },
      { role: "tool", content: [{ type: "tool_result", content: '{"ok":true}' }] },
    ]);
    expect(v?.tools).toEqual([{ name: "translate", description: "Translate text", schema: { type: "object" } }, { name: "web_search" }]);
    expect(v?.params).toEqual([{ label: "Max output tokens", value: "100" }]);
  });

  it("refuses OpenAI Responses shapes it doesn't know", () => {
    expect(requestView("openai_responses", { input: ["hi"] })).toBeNull();
    expect(requestView("openai_responses", { input: [{ type: "computer_call" }] })).toBeNull();
    expect(requestView("openai_responses", { input: [{ role: "user", content: [{ type: "input_audio" }] }] })).toBeNull();
    expect(requestView("openai_responses", { input: [{ role: "user", content: [null] }] })).toBeNull();
    expect(requestView("openai_responses", { input: [{ role: "user", content: [{ type: "input_text" }] }] })).toBeNull();
    expect(requestView("openai_responses", { input: [], tools: [null] })).toBeNull();
    expect(requestView("openai_responses", { input: [], tools: [{}] })).toBeNull();
  });

  it("reads reasoning blobs it can't decode as hidden", () => {
    const v = requestView("openai_responses", {
      input: [
        { type: "reasoning", summary: ["Plain text summary", 42], encrypted_content: "kpp:reasoning:v1:%%%" },
        { type: "reasoning", summary: [], encrypted_content: `kpp:reasoning:v1:${btoa("[1,2]")}` },
      ],
    });
    expect(v?.messages).toEqual([
      { role: "assistant", content: [{ type: "reasoning", text: "Plain text summary" }] },
      { role: "assistant", content: [{ type: "reasoning", text: "" }] },
    ]);
  });

  it("counts a single tokenised embedding input and ignores other shapes", () => {
    expect(embeddingsView("openai_embeddings", { input: [1, 2, 3] })).toEqual({ inputs: 1 });
    expect(embeddingsView("openai_embeddings", { input: { text: "x" } })).toBeNull();
    expect(embeddingsView("openai_embeddings", "x")).toBeNull();
    expect(embeddingsView("openai_chat", { input: "x" })).toBeNull();
  });
});

describe("requestView, audio and video", () => {
  it("names the output modalities and audio settings of Chat and Gemini requests", () => {
    const chat = requestView("openai_chat", {
      messages: [{ role: "user", content: "Say hi." }],
      modalities: ["text", "audio"],
      audio: { voice: "marin", format: "wav" },
    });
    expect(chat?.params).toEqual([
      { label: "Output modalities", value: "text, audio" },
      { label: "Audio output", value: "voice: marin, format: wav" },
    ]);
    const gemini = requestView("gemini", {
      contents: [{ parts: [{ text: "Say hi." }] }],
      generationConfig: { responseModalities: ["AUDIO"], speechConfig: { voiceConfig: { prebuiltVoiceConfig: { voiceName: "Kore" } } } },
    });
    expect(gemini?.params).toEqual([
      { label: "Output modalities", value: "AUDIO" },
      { label: "Audio output", value: "voiceConfig: (prebuiltVoiceConfig: (voiceName: Kore))" },
    ]);
  });

  it("maps audio and video parts of every format", () => {
    const chat = requestView("openai_chat", {
      messages: [
        {
          role: "user",
          content: [
            { type: "input_audio", input_audio: { data: "SUQz", format: "mp3" } },
            { type: "input_audio", input_audio: { data: "AAAA", format: "pcm16" } },
            { type: "video_url", video_url: { url: "https://example.com/clip.mp4" } },
            { type: "input_audio", input_audio: "AAAA" },
            { type: "video_url" },
          ],
        },
      ],
    });
    expect(chat?.messages[0]?.content).toEqual([
      { type: "audio", media_type: "audio/mpeg" },
      { type: "audio", media_type: "pcm16" },
      { type: "video", src: "https://example.com/clip.mp4" },
      { type: "audio" },
      { type: "video" },
    ]);
    const anthropic = requestView("anthropic_messages", {
      messages: [{ role: "user", content: [{ type: "video", source: { type: "url", url: "https://example.com/clip.mp4" } }] }],
    });
    expect(anthropic?.messages[0]?.content).toEqual([{ type: "video", src: "https://example.com/clip.mp4" }]);
    const gemini = requestView("gemini", {
      contents: [
        {
          parts: [
            { inlineData: { mimeType: "audio/mpeg", data: "SUQz" } },
            { inlineData: { mimeType: "video/mp4", data: "AAAA" } },
            { fileData: { fileUri: "https://www.youtube.com/watch?v=UTdfxFyOQTI" } },
            { fileData: { mimeType: "audio/wav", fileUri: "files/abc" } },
            { fileData: { mimeType: "video/mp4", fileUri: "files/def" } },
            { fileData: { mimeType: "video/mp4" } },
          ],
        },
      ],
    });
    expect(gemini?.messages[0]?.content).toEqual([
      { type: "audio", media_type: "audio/mpeg" },
      { type: "video", media_type: "video/mp4" },
      { type: "video", src: "https://www.youtube.com/watch?v=UTdfxFyOQTI" },
      { type: "audio", media_type: "audio/wav" },
      { type: "video", src: "files/def", media_type: "video/mp4" },
      { type: "video", media_type: "video/mp4" },
    ]);
  });
});

describe("replyView, every block", () => {
  it("reads tool results, refusals, images and documents", () => {
    const v = replyView({
      blocks: [
        { tool_call: { name: "lookup", arguments: {} } },
        { tool_result: { call_id: "c1", content: [{ text: { text: "Shipped" } }, { unknown: { x: 1 } }], is_error: true } },
        { tool_result: { content: [] } },
        { refusal: { text: "No." } },
        { refusal: {} },
        { image: { source: { url: "https://example.com/i.png" } } },
        { image: { source: { base64: { media_type: "image/jpeg", data: "/9j/" } } } },
        { image: { source: { base64: {} } } },
        { image: { source: { text: { media_type: "text/plain" } } } },
        { image: { source: { text: {} } } },
        { image: { source: "nowhere" } },
        { image: { source: { file: "x" } } },
        { document: { title: "Invoice", source: { base64: { media_type: "application/pdf", data: "JVBE" } } } },
        { document: { source: { url: "https://example.com/d.pdf" } } },
        { reasoning: "flat" },
      ],
      stop: { other: "guardrail" },
    });
    expect(v?.blocks).toEqual([
      { type: "tool_call", name: "lookup", arguments: {} },
      { type: "tool_result", tool_call_id: "c1", content: [{ type: "text", text: "Shipped" }], is_error: true },
      { type: "tool_result", content: [] },
      { type: "refusal", text: "No." },
      { type: "refusal", text: "" },
      { type: "image", src: "https://example.com/i.png" },
      { type: "image", src: "data:image/jpeg;base64,/9j/", media_type: "image/jpeg" },
      { type: "image", src: "data:application/octet-stream;base64," },
      { type: "image", media_type: "text/plain" },
      { type: "image" },
      { type: "image" },
      { type: "image" },
      { type: "document", name: "Invoice", media_type: "application/pdf" },
      { type: "document" },
      { type: "reasoning", text: "" },
    ]);
    expect(v?.unknown).toEqual([{ x: 1 }]);
    expect(v?.stop).toBe("guardrail");
    expect(v?.model).toBe("");
    expect(v?.id).toBe("");
  });

  it("reads audio with its transcript and video by URL", () => {
    const view = replyView({
      blocks: [
        { audio: { source: { base64: { media_type: "audio/wav", data: "UklGRg==" } }, transcript: "Hi there." } },
        { video: { source: { url: "https://www.youtube.com/watch?v=UTdfxFyOQTI" } } },
        { video: { source: { base64: { media_type: "video/mp4", data: "AAAA" } } } },
        { audio: {} },
        { video: {} },
      ],
      stop: "end_turn",
    });
    expect(view?.blocks).toEqual([
      { type: "audio", media_type: "audio/wav", transcript: "Hi there." },
      { type: "video", src: "https://www.youtube.com/watch?v=UTdfxFyOQTI" },
      { type: "video", media_type: "video/mp4" },
      { type: "audio" },
      { type: "video" },
    ]);
  });

  it("is null for blocks it doesn't know", () => {
    expect(replyView({ blocks: [{ speech: {} }] })).toBeNull();
    expect(replyView({ blocks: ["text"] })).toBeNull();
    expect(replyView({ blocks: [{}] })).toBeNull();
    expect(replyView({ blocks: [{ text: {} }] })).toBeNull();
    expect(replyView({ blocks: [{ tool_call: { arguments: {} } }] })).toBeNull();
    expect(replyView({ text: "no blocks" })).toBeNull();
  });

  it("names stop reasons it knows and keeps the rest", () => {
    expect(stopLabel("tool_use")).toBe("Tool use");
    expect(stopLabel("length_cap")).toBe("length_cap");
    expect(stopLabel({ stop_sequence: "" })).toBe("Stop sequence “”");
    expect(stopLabel(null)).toBe("Unknown");
    expect(stopLabel({})).toBe("Unknown");
  });
});

describe("requestView and replyView, edge cases", () => {
  it("refuses tool calls without a name in every dialect", () => {
    expect(requestView("anthropic_messages", { messages: [{ role: "assistant", content: [{ type: "tool_use", id: "tu_1", input: {} }] }] })).toBeNull();
    expect(requestView("openai_chat", { messages: [{ role: "assistant", tool_calls: [{ id: "c1", function: { arguments: "{}" } }] }] })).toBeNull();
    expect(requestView("openai_responses", { input: [{ type: "function_call", call_id: "c1", arguments: "{}" }] })).toBeNull();
  });

  it("shows thinking without text, and skips summary parts without text", () => {
    const anthropic = requestView("anthropic_messages", { messages: [{ role: "assistant", content: [{ type: "thinking" }] }] });
    expect(anthropic?.messages[0]?.content).toEqual([{ type: "reasoning", text: "" }]);
    const responses = requestView("openai_responses", {
      input: [{ type: "reasoning", summary: [{ type: "summary_text" }, { type: "summary_text", text: "Kept." }] }],
    });
    expect(responses?.messages).toEqual([{ role: "assistant", content: [{ type: "reasoning", text: "Kept." }] }]);
  });

  it("counts only the signed data it can measure", () => {
    const v = replyView({ blocks: [{ reasoning: { text: ["Thought."], opaque: ["flat", { kind: "signature" }, { kind: "signature", data: "abcdef" }] } }] });
    expect(v?.blocks).toEqual([{ type: "reasoning", text: "Thought.\n\n6 bytes of provider-signed data, not readable." }]);
  });

  it("lets errors other than an unknown shape through", () => {
    const throwing = Object.defineProperty({}, "messages", {
      enumerable: true,
      get: () => {
        throw new TypeError("broken body");
      },
    });
    expect(() => requestView("openai_chat", throwing)).toThrow("broken body");
    const block = Object.defineProperty({}, "text", {
      enumerable: true,
      get: () => {
        throw new TypeError("broken block");
      },
    });
    expect(() => replyView({ blocks: [block] })).toThrow("broken block");
  });
});

describe("decisions", () => {
  it("reads the questions of each decision format in the order they were asked", () => {
    const openai = decisionView("openai_decisions", {
      model: "gpt-6-luna",
      input: "Hi",
      questions: [
        { type: "predicate", name: "refund", instructions: [{ type: "input_text", text: "A refund?" }] },
        { type: "choice", instructions: "Team?", choices: [{ value: "billing", description: "Payments." }, { value: true }] },
        { type: "score", instructions: "Urgency?", levels: [{ label: "low" }, { label: "high", description: { what: "today" } }] },
      ],
    });
    expect(openai?.state).toBe("Hi");
    expect(openai?.questions).toEqual([
      { kind: "predicate", name: "refund", instructions: "A refund?" },
      { kind: "choice", instructions: "Team?", options: [{ value: "billing", description: "Payments." }, { value: "true" }] },
      { kind: "score", instructions: "Urgency?", levels: [{ label: "low" }, { label: "high", description: '{"what":"today"}' }] },
    ]);
    const systemOne = decisionView("system_one", {
      model: "jev-latest",
      state: { order: 7 },
      questions: {
        refund: { type: "noul", instructions: "A refund?", criteria: { true: "Money back.", false: null } },
        box: { type: "box", instructions: "the hand" },
        urgency: { type: "score", criteria: ["low", { label: "high" }] },
      },
    });
    expect(systemOne?.state).toEqual({ order: 7 });
    expect(systemOne?.questions).toEqual([
      { name: "refund", kind: "predicate", instructions: "A refund?", whenTrue: "Money back." },
      { name: "box", kind: "box", instructions: "the hand" },
      { name: "urgency", kind: "score", levels: [{ label: "low" }, { label: '{"label":"high"}' }] },
    ]);
    const gemini = decisionView("gemini_decisions", {
      model: "gemini-decision-1",
      input: [{ type: "text", text: "Hi" }],
      questions: {
        refund: { type: "noul", instructions: "A refund?", criteria: { true_description: "Yes.", false_description: "" } },
        team: { type: "choice", instructions: "Team?", criteria: { billing: "", support: "Rest." } },
      },
    });
    expect(gemini?.questions).toEqual([
      { name: "refund", kind: "predicate", instructions: "A refund?", whenTrue: "Yes." },
      { name: "team", kind: "choice", instructions: "Team?", options: [{ value: "billing" }, { value: "support", description: "Rest." }] },
    ]);
  });

  it("reads an uploaded System One request, which the log keeps in Kaeso's own form", () => {
    const upload = decisionView("system_one", {
      model: "jev-1.14.0",
      input: { text: "Is <photo> a cat?" },
      questions: [
        { name: "cat", instructions: { text: "A cat?" }, kind: { predicate: {} } },
        { name: "kind", kind: { choice: { options: [{ value: { text: "tabby" } }, { value: { bool: true } }] } } },
        { kind: { score: { levels: [{ label: "low" }, {}] } } },
      ],
      assets: { "<photo>": { source: { base64: { data: { kaeso_media: { media_type: "image/png", bytes: 68, reason: "not_kept" } } } } } },
    });
    expect(upload?.state).toBe("Is <photo> a cat?");
    expect(upload?.questions).toEqual([
      { kind: "predicate", name: "cat", instructions: "A cat?" },
      { kind: "choice", name: "kind", options: [{ value: "tabby" }, { value: "true" }] },
      { kind: "score", levels: [{ label: "low" }, {}] },
    ]);
  });

  it("returns null for a body that isn't a decision it can read", () => {
    expect(decisionView("openai_chat", { model: "m", input: "x", questions: [] })).toBeNull();
    expect(decisionView("system_one", { model: "m", state: "x", questions: { q: { type: "extract" } } })).toBeNull();
    expect(decisionView("gemini_decisions", "text")).toBeNull();
    expect(decisionView("openai_decisions", { input: "x" })).toBeNull();
    expect(decisionView("gemini_decisions", { input: "x" })).toBeNull();
    expect(isDecisionDialect("system_one") && !isDecisionDialect(null)).toBe(true);
  });

  it("reads the logged answers, a refusal included, and nothing else as answers", () => {
    const reply = {
      format: 2,
      decide: {
        model: "gpt-6-luna",
        answers: [
          { value: { predicate: { probability: 0.82 } } },
          { value: { choice: { option: 0, probabilities: [0.7, null] } }, confidence: 0.4 },
          { value: { score: { score: 1.6, probabilities: [0, 0.4, 0.6] } }, confidence: 0.5 },
          { value: { box: { top: 0.1, bottom: 0.9, left: 0.2, right: 0.8 } } },
          { value: { refusal: {} } },
        ],
      },
    };
    expect(isKnownReplyForm(reply)).toBe(true);
    expect(decisionAnswers(reply)).toEqual({
      model: "gpt-6-luna",
      answers: [
        { kind: "predicate", probability: 0.82 },
        { kind: "choice", option: 0, probabilities: [0.7, null], confidence: 0.4 },
        { kind: "score", score: 1.6, probabilities: [0, 0.4, 0.6], confidence: 0.5 },
        { kind: "box", top: 0.1, bottom: 0.9, left: 0.2, right: 0.8 },
        { kind: "refusal" },
      ],
    });
    expect(decisionAnswers({ format: 2, decide: { answers: [{ value: { extract: {} } }] } })).toBeNull();
    expect(decisionAnswers({ format: 2, decide: { answers: [{ value: { predicate: {} } }] } })).toBeNull();
    expect(decisionAnswers({ format: 2, image: {} })).toBeNull();
    expect(decisionAnswers("text")).toBeNull();
  });
});

describe("decision bodies it can't read", () => {
  const openai = (question: unknown) => decisionView("openai_decisions", { input: "x", questions: [question] });
  const keyed = (question: unknown) => decisionView("system_one", { state: "x", questions: { q: question } });
  const kpp = (question: unknown) => decisionView("system_one", { input: { json: { a: 1 } }, questions: [question] });

  it("refuses odd questions in every form, instead of guessing", () => {
    for (const odd of ["x", { type: 5 }, { type: "extract" }, { type: "choice", choices: ["billing"] }]) expect(openai(odd)).toBeNull();
    for (const odd of [7, { type: 5 }, { type: "choice", criteria: ["billing"] }]) expect(keyed(odd)).toBeNull();
    for (const odd of [
      "x",
      { kind: "predicate" },
      { kind: {} },
      { kind: { extract: {} } },
      { kind: { choice: { options: [{ value: "billing" }] } } },
      { kind: { choice: { options: ["x"] } } },
    ])
      expect(kpp(odd)).toBeNull();
    expect(decisionView("system_one", { state: "x", questions: [{ kind: { box: {} } }] })).toEqual({ state: undefined, questions: [{ kind: "box" }] });
  });

  it("writes instructions and descriptions that aren't text as their JSON", () => {
    expect(kpp({ kind: { predicate: null }, instructions: { json: { step: 1 } } })).toEqual({
      state: { a: 1 },
      questions: [{ kind: "predicate", instructions: '{"step":1}' }],
    });
    expect(keyed({ type: "noul", instructions: ["Look", "closely"], criteria: { true: 1 } })?.questions).toEqual([
      { name: "q", kind: "predicate", instructions: '["Look","closely"]', whenTrue: "1" },
    ]);
    expect(keyed({ type: "noul" })?.questions).toEqual([{ name: "q", kind: "predicate" }]);
    expect(keyed({ type: "noul", criteria: { false: "No." } })?.questions).toEqual([{ name: "q", kind: "predicate", whenFalse: "No." }]);
    expect(keyed({ type: "score", criteria: [null, "high"] })?.questions).toEqual([{ name: "q", kind: "score", levels: [{ label: "" }, { label: "high" }] }]);
    expect(() => keyed({ type: "noul", instructions: 1n })).toThrow(TypeError);
    expect(openai({ type: "score", levels: ["low"] })?.questions).toEqual([{ kind: "score", levels: [{}] }]);
  });

  it("refuses odd answers and reads a refusal however it is written", () => {
    const decided = (answer: unknown) => decisionAnswers({ format: 2, decide: { answers: [answer] } });
    expect(decided("x")).toBeNull();
    expect(decided({ value: "predicate" })).toBeNull();
    expect(decided({ value: { refusal: null } })).toEqual({ model: "", answers: [{ kind: "refusal" }] });
    expect(decisionAnswers({ format: 3, decide: { answers: [] } })).toBeNull();
    expect(decided({ value: {} })).toBeNull();
    const broken = {
      format: 2,
      decide: {
        get answers(): unknown {
          throw new RangeError("unreadable");
        },
      },
    };
    expect(() => decisionAnswers(broken)).toThrow(RangeError);
  });
});
