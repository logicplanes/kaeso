---
title: Message Batches API
description: Run many Messages requests at half price with Anthropic's Message Batches API, within your keys and limits.
order: 5
---

A Message Batch runs many Messages requests to one Claude model within 24 hours, at half the live price. Kaeso serves Anthropic's Message Batches API, so the Anthropic SDK's batch flow works unchanged: create a batch, ask how it stands, and read its results ([batch processing](https://platform.claude.com/docs/en/build-with-claude/batch-processing)). For OpenAI's batch format, see the [Batches API](batches.md).

```bash tab="curl"
curl https://kaeso.example.com/v1/messages/batches \
  -H "x-api-key: $KAESO_API_KEY" \
  -H "anthropic-version: 2023-06-01" \
  -H "content-type: application/json" \
  -d '{
    "requests": [
      {
        "custom_id": "request-1",
        "params": {
          "model": "claude-haiku-4-5",
          "max_tokens": 1024,
          "messages": [{"role": "user", "content": "Hello"}]
        }
      }
    ]
  }'
```

```python tab="Python"
import os
from anthropic import Anthropic

client = Anthropic(base_url="https://kaeso.example.com", api_key=os.environ["KAESO_API_KEY"])

batch = client.messages.batches.create(
    requests=[
        {
            "custom_id": "request-1",
            "params": {
                "model": "claude-haiku-4-5",
                "max_tokens": 1024,
                "messages": [{"role": "user", "content": "Hello"}],
            },
        }
    ]
)
batch = client.messages.batches.retrieve(batch.id)
if batch.processing_status == "ended":
    for line in client.messages.batches.results(batch.id):
        print(line.custom_id, line.result.type)
```

```typescript tab="TypeScript"
import Anthropic from "@anthropic-ai/sdk";

const client = new Anthropic({
  baseURL: "https://kaeso.example.com",
  apiKey: process.env.KAESO_API_KEY,
});

let batch = await client.messages.batches.create({
  requests: [
    {
      custom_id: "request-1",
      params: {
        model: "claude-haiku-4-5",
        max_tokens: 1024,
        messages: [{ role: "user", content: "Hello" }],
      },
    },
  ],
});
batch = await client.messages.batches.retrieve(batch.id);
if (batch.processing_status === "ended") {
  for await (const line of await client.messages.batches.results(batch.id)) {
    console.log(line.custom_id, line.result.type);
  }
}
```

## Which models

A Message Batch runs at Anthropic, with the project's Anthropic key, at half the live price. Every request of a batch names the same model, and that model is one of Anthropic's. Kaeso doesn't translate batches between formats yet, so a model of another provider is refused.

## Endpoints

| Method and path | What it does |
| --- | --- |
| `POST /v1/messages/batches` | Creates a batch from `requests`, each a `custom_id` and the `params` of a Messages request |
| `GET /v1/messages/batches` | Lists the project's Message Batches, newest first (`limit`, `after_id`) |
| `GET /v1/messages/batches/{message_batch_id}` | Reads a batch, asking Anthropic how it stands |
| `POST /v1/messages/batches/{message_batch_id}/cancel` | Cancels a batch |
| `GET /v1/messages/batches/{message_batch_id}/results` | Reads an ended batch's results as JSONL, one line per request |

A batch has a Kaeso id (`msgbatch_…`), and its `results_url` points at Kaeso. It answers only to keys of the project that made it; for any other key it doesn't exist. It stays at Anthropic under the provider key that made it: once the project uses another key for Anthropic, Kaeso can't reach it.

The list pages forward only: `before_id` answers 400. Kaeso doesn't serve deleting a batch.

## What Kaeso checks

Kaeso reads every request as `/v1/messages` reads a live one, before anything reaches Anthropic:

- Every request has a `custom_id` of its own, 1 to 64 letters, digits, `_` or `-`, and `params` that are a valid Messages request without `stream`.
- The model is resolved like a live request's, by its name, `provider/model` or id, and the key must be allowed it. An alias is refused: a batch names one model.
- The model takes what each request asks of it, such as tools or thinking.
- The project's Anthropic key is an API key.

A request that breaks a rule refuses the whole batch and names the request, such as `requests.3.params.max_tokens`. Kaeso writes every request again for Anthropic, with the model as Anthropic names it, so a model whose **Provider model ID** differs runs under that id. The body must fit the model API's body limit (`body_limits.model_api`).

## Costs, limits and logs

- Creating a batch counts as one request against the key's rates. Its requests don't count against per-minute rates. Creating a batch checks and holds its worst-case tokens and half-price spend against hard token and spend budgets until the batch ends, and refuses features a spend budget can't price.
- When a batch ends, Kaeso reads its results once and records each request that ran as a request of the batch's model, with Anthropic's usage at half the live price. The [request log](../console/request-logs.md) has one entry for each, with its cost and its `custom_id` as the provider's request id.
- A request Anthropic failed is recorded with its status and no usage. A request that was canceled or expired never ran and is not recorded.
- Kaeso asks Anthropic about open batches every five minutes, and whenever an app asks for a batch or its results.
