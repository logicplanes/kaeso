---
title: Prompts in requests
description: Fill a prompt from the project's library into a model request by its name, with a version or label and its variables.
order: 1
---

A project keeps its prompts on the console's **Prompts** page, in versions ([prompts](../console/prompts.md)). An app names a prompt in a model request instead of sending its text, and Kaeso fills in the version the request asks for. Changing what apps get then takes a new version and a moved label, not a deploy.

```bash tab="curl"
curl https://kaeso.example.com/v1/chat/completions \
  -H "Authorization: Bearer $KAESO_API_KEY" \
  -H "content-type: application/json" \
  -H "kaeso-prompt: support-reply" \
  -H 'kaeso-prompt-variables: {"company": "Acme"}' \
  -d '{
    "model": "claude-haiku-4-5",
    "messages": [{"role": "user", "content": "Where is my parcel?"}]
  }'
```

```python tab="Python"
import json
import os
from openai import OpenAI

client = OpenAI(
    base_url="https://kaeso.example.com/v1",
    api_key=os.environ["KAESO_API_KEY"],
)

reply = client.chat.completions.create(
    model="claude-haiku-4-5",
    messages=[{"role": "user", "content": "Where is my parcel?"}],
    extra_headers={
        "kaeso-prompt": "support-reply",
        "kaeso-prompt-variables": json.dumps({"company": "Acme"}),
    },
)
print(reply.choices[0].message.content)
```

```ts tab="TypeScript"
import OpenAI from "openai";

const client = new OpenAI({
  baseURL: "https://kaeso.example.com/v1",
  apiKey: process.env.KAESO_API_KEY,
});

const reply = await client.chat.completions.create(
  {
    model: "claude-haiku-4-5",
    messages: [{ role: "user", content: "Where is my parcel?" }],
  },
  {
    headers: {
      "kaeso-prompt": "support-reply",
      "kaeso-prompt-variables": JSON.stringify({ company: "Acme" }),
    },
  },
);
console.log(reply.choices[0].message.content);
```

The headers work in every format: Chat Completions, Responses, Anthropic Messages and Gemini, also with the Anthropic and Google Gen AI SDKs. Any key of the project that may call models may use the project's prompts.

## Name a version

`kaeso-prompt` takes the prompt's name, or its id `prompt_…`, and optionally a version after `@`:

| Header value | Version |
| --- | --- |
| `support-reply` | The one labelled `production` |
| `support-reply@3` | Version 3, which never changes |
| `support-reply@staging` | The one labelled `staging` |
| `support-reply@latest` | The newest |

A request that names no version needs a `production` label; without one, Kaeso refuses it. Moving a label changes what the next request gets, on every gateway of the install at once.

## Variables

A prompt's text may hold variables written as `{{name}}`. `kaeso-prompt-variables` gives their values as a JSON object of strings. A variable with a default in the version may be left out. Header values carry ASCII only, so write other characters as `\u` escapes; Python's `json.dumps` does that by itself.

Kaeso replaces the variables in one pass, in text only. A value that holds `{{…}}` stays as written, so values from people can't reach other variables.

## OpenAI Responses

A Responses request can name the prompt in its `prompt` field instead, as OpenAI's prompts do:

```python tab="Python"
reply = client.responses.create(
    prompt={
        "id": "support-reply",
        "version": "staging",
        "variables": {"company": "Acme"},
    },
    input="Where is my parcel?",
)
```

```ts tab="TypeScript"
const reply = await client.responses.create({
  prompt: { id: "support-reply", version: "staging", variables: { company: "Acme" } },
  input: "Where is my parcel?",
});
```

When `id` is the name or id of one of the project's prompts, Kaeso fills it in and leaves `prompt` out of what it sends. `version` is a number or a label, and leaving it out means `production`. The request may leave out `model`, and then gets the model the version names. Any other `id`, such as OpenAI's own `pmpt_…`, goes to the provider as before. Naming a prompt in both `prompt` and `kaeso-prompt` is refused.

## How Kaeso fills it in

Kaeso fills the prompt into the decoded request before anything else reads it. The model choice, [guardrails](../console/guardrails.md), [limits](../console/limits-and-budgets.md), the [response cache](../console/response-cache.md) and the cost all see the filled-in request.

- The version's system messages go before the request's own system text, and its other messages before the request's messages.
- The request's own settings win. The version's temperature, top P, maximum output tokens and reasoning effort count where the request sets none.
- The version's model counts only for a Responses request without `model`.
- Prompts hold text only. Images and files belong in the request.

The [request log](../console/request-logs.md) keeps the request as the app sent it, and names the prompt and version beside it. Its **Prompt** filter finds a prompt's requests, and the export has the columns `prompt` and `prompt_version`.

Prompts fill in requests that generate text, and their token counts. Batches and realtime sessions don't take them.

## Errors

Kaeso refuses these requests with status 400 in the app's format, before anything reaches the provider. `param` names the header or field.

| Problem | `param` |
| --- | --- |
| `kaeso-prompt` isn't a name, `name@3` or `name@label` | `kaeso-prompt` |
| No prompt of the project has that name, or it is archived | `kaeso-prompt` |
| The version or label doesn't exist, or the prompt has no versions | `kaeso-prompt` or `prompt.version` |
| The variables aren't a JSON object of strings | `kaeso-prompt-variables` or `prompt.variables` |
| A variable without a default gets no value | `kaeso-prompt-variables.<name>` or `prompt.variables.<name>` |
| A value names a variable the version doesn't have | `kaeso-prompt-variables.<name>` or `prompt.variables.<name>` |
| A value is longer than 64 KiB | `kaeso-prompt-variables.<name>` or `prompt.variables.<name>` |
| `kaeso-prompt-variables` without `kaeso-prompt` | `kaeso-prompt-variables` |
| A prompt on a request that generates no text, such as embeddings | `kaeso-prompt` |

## Next steps

- [Prompts](../console/prompts.md): Add prompts and versions, move labels, and compare how versions do.
- [Model API](model-api.md): Look up endpoints, headers and model names.
- [Request logs](../console/request-logs.md): Find a prompt's requests and score them.
