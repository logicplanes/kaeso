---
title: Costs, headers and feedback
description: What Kaeso adds to every reply, its cost and its headers, and how apps score a reply afterwards.
order: 2
---

Besides the model's answer, every reply carries what Kaeso adds: what it cost, where it went and how it was handled. Apps can score a reply afterwards with a feedback score.

## Cost in replies

A reply's usage object says what the request cost, so coding tools, SDKs and evaluation tools show what Kaeso charged instead of pricing the tokens themselves. Chat Completions and Responses carry it as `usage.cost`, as OpenRouter does, the Messages API in `usage` and Gemini's API in `usageMetadata`.

A stream says it once, in the usage it ends with: the Chat Completions chunk that `stream_options.include_usage` asks for, `response.completed`, `message_delta`, or Gemini's last chunk. With `stream_options.continuous_usage_stats`, the usage on each chunk has no cost, and the usage chunk at the end has it. A stream whose request names further models leaves the cost out, unless the provider says beforehand which one answers: that shows only at its end. The request log has it.

| Member | Value |
| --- | --- |
| `cost` | The amount in USD as a number, as the request log entry says it; `0` for a response cache hit |
| `cost_partial` | `true` when a part of the request had no price, so `cost` is less than the whole cost; absent otherwise |
| `cost_currency`, `cost_in_currency` | The organization's currency and the amount in it at today's rate, when the currency isn't USD ([currencies](../concepts/currencies.md)) |

Gemini's API spells the last three `costPartial`, `costCurrency` and `costInCurrency`. There is no `cost` when the model has no price at all. When the provider reports no usage, Kaeso estimates the tokens. A reply that isn't streamed then says the estimate's cost; a stream says none, as Kaeso estimates only after it ends. Embeddings, images, audio, reranking and decisions say their cost in the `kaeso-cost` header only. A [Realtime session](realtime.md) says it in neither: its events carry no cost, and its request log entry has it.

The playground and keys whose owner holds `costs.view` in the project get these members; other keys get none. The cost members a provider wrote into its own usage never reach the app as written: Kaeso writes its own, which for OpenRouter is what OpenRouter said it charged ([provider notes](../concepts/provider-notes.md)). The OpenAI and Anthropic SDKs keep the members as extra fields, such as `usage.cost` in Python. Google's Gen AI SDK leaves out members its types don't define; there, the raw body and the `kaeso-cost` header say the cost.

