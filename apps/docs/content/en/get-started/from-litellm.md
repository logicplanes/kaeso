---
title: Move from LiteLLM
description: Map a LiteLLM proxy's models, keys, budgets and routing to Kaeso, and switch your apps over.
order: 4
---

Apps that call a LiteLLM proxy switch to Kaeso with three changes: the base URL, the key and, where they differ, the model names. Kaeso keeps no `config.yaml`; you set up models, keys and routes in the console or through the [Platform API](../api/platform-api.md).

```bash tab="curl"
curl https://kaeso.example.com/v1/chat/completions \
  -H "Authorization: Bearer $KAESO_API_KEY" \
  -H "content-type: application/json" \
  -d '{
    "model": "claude-haiku-4-5",
    "messages": [{"role": "user", "content": "Write a haiku about gateways."}]
  }'
```

```python tab="Python"
import os
from openai import OpenAI

client = OpenAI(
    base_url="https://kaeso.example.com/v1",
    api_key=os.environ["KAESO_API_KEY"],
)

completion = client.chat.completions.create(
    model="claude-haiku-4-5",
    messages=[{"role": "user", "content": "Write a haiku about gateways."}],
)
print(completion.choices[0].message.content)
```

```ts tab="TypeScript"
import OpenAI from "openai";

const client = new OpenAI({
  baseURL: "https://kaeso.example.com/v1",
  apiKey: process.env.KAESO_API_KEY,
});

const completion = await client.chat.completions.create({
  model: "claude-haiku-4-5",
  messages: [{ role: "user", content: "Write a haiku about gateways." }],
});
console.log(completion.choices[0].message.content);
```

Apps that call LiteLLM's `/anthropic` or `/gemini` routes use Kaeso's own [Anthropic and Gemini endpoints](calling-models.md) instead, under the same address.

## Map LiteLLM's settings

### Models and routing

| LiteLLM | Kaeso |
| --- | --- |
| A `model_list` entry | A model in the project's [catalogue](../console/models-and-aliases.md) |
| `litellm_params.api_key` | A [provider key](../console/provider-keys.md) |
| `model_name` | An [alias](../console/aliases.md#create-an-alias), or the model's own name |
| Several deployments under one `model_name` | An alias with a split or a best step |
| `routing_strategy` | A split by weight, or a best step by `cost`, `latency`, `throughput` or `least_busy` |
| `fallbacks`, `context_window_fallbacks` | A step's fallback ([alias routes](../concepts/alias-routes.md#fallbacks)) |
| `num_retries` | The project's **Retries**, or a step's `retries` |
| `timeout`, `request_timeout` | A step's timeout, or the `kaeso-timeout` header |

### Keys and limits

| LiteLLM | Kaeso |
| --- | --- |
| Virtual key | An [API key](../console/api-keys.md), `sk-kso-…` |
| Master key and `/key/generate` | A key with **Platform API** checked, which calls the Platform API |
| `models` on a key | The models the key may call |
| `max_budget`, `budget_duration` | A spend budget ([limits and budgets](../console/limits-and-budgets.md)) |
| `rpm_limit`, `tpm_limit` | A request rate, a token rate |
| `duration` | The key's expiry |
| Team | A [project](../console/organizations-and-projects.md) |
| Internal user | A [member](../console/members-and-roles.md) with a role |

### Logs and features

| LiteLLM | Kaeso |
| --- | --- |
| Spend logs | The [request logs](../console/request-logs.md) and usage |
| Callbacks such as Langfuse or OpenTelemetry | [OpenTelemetry traces](../self-hosting/monitoring.md#traces) |
| Caching | The [response cache](../console/response-cache.md) |
| Guardrails | [Guardrails](../console/guardrails.md) |
| Prompt management | [Prompts](../console/prompts.md) |
| MCP gateway | The [MCP portal](../concepts/mcp-portal.md) |
| `drop_params` | No counterpart: Kaeso refuses a field it can't carry, with an error that names it ([format translation](../concepts/format-translation.md)) |

## Keep your model names

Create an alias for each `model_name` your apps send, so they keep sending it. An alias name has no spaces or `/`, so a `model_name` such as `openai/gpt-5-mini` becomes a model name instead: Kaeso takes `provider/model` for any model in the catalogue ([model names](../api/model-api.md#model-names)).

## Move one app at a time

While apps still call LiteLLM, its generic API logger can report every request to a Kaeso [LiteLLM source](../sources/litellm.md). The proxy's traffic then shows in Kaeso's request logs, usage and costs next to the apps you've moved. Point each app at Kaeso when you're ready, then remove the proxy.

## Next steps

- [Quick start](quick-start.md): Install Kaeso and connect your first provider.
- [Alias routes](../concepts/alias-routes.md): Rebuild your fallbacks and load balancing as routes.
- [Limits and budgets](../console/limits-and-budgets.md): Give keys, members and projects their budgets and rates.
- [LiteLLM](../sources/litellm.md): Count the proxy's requests in Kaeso while you move.
