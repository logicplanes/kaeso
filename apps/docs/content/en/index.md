---
title: What is Kaeso
description: Kaeso is an open-source AI gateway you run on your own servers, between your apps and every model provider.
---

Kaeso is a gateway between your apps and model providers such as OpenAI, Anthropic and Groq. You run it on your own server. Your apps and coding tools keep the SDKs they already use and change two settings: the base URL and the key.

Here an app calls Claude through Kaeso, with the OpenAI SDK:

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

## Choose your path

- [Quick start](get-started/quick-start.md): Install Kaeso on a server and send your first request through it.
- [Coding agents](coding-agents/index.md): Point Claude Code, Codex, Grok Build (formerly Cursor) or OpenCode at Kaeso.
- [Calling models](get-started/calling-models.md): Call any model from your code with the OpenAI, Anthropic or Google Gen AI SDK.
- [Operations](self-hosting/index.md): Run Kaeso in production, with sign-in, backups, upgrades and monitoring.

Does a Kaeso already run for you, on your team's server for example? Then you need only the [`kaeso` command](cli/install.md) on your computer. It installs with one line, without a server or Docker.

## What Kaeso does for you

- **One API for every provider.** Any chat model answers the OpenAI, Anthropic and Gemini formats, so an OpenAI SDK can call Claude ([format translation](concepts/format-translation.md)).
- **Your provider keys stay on your server.** Apps get Kaeso keys (`sk-kso-…`) that you can limit, expire and turn off ([API keys](console/api-keys.md)).
- **Spending under control.** Rates and budgets for an organization, a project, a member or a single key ([limits and budgets](console/limits-and-budgets.md)).
- **Every request on record.** Status, tokens, cost and timing of each request, and its content where you keep it ([request logs](console/request-logs.md)).
- **Names that outlive models.** An alias such as `fast` points at the models behind it, with fallbacks and splits ([alias routes](concepts/alias-routes.md)).
- **Safety checks.** Guardrails check requests before a model gets them, and replies before your apps do ([guardrails](console/guardrails.md)).

Kaeso also serves images, video, speech and transcription, keeps versioned prompts and evals, and offers your MCP servers' tools to AI clients. The sidebar lists every guide.

## How the parts fit

```mermaid
flowchart TD
  accTitle: How the parts fit
  accDescr: Your apps call the gateway's model API on /v1, and people use the console, which calls the gateway's Platform API on /platform/v1. The gateway keeps its data in PostgreSQL, ClickHouse and Valkey on your install, and calls the model providers with your provider keys.
  people([People in a browser]):::outside
  apps([Your apps]):::outside
  subgraph install [Your Kaeso install]
    console[Console]
    stores[(Databases)]
    gateway[Gateway]:::accent
  end
  providers([Model providers]):::outside
  people --> console
  apps -- Model API, /v1 --> gateway
  console --> gateway
  stores <--> gateway
  gateway --> providers
```

- **The gateway** is the server your apps call. It serves the model API under `/v1`, `/v1beta` and `/v2`, and the Platform API under `/platform/v1`.
- **The console** is the web interface, on the same domain. It uses only the Platform API, so a script can do anything the console does.
- **The databases** stay on your install: PostgreSQL holds Kaeso's data and usage, ClickHouse the request logs, and Valkey the counters.

[Request flow](concepts/request-flow.md) follows one request through the gateway. Kaeso is MIT licensed, and all of it lives in one repository: [logicplanes/kaeso](https://github.com/logicplanes/kaeso).

## Next steps

- [Get started](get-started/index.md): Install Kaeso, or connect to one your team runs.
- [Guides](console/index.md): Connect providers, add models, hand out keys and set limits.
- [Integrations](integrations/index.md): Connect chat apps, agent frameworks and evaluation tools to your install.
- [Kaeso CLI](cli/index.md): Manage every instance you use from one command, as a person or an agent.
- [Connecting sources](sources/index.md): Log the requests that coding tools send to providers without Kaeso.
- [Concepts](concepts/index.md): Learn how Kaeso handles providers, requests, formats and rights.
- [API](api/index.md): Look up the model API, the Platform API and the MCP server.
- [Operations](self-hosting/index.md): Plan, configure, upgrade, back up and monitor an install.
- [KPMR](kpmr/index.md): See where model prices, limits and capabilities come from.
- [Development](development/index.md): Build, test and change Kaeso itself.