Every project has these members on. A project whose apps refuse members their provider's API doesn't define turns them off with **Cost in replies** in its settings ([project settings](../console/organizations-and-projects.md#change-project-settings)). The `kaeso-cost` header and the request log stay.

## Response headers

#### `kaeso-request-id`

The request's id, `req_…`, on every answer. The request log shows the same id.

#### `kaeso-upstream-request-id`

The id the provider gave its answer (its `request-id`, `x-request-id`, or Cloudflare AI Gateway's `cf-aig-log-id`), for its support. On replies and on errors the provider answered, from the route step that answered; absent on a response cache hit, before any provider answered, and when the provider sent none. The request log shows it as **Upstream request**.

#### `kaeso-cost`

What a reply that isn't streamed cost, as its request log entry will say, at the project's [own price](../concepts/currencies.md#project-prices) where it set one: the amount in USD, `0` for a response cache hit, or `unknown` when the model has no price for what it made. Only when the key's owner holds `costs.view` in the project; not on the start of a video job or an image generation, which are billed when they end.

#### `kaeso-provider`

The provider that served the request, such as `anthropic`, once the model is known, errors included.

#### `kaeso-model`

The provider's model id, once the model is known, errors included.

#### `kaeso-left-out`

What Kaeso left out because the model has no equivalent, as the request names it, such as `tools[1], text.verbosity`, `temperature` for a model that takes only its default, and also `top_p` and `top_k` when that model is Claude, such as Claude Opus 4.7 and later, or `messages[4].output_config.effort` for the effort of a system message; `frequency_penalty` at `0` for a model whose format has no penalties; `messages[1].name` for a Chat Completions message's participant name; `seed` for a model served through OpenAI Responses; Codex's `service_tier` for a model that isn't; `top_k` or a Gemini app's `generationConfig.topK` for a model without top-k; an item of the conversation by its type and id, such as `web_search_call ws_67c9…`. Of the items and messages of a conversation, which comes along with every turn, both this header and `kaeso-adapted` name the first three of a kind and count the rest, such as `agent message (9 more)`. Neither header grows beyond 1 KiB, because proxies take only a few KiB for all headers of a reply: a longer one names fewer and counts more, such as `agent message (12)`, and ends in a count of the rest, such as `37 more`. A comma in an id, and any character a header can't hold, is written as `_`. Only on answers that left something out ([tools left out](../development/kpp/cross-format.md#tools-left-out), [models without effort levels](../development/kpp/reasoning.md#models-without-effort-levels), [neutral values](../development/kpp/sampling.md#neutral-values), [top K](../development/kpp/sampling.md#top-k)).

#### `kaeso-adapted`

The tools whose parameter schema Kaeso merged into one object because the model takes no union at its root, by their path in the request, such as `tools[0].tools[3]`. The model sees the variants in the tool's description, and its calls reach the app unchanged. Also the tool calls in the conversation whose arguments Kaeso turned into an object for a model that takes only objects, as `tool call` and the call's id, such as `tool call call_abc`. And `max_uses` or `max_tool_calls` when Kaeso capped a web search the app sent without a cap because a spend budget applies ([a web search without a cap](../concepts/limits.md#a-web-search-without-a-cap)).

Also the tool results whose images and files Kaeso moved into the next user message for a Chat Completions model, as `tool result` and the call's id, such as `tool result call_abc`. Also an Anthropic app's `metadata.user_id` that Kaeso sent as its SHA-256 hash because the provider takes a shorter end-user id, such as OpenAI's 128 characters. Also an output limit above the model's own in a request from another format, which Kaeso lowered to the model's maximum, by the app's field, such as `max_tokens`.

Also the output limit of a request to a ChatGPT plan, whose route refuses it: Kaeso ends the reply itself once its estimated output reaches the limit, with the format's stop reason for it, such as `max_tokens`, by the app's field. Also the stop sequences and an output limit below 16 tokens of a request from another format to a model served through OpenAI Responses: Kaeso ends the reply itself at the first stop sequence or at the limit, by the app's field, such as `stop` ([OpenAI Responses in the gateway](../development/kpp/sampling.md#openai-responses-in-the-gateway)). Also thinking turned off for a model that always reasons, which gets its lowest effort level instead, by the app's field, such as `thinking`.

Also an effort the model doesn't list, which becomes the nearest level it lists, by the app's field, such as `output_config.effort`, and adaptive thinking for a Claude model without it, which becomes `enabled` thinking with a budget, as `thinking`. Also a thinking budget for Claude Opus 4.7 and later, which refuse budgets, which becomes adaptive thinking with the budget's effort, as `thinking`, or `generationConfig.thinkingConfig` for a Gemini app. Also the `tool_addition` and `tool_removal` blocks of an Anthropic app's system messages, whose tool changes Kaeso applied to the tool list a model in another format got, by the block's path, such as `messages[4].blocks[1]`.

Also a tool whose parameter schema holds a `pattern` Kaeso rewrote for a provider that compiles patterns, by its path, such as `tools[2]`. Also JSON mode for a model in a format without it, such as Claude, which Kaeso asks for in a sentence at the end of the system prompt, by the app's field, such as `response_format`. Also `count_estimated` on a token count Kaeso estimated because the model's provider can't count ([token counts](../concepts/providers.md)).

Also an output schema Kaeso rewrote into the subset Claude takes, or whose description or `strict: false` it took into the schema for Claude or Gemini, by the app's field, such as `response_format`, and a strict tool whose schema it rewrote for Claude, by its path ([requests from other dialects](../development/kpp/anthropic-messages.md#requests-from-other-dialects)). Only on answers that adapted a tool, a call, a result, a tool change, the end user's id, the output limit, the output format or the effort, or estimated a count ([structured output](../development/kpp/cross-format.md#structured-output), [models that always reason](../development/kpp/reasoning.md#models-that-always-reason), [union tool schemas](../development/kpp/cross-format.md#union-tool-schemas), [tool call arguments](../development/kpp/cross-format.md#tool-call-arguments), [media in tool results](../development/kpp/media.md#media-in-tool-results), [inline tools](../development/kpp/cross-format.md#inline-tools), [provider profiles](../development/kpp/openai-chat-providers.md#provider-profiles)).

#### `kaeso-route`

Every step of an alias's route the request reached, in order, as a structured-field list ([RFC 9651](https://www.rfc-editor.org/rfc/rfc9651)): the step's path, its `model` as `provider/model`, its `status` (the provider's, or the one Kaeso gives a failure of its own: 502 when the provider can't be reached or refuses Kaeso's key, 504 when it doesn't answer in time), and `dur`, its time in milliseconds, when it failed. The answer itself can carry another status in the app's format, such as 503 for Anthropic's 529 to an OpenAI app. `tries` counts how many times the step sent the request, its retries and the project's keys of the provider it tried included, when more than once.

A step the key may not use carries `skipped` and no model; a step skipped because it failed moments ago carries `skipped` and its model. A best step's entry carries `by`, the `branch` it tried first and each branch's number as `b0`, `b1`, … ([best](../concepts/alias-routes.md#best)). A classify step's entry carries `classify`, its decision `model`, the `label` it gave or `else`, `p`, the label's probability in percent, `cached` for a label an earlier request got, `else` with the reason a request took `else` without a label, such as `timeout`, and `dur`, how long the request waited for the label ([classify](../concepts/alias-routes.md#classify)). Such as `"route";model="anthropic/claude-sonnet-5-5";status=529;dur=1204, "route.fallback";model="openai/gpt-5";status=200`.

Only on answers to an alias ([alias routes](../concepts/alias-routes.md#what-apps-and-logs-see)).

#### `kaeso-limits`

How much of each rate and hard budget that applies is left, as a structured-field list: the limit's level (`org`, `project`, `member`, `key`, `group` or `group_each`), what it counts (`requests`, `tokens`, `input_tokens`, `output_tokens`, `cached_tokens`, `spend` or `tool_calls`) and its window (`minute`, `hour`, `day`, `week`, `month`, `total`, or a rolling one's length such as `24h` or `7d`), such as `"key.requests.minute"`, with `model` when the limit names models and `provider` when it names providers, `limit`, `remaining` and `reset` in seconds: until the window resets, or for a rolling one until its oldest use leaves (none for a total budget). Spend is a USD string. `remaining` is before this request, except that a request rate already counts it.

Only when the key's owner may see the project's limits (`limits.view`), spend only with `costs.view`; a 429 from Kaeso carries the limit that refused it with `remaining=0` ([limits and budgets](../console/limits-and-budgets.md#what-an-app-sees)).

#### Rate limit headers

The same limits as `kaeso-limits`, in the headers each API format has for its own limits, for apps and coding tools that read them. Each comes from the limit with the fewest left of those that count it, and says what is left after this request, as the providers' headers do:

- Anthropic Messages: `anthropic-ratelimit-requests-limit`, `-remaining` and `-reset`, and the same for `tokens`, `input-tokens` and `output-tokens`, with the reset as an RFC 3339 time.
- OpenAI formats: `x-ratelimit-limit-requests`, `x-ratelimit-remaining-requests` and `x-ratelimit-reset-requests`, and the same for `tokens`, with the reset as a duration such as `17s` or `6m0s`.
- OpenAI Responses also: `x-codex-primary-used-percent`, `-window-minutes` and `-reset-at` for the most used budget, and `x-codex-secondary-*` for the most used rate, which Codex shows below its prompt and warns about at 75, 90 and 95 %. A window is in minutes, a month as 30 days.

A refusal that a retry can't pass, such as a used-up budget, reaches Codex 0.178 and later as `usage_limit_reached` with the code `spend_limit_reached`, so Codex shows Kaeso's message instead of its own. Kaeso knows Codex by its user agent. Other apps get OpenAI's `insufficient_quota`. Gemini has no such headers. Sent with the same rights as `kaeso-limits`.

#### `x-codex-turn-state`

The turn state OpenAI gave a request on a [ChatGPT account](../console/provider-keys.md#sign-in-with-a-chatgpt-account), sealed by Kaeso. An app that sends it back unchanged with the later requests of the same turn, as Codex does, helps OpenAI find the turn's cached input. It counts only for the same Kaeso key and the same account; anything else in this header is left out. Only on replies in the OpenAI Responses format.

#### `kaeso-cache`

`hit` when the [response cache](../console/response-cache.md) answered, `miss` when the request went to the provider, `bypass` when it couldn't be cached or the app sent `Cache-Control: no-store`. Only in projects with the cache on.

#### `age`

The seconds since the cached reply was stored. Only on `kaeso-cache: hit`.

#### `kaeso-guardrails`

One item per [guardrail](../console/guardrails.md#what-apps-see) that checked the request or the reply: its name, `phase`, `action`, `category`, `failure` and `dur` in milliseconds. Only in projects whose requests pass guardrails.

#### `Deprecation`

Sent with `Sunset` and `Link`. The deprecation day, the shutdown day, and links to the replacement and the provider's announcement. Only for a model its provider retires ([model lifecycle](../concepts/model-lifecycle.md#replies-carry-the-dates)).

#### `server-timing`

`upload;dur=…`, the time in milliseconds the app took to send the request body. Then `kaeso;dur=…`, Kaeso's own time in milliseconds before it called the provider, or until it answered when the request didn't reach one, without the upload and without the time an alias's failed steps waited for their providers. Then `upstream;dur=…`, the provider's time to its first byte, once known. A stream sends it with its headers, so the time Kaeso spends translating the stream is only in the [request log](../console/request-logs.md#read-a-request).

## Feedback scores

An app tells Kaeso how good a reply was with `POST /v1/feedback`, naming the request by the id in its `kaeso-request-id` header. Any key of the project that may call models can score any request of the project, the Playground's and reported ones included. With the OpenAI SDK:

```bash tab="curl"
curl https://kaeso.example.com/v1/feedback \
  -H "Authorization: Bearer $KAESO_API_KEY" \
  -H "content-type: application/json" \
  -d '{
    "request_id": "req_01m7h88803ep3sk3rt84ynzy2c",
    "name": "helpful",
    "score": true,
    "comment": "Solved it on the first try.",
    "user": "customer-481"
  }'
```

```python tab="Python"
import os
from openai import OpenAI

client = OpenAI(
    base_url="https://kaeso.example.com/v1",
    api_key=os.environ["KAESO_API_KEY"],
)

raw = client.chat.completions.with_raw_response.create(
    model="claude-haiku-4-5",
    messages=[{"role": "user", "content": "Write a haiku about gateways."}],
)
client.post(
    "/feedback",
    body={"request_id": raw.headers["kaeso-request-id"], "name": "helpful", "score": True},
    cast_to=object,
)
```

```ts tab="TypeScript"
import OpenAI from "openai";

const client = new OpenAI({
  baseURL: "https://kaeso.example.com/v1",
  apiKey: process.env.KAESO_API_KEY,
});

const { response } = await client.chat.completions
  .create({
    model: "claude-haiku-4-5",
    messages: [{ role: "user", content: "Write a haiku about gateways." }],
  })
  .withResponse();
await client.post("/feedback", {
  body: { request_id: response.headers.get("kaeso-request-id"), name: "helpful", score: true },
});
```

With the Anthropic SDK, whose base URL has no `/v1`:

```python tab="Python"
import os
from anthropic import Anthropic

client = Anthropic(
    base_url="https://kaeso.example.com",
    api_key=os.environ["KAESO_API_KEY"],
)

raw = client.messages.with_raw_response.create(
    model="claude-haiku-4-5",
    max_tokens=200,
    messages=[{"role": "user", "content": "Write a haiku about gateways."}],
)
client.post(
    "/v1/feedback",
    body={"request_id": raw.headers["kaeso-request-id"], "name": "accuracy", "score": 0.8},
    cast_to=object,
)
```

```ts tab="TypeScript"
import Anthropic from "@anthropic-ai/sdk";

const client = new Anthropic({
  baseURL: "https://kaeso.example.com",
  apiKey: process.env.KAESO_API_KEY,
});

const { response } = await client.messages
  .create({
    model: "claude-haiku-4-5",
    max_tokens: 200,
    messages: [{ role: "user", content: "Write a haiku about gateways." }],
  })
  .withResponse();
await client.post("/v1/feedback", {
  body: { request_id: response.headers.get("kaeso-request-id"), name: "accuracy", score: 0.8 },
});
```

| Field | Value |
| --- | --- |
| `request_id` | The request's id, `req_…`. It must be a request of the key's project |
| `score` | A number from 0 to 1, or `true` or `false`, which count as 1 and 0 |
| `name` | Optional. The score's name: 1 to 64 lowercase letters, digits, `.`, `_`, `:` and `-`; `score` when left out |
| `comment` | Optional. At most 2,000 characters |
| `user` | Optional. Your own name for the person who gave the score, at most 256 characters |

A request holds one score per name, so sending a name again replaces that score, and sending the same score twice changes nothing. Kaeso answers with the stored score: `request_id`, `name`, `score`, `kind` (`number` or `boolean`) and `updated_at`. The call isn't a model request: it costs nothing and counts against no limit.

Errors come in OpenAI's format. A body Kaeso can't take gets status 400, with the field in `param`. A request that isn't in the key's project gets status 404.

Kaeso finds a request once its reply has ended. On an install with several gateways, a request can take a second longer to reach the log. A 404 for a request from the last 10 minutes therefore carries `x-should-retry: true` and `retry-after: 1`, and the OpenAI and Anthropic SDKs try again by themselves.

The [request log](../console/request-logs.md#score-a-request) shows, filters and exports the scores, and keeps them exactly as long as their request. Anyone who may see the log's metadata sees the scores and the `user` label; comments need the right to see content. Kaeso keeps comments even in a project that logs no content, so leave personal data out of them.
