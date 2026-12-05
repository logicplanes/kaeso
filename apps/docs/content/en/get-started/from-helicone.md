---
title: Move from Helicone
description: Switch apps from Helicone's gateway to Kaeso, and find the counterpart of each Helicone header.
order: 5
---

Apps that call Helicone's AI Gateway or its proxy switch to Kaeso with a new base URL and a Kaeso API key. Helicone's headers map to Kaeso's own headers and project settings. Helicone's services have been in maintenance mode since Mintlify acquired it in March 2026 ([Helicone's announcement](https://web.archive.org/web/20260304080716/https://www.helicone.ai/blog/joining-mintlify)).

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

Remove `Helicone-Auth` and the other `Helicone-` headers from the client. The Kaeso key goes where the provider key or the Helicone key went.

## Map Helicone's headers

### Requests

| Helicone | Kaeso |
| --- | --- |
| Helicone API key or `Helicone-Auth` | A Kaeso [API key](../console/api-keys.md) as the bearer token |
| Provider keys stored in Helicone | [Provider keys](../console/provider-keys.md) of the organization |
| `gpt-5-mini/openai`, one provider only | `openai/gpt-5-mini` ([model names](../api/model-api.md#model-names)) |
| A comma-separated list of models as fallbacks | An alias with fallbacks ([alias routes](../concepts/alias-routes.md#fallbacks)) |
| `Helicone-Retry-Enabled` | The project's **Retries**, or a step's `retries` |
| `Helicone-RateLimit-Policy` | Rates and budgets on keys, members and projects ([limits and budgets](../console/limits-and-budgets.md)) |
| `Helicone-Cache-Enabled`, `Cache-Control` | The [response cache](../console/response-cache.md), with `Cache-Control` per request |
| `prompt_id` and `inputs` | `kaeso-prompt` and `kaeso-prompt-variables` ([prompts in requests](../api/prompts.md)) |

### Logs

| Helicone | Kaeso |
| --- | --- |
| `Helicone-Property-<Name>` | The `kaeso-tags` header, up to 10 tags such as `checkout` |
| `Helicone-Session-Id` | A tag such as `session:4f2a` |
| `Helicone-User-Id` | A key per member or service account |
| `Helicone-Omit-Request`, `Helicone-Omit-Response` | `kaeso-log-content: off`, for both |
| `Helicone-Id` in the reply | `kaeso-request-id` |
| Feedback and scores | `POST /v1/feedback` ([feedback scores](../api/model-api.md#feedback-scores)) |
| Exports to other tools | [OpenTelemetry traces](../self-hosting/monitoring.md#traces) |

Kaeso's tags are values, not names with values. A tag has 1 to 64 lowercase letters, digits, `.`, `_`, `:` and `-`, so `team:checkout` stands in for `Helicone-Property-Team: checkout`. Kaeso refuses a request with any other tag with 400.

## Move apps that log without the proxy

Apps that send their logs to Helicone asynchronously, without its proxy, can report to a Kaeso [source](../sources/index.md) instead. An OpenTelemetry source takes GenAI spans and events ([OpenTelemetry source](../sources/opentelemetry.md)). The requests then count in the project's logs, usage and costs, though Kaeso can't route or limit them.

## Next steps

- [Quick start](quick-start.md): Install Kaeso and connect your first provider.
- [Alias routes](../concepts/alias-routes.md): Rebuild Helicone's fallbacks as routes.
- [Request logs](../console/request-logs.md): Find requests by key, model, tag or status.
- [Model API](../api/model-api.md): Look up every header Kaeso reads and sends.
