import type { ClientApp, TimelineBucket, UsageRow } from "~/api/generated/types";
import { sumAmounts, USD } from "~/format/currency";
import { t } from "~/i18n";

/** The client apps the request log names from the user agent, by their owners' names, as the gateway's own table has them. */
const NAMES = {
  codex: "Codex",
  "claude-code": "Claude Code",
  "grok-build": "Grok Build",
  "github-copilot": "GitHub Copilot",
  opencode: "OpenCode",
  "gemini-cli": "Gemini CLI",
  antigravity: "Antigravity",
  "qwen-code": "Qwen Code",
  "kimi-code": "Kimi Code CLI",
  "mistral-vibe": "Mistral Vibe",
  "kilo-code": "Kilo Code",
  "roo-code": "Roo Code",
  cline: "Cline",
  continue: "Continue",
  crush: "Crush",
  goose: "goose",
  zed: "Zed",
  pi: "Pi",
  "letta-code": "Letta Code",
  gptme: "gptme",
  openclaw: "OpenClaw",
  "hermes-agent": "Hermes Agent",
  "open-webui": "Open WebUI",
  lobehub: "LobeHub",
  anythingllm: "AnythingLLM",
  jan: "Jan",
  n8n: "n8n",
  litellm: "LiteLLM",
  bifrost: "Bifrost",
  "kaeso-gateway": "Kaeso gateway",
  kaeso: "Kaeso",
  "openai-agents-python": "OpenAI Agents SDK for Python",
  "openai-agents-js": "OpenAI Agents SDK for JavaScript",
  "google-adk": "Agent Development Kit",
  langchain: "LangChain",
  "langchain-js": "LangChain.js",
  langchain4j: "LangChain4j",
  "pydantic-ai": "Pydantic AI",
  dspy: "DSPy",
  mastra: "Mastra",
  instructor: "Instructor",
  autogen: "AutoGen",
  "semantic-kernel": "Semantic Kernel",
  "agent-framework": "Microsoft Agent Framework",
  "spring-ai": "Spring AI",
  fantasy: "Fantasy",
  "ai-sdk": "AI SDK",
  "openai-python": "OpenAI Python SDK",
  "openai-js": "OpenAI Node.js SDK",
  "openai-go": "OpenAI Go SDK",
  "openai-java": "OpenAI Java SDK",
  "openai-ruby": "OpenAI Ruby SDK",
  "anthropic-python": "Anthropic Python SDK",
  "anthropic-js": "Anthropic Node.js SDK",
  "anthropic-go": "Anthropic Go SDK",
  "anthropic-java": "Anthropic Java SDK",
  "anthropic-ruby": "Anthropic Ruby SDK",
  "anthropic-php": "Anthropic PHP SDK",
  "anthropic-csharp": "Anthropic C# SDK",
  "google-genai": "Google Gen AI SDK",
  "mistral-python": "Mistral Python SDK",
  "cohere-python": "Cohere Python SDK",
  "ollama-python": "Ollama Python",
  "ollama-js": "Ollama JavaScript",
  "huggingface-hub": "Hugging Face Hub",
  "huggingface-inference": "Hugging Face Inference",
  "python-requests": "Requests",
  httpx: "HTTPX",
  aiohttp: "aiohttp",
  urllib3: "urllib3",
  "python-urllib": "Python urllib",
  node: "Node.js",
  undici: "undici",
  "node-fetch": "node-fetch",
  axios: "axios",
  got: "Got",
  bun: "Bun",
  deno: "Deno",
  "go-http": "Go net/http",
  "java-http": "Java HttpClient",
  okhttp: "OkHttp",
  "apache-httpclient": "Apache HttpClient",
  faraday: "Faraday",
  guzzle: "Guzzle",
  curl: "curl",
  wget: "Wget",
  httpie: "HTTPie",
  hurl: "Hurl",
  k6: "Grafana k6",
  postman: "Postman",
  insomnia: "Insomnia",
  bruno: "Bruno",
  chrome: "Chrome",
  safari: "Safari",
  firefox: "Firefox",
  edge: "Edge",
} as const satisfies Partial<Record<ClientApp, string>>;

/** Every client the log's `client` filter takes. */
export const CLIENT_IDS: readonly ClientApp[] = [...(Object.keys(NAMES) as (keyof typeof NAMES)[]), "other"];

const isNamed = (id: string): id is keyof typeof NAMES => Object.hasOwn(NAMES, id);

/** A client app by its product name; requests whose app sent no user agent have none. */
export function clientLabel(id: string): string {
  if (!id) return t("format.client.none", "No user agent");
  if (isNamed(id)) return NAMES[id];
  return id === "other" ? t("format.client.other", "Other client") : id;
}

/** The client of one request: one Kaeso doesn't know by the name its user agent gives. */
export const clientName = (r: { client: string; client_name?: string | null | undefined }): string =>
  (r.client === "other" && r.client_name) || clientLabel(r.client);

// Clients that also report as sources, whose kinds the marks go by.
const KINDS: Readonly<Record<string, string>> = { "claude-code": "claude_code", "grok-build": "grok", "gemini-cli": "gemini_cli" };

/** What `SourceBadge` draws a client's mark by: its kind as a source, or its own id. */
export const clientKind = (id: string): string => KINDS[id] ?? id;

// Grok Build's sources report a tool call under the name of its command.
const TOOL_CLIENTS: Readonly<Record<string, ClientApp>> = { "grok-cli": "grok-build" };

/** The client of a tool call, which is what the client calls itself, by its product name where Kaeso knows it. */
export const toolClientLabel = (name: string): string => (name === "other" ? name : clientLabel(TOOL_CLIENTS[name] ?? name));

/** The period's usage by client, summed from the hourly timeline grouped by `client`. */
export function clientUsage(buckets: readonly TimelineBucket[]): UsageRow[] {
  const by = new Map<string, TimelineBucket[]>();
  for (const b of buckets) by.set(b.key ?? "", [...(by.get(b.key ?? "") ?? []), b]);
  return [...by].map(([key, list]) => {
    const sum = (f: (b: TimelineBucket) => number) => list.reduce((n, b) => n + f(b), 0);
    const costs = list.map((b) => b.cost);
    const converted = list.map((b) => b.converted_cost);
    return {
      key,
      requests: sum((b) => b.requests),
      errors: sum((b) => b.errors),
      input_tokens: sum((b) => b.input_tokens),
      output_tokens: sum((b) => b.output_tokens),
      cache_read_tokens: sum((b) => b.cache_read_tokens),
      cache_write_tokens: sum((b) => b.cache_write_tokens),
      reasoning_tokens: sum((b) => b.reasoning_tokens),
      cost: costs.some((c) => c != null) ? sumAmounts(costs) : null,
      converted_cost: converted.some((c) => c != null) ? sumAmounts(converted) : null,
      currency: list[0]?.currency ?? USD,
      time_zone: "UTC",
      tool_calls: 0,
      tool_call_errors: 0,
      unpriced: 0,
      media: { images: 0, characters: 0, audio_ms: 0, videos: 0, video_ms: 0 },
    };
  });
}
