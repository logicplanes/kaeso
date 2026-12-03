---
title: Introduction
description: Kaeso is an open-source AI gateway you run on your own servers.
---

Kaeso is a gateway you run between your apps and model providers such as OpenAI, Anthropic and Groq. Your apps keep the official SDKs they already use and change two settings: the base URL and the key. Kaeso checks every request against your keys, models and limits, calls the provider with your provider key, and logs what each request cost.

Here is an app that uses the OpenAI SDK to call Claude through Kaeso:

```bash tab="curl"
curl https://kaeso.example.com/v1/responses \
  -H "Authorization: Bearer $KAESO_API_KEY" \
  -H "content-type: application/json" \
  -d '{"model": "claude-haiku-4-5", "input": "Write a haiku about gateways."}'
```

```python tab="Python"
import os
from openai import OpenAI

client = OpenAI(
    base_url="https://kaeso.example.com/v1",
    api_key=os.environ["KAESO_API_KEY"],
)

response = client.responses.create(
    model="claude-haiku-4-5",
    input="Write a haiku about gateways.",
)
print(response.output_text)
```

```ts tab="TypeScript"
import OpenAI from "openai";

const client = new OpenAI({
  baseURL: "https://kaeso.example.com/v1",
  apiKey: process.env.KAESO_API_KEY,
});

const response = await client.responses.create({
  model: "claude-haiku-4-5",
  input: "Write a haiku about gateways.",
});
console.log(response.output_text);
```

This documentation describes Kaeso {{version}}.

## What Kaeso gives you

- **One API for every provider.** Kaeso serves OpenAI Chat Completions, Responses and Embeddings, Anthropic Messages, the Gemini API and the ElevenLabs API, and Cohere's format for [reranking](api/rerank.md) and three formats for [decisions](api/decisions.md). Each chat format can call every chat model in your catalogue, whichever [provider](concepts/providers.md) serves it, so an OpenAI SDK can talk to Claude.
- **Media.** Images, video, speech, transcription, sound effects and music through OpenAI's [Images](api/images.md), [Audio](api/audio.md) and [Videos](api/videos.md) APIs and the [ElevenLabs API](api/elevenlabs.md), on every provider that offers them.
- **Provider keys that stay with you.** Apps get Kaeso API keys (`sk-kso-…`) that you can limit, expire and disable. Your provider keys are encrypted under a master key that only your install holds.
- **Organizations and projects.** Members, roles, rights and service accounts, and a model catalogue in each project, with prices and capabilities from [KPMR](kpmr/index.md).
- **Aliases and routes.** An alias names the models behind it, with fallbacks, conditions and weighted splits ([alias routes](concepts/alias-routes.md)).
- **Limits and budgets.** Request and token rates, and token, spend and request budgets by the hour, day, week, month or a rolling window, for the organization, a project, a member or a single key ([limits and budgets](console/limits-and-budgets.md)).
- **Guardrails.** Built-in rules and services of your own check every request that carries text before a model gets it, and replies before apps do ([guardrails](console/guardrails.md)).
- **Request logs.** The status, tokens, cost and timing of every request, the requests running now, the feedback scores apps and people give, and the content where you choose to keep it ([request logs](console/request-logs.md)).
- **Prompts, datasets and evals.** Versioned prompts that requests fill in by name, datasets of test requests, and evals that score models and prompt versions on them ([prompts](console/prompts.md), [evals](console/evals.md)).
- **An MCP portal.** Each project offers the tools of your MCP servers to claude.ai, ChatGPT, Grok Build (formerly Cursor) and any MCP client, behind one sign-in ([MCP portal](concepts/mcp-portal.md)).
- **A console.** A web interface for all of it, with a [playground](console/playground.md) that compares up to four models side by side, in English, German and Simplified Chinese.

## How the parts fit

```mermaid
flowchart TD
  accTitle: How the parts fit
  accDescr: Your apps call the gateway's model API on /v1, and people use the console, which calls the gateway's Platform API on /platform/v1. The gateway keeps its data in PostgreSQL, ClickHouse and Valkey on your install, and calls the model providers with your provider keys.
  apps[Your apps]:::outside
  people[People in a browser]:::outside
  subgraph install [Your Kaeso install]
    console[Console]
    gateway[Gateway]:::accent
    stores[(PostgreSQL, ClickHouse<br>and Valkey)]
  end
  providers[Model providers]:::outside
  people --> console
  apps -- Model API, /v1 --> gateway
  console -- Platform API, /platform/v1 --> gateway
  gateway --> stores
  gateway -- your provider keys --> providers
```

| Part | What it is |
| --- | --- |
| Gateway | The server your apps call. It serves the model API under `/v1`, `/v1beta` and `/v2` and the Platform API under `/platform/v1`. It keeps its data and usage in PostgreSQL, request logs in ClickHouse, which an install can turn off, and counters in Valkey. |
| Console | The web interface, served on the gateway's domain. It uses only the Platform API, so a script can do anything the console does. |
| KPP | The Kaeso Provider Protocol: one canonical format for model requests, with a codec that translates each API format to and from it. |

[Request flow](concepts/request-flow.md) follows a request through the gateway. [Format translation](concepts/format-translation.md) explains what KPP carries between formats and what it refuses.

Kaeso is MIT licensed. The gateway, KPP, the console, the UI library and this documentation live in one repository: [logicplanes/kaeso](https://github.com/logicplanes/kaeso).

## Next steps

- [Quick start](get-started/quick-start.md): Install Kaeso on a server and send your first request.
- [Calling models](get-started/calling-models.md): Call models from your code with the OpenAI, Anthropic and Google Gen AI SDKs.
- [Coding tools](get-started/coding-tools.md): Point Claude Code or Codex at your install.
- [Concepts](concepts/index.md): Learn how Kaeso handles providers, requests, formats and rights.
- [Using the console](console/index.md): Find your way around the console.
- [API](api/index.md): Look up the model API and the Platform API.
- [Self-hosting](self-hosting/index.md): Plan, run and upgrade an install.
- [KPMR](kpmr/index.md): See where model data comes from, how an install keeps it current, and how to use the registry yourself.
- [Development](development/index.md): Build, test and change Kaeso itself.
