---
title: Request flow
description: Follow a model request through the gateway, and learn which error it gets and what it is charged.
order: 2
---

Every model request passes the same checks in the same order. Knowing them tells you which error a request gets, and when it is charged.

```mermaid
sequenceDiagram
  accTitle: Request flow
  accDescr: The app sends a request to the gateway. The gateway checks the key, reads the request, resolves the model, asks the project's guardrails, checks the limits and picks the provider key, and each check can refuse the request with the statuses shown. It sends the translated request to the provider, asks the guardrails that check replies, returns the translated reply to the app, and then charges usage and logs the request.
  participant App as Your app
  participant Gateway
  participant Provider
  App->>Gateway: Request
  Note over Gateway: Check the key<br>401, 403 or 429
  Note over Gateway: Read the request<br>400, 413, 415, 503 or 529
  Note over Gateway: Resolve the model<br>400, 404 or 410
  Note over Gateway: Ask the guardrails<br>400, 429 or 503
  Note over Gateway: Check the limits<br>403, 429, 503 or 529
  Note over Gateway: Pick the provider key<br>502
  Gateway->>Provider: Translated request
  Note over Gateway,Provider: Timeout 504<br>Unreachable 502
  Provider-->>Gateway: Reply
  Note over Gateway: Ask the reply guardrails<br>400 or 503
  Gateway-->>App: Translated reply
  Note over Gateway: Charge usage and log
```

Kaeso translates every request rather than passing it through, and sends it once, unless the project or an alias step lets it try the model again after a short-lived failure ([alias routes](alias-routes.md#fallbacks)). When a step refuses a request, the app gets the error in its own format, with a status the diagram shows under that step.

## The key

The gateway reads the API key from `x-api-key`, `x-goog-api-key` or `xi-api-key`, or else from `Authorization: Bearer`. The key decides the project, and acts there with the rights of its member or service account.

The key must be able to call models, and its owner needs the right `api.request`. An organization's platform keys never call models. After too many requests with unknown keys from one address, that address gets 429 for a while.

## The request

A request body may be up to `KAESO_BODY_LIMITS_MODEL_API`, 32 MiB by default. Kaeso answers a larger one with 413. A body sent compressed with `gzip` or `zstd` counts at its decoded size, and any other `Content-Encoding` gets 415 ([request bodies](../api/model-api.md#request-bodies)).

KPP counts what the body holds before it decodes anything. A request gets 400 when it holds any of these:

- more than 100,000 messages or input items;
- more than 10,000 content blocks in one message;
- more than 10,000 tools;
- more than 2,048 embedding inputs;
- objects and arrays nested more than 127 levels deep.

Kaeso then estimates the memory the request takes while it's translated. The estimate comes from its body as received and from its messages, blocks and tools. Once the request is decoded, Kaeso counts only what decoding kept.

While the translations in progress already use `KAESO_BODY_LIMITS_IN_FLIGHT`, 512 MiB by default, or the key already holds a quarter of it, the request waits. After 10 seconds it gets 503 with `Retry-After: 10`, or 529 in the Anthropic format. A body sent with `gzip` or `zstd` is decompressed only while it holds memory for what it may decompress to, because a few kilobytes can decompress to the whole body limit, and it is never kept decompressed while its request waits; all of its waits together take at most those 10 seconds.

KPP then decodes the request from the app's format, such as Chat Completions or Messages, into its canonical format. Kaeso refuses a request it can't read here. It also refuses one that asks for something Kaeso never sends to a provider, such as more than one choice or stored Responses state.

## The model

Kaeso looks the model name up in the project's catalogue: first as an alias, then as `provider/model`, then as the model's own id, and last as an alias's name spelled out, such as `Opus 5.5` for `opus-5.5` ([names as apps show them](../console/aliases.md#names-as-apps-show-them)). A name that isn't there gets 404. An id that several providers serve in the project gets 400, so name it as `provider/model`. An alias's route chooses the model, and when that model fails, the checks from here on run again for its fallback ([alias routes](alias-routes.md)).

If the member or the key may not use the model, the request also gets 404. The message is the same as for an unknown name, so a key can't learn which other models the project has. A model its provider has retired gets 410, with the day of its shutdown and the replacement; in an alias, the route falls back to its next step ([model lifecycle](model-lifecycle.md#after-the-shutdown)).

The same holds for every further model the request names for its provider to use: a gateway's fallbacks, such as OpenRouter's `models` or Vercel's `providerOptions.gateway.models`, Claude's `fallbacks`, and the `model` of a tool or plugin the provider runs. Each must be in the project's catalogue and open to the member and the key; the 404 names the field, and an admin can add the model. A name neither the project nor KPMR knows gets 404 when the member or the key has a list of models and 403 under a spend budget, which has no price for it; it passes otherwise. So does a set of models the provider chooses, such as Claude's `fallbacks: "default"` or OpenRouter's `preset`, which gets 400 instead of the 404. When a further model answers, the request counts and costs as that model.

The catalogue entry says what the model can do. Kaeso answers 400 when a request needs something the model lacks:

- images, PDFs, tools, a JSON schema, or `enabled` thinking or a thinking budget;
- an effort level Kaeso doesn't know;
- a forced tool choice (`required`, `any` or a named tool) for a model that takes none, such as Claude Fable 5.1, Opus 5.5 and Sonnet 5.5;
- embeddings from a generation model, or text from an embeddings model;
- decisions from a generation model, or text from a model that only makes decisions ([Decisions API](../api/decisions.md#what-is-refused)).

A model without effort levels, or one on Amazon Bedrock that answers through Converse, gets no effort instead, a model that doesn't reason no adaptive thinking, and a model that takes only the default temperature no temperature. Claude Opus 4.7 and later also get no `top_p` or `top_k`. The reply's `kaeso-left-out` header names what Kaeso left out. In an alias route, an effort Kaeso can't send through Converse moves the request on instead while a later model takes it ([fallbacks](alias-routes.md#fallbacks)). An effort the model doesn't list becomes the nearest level it lists, and adaptive thinking for a Claude model without it becomes `enabled` thinking with a budget. A thinking budget for Claude Opus 4.7 and later becomes adaptive thinking instead. The reply's `kaeso-adapted` header names those ([models without effort levels](../development/kpp/reasoning.md#models-without-effort-levels)).

A request in an OpenAI format for a Claude model needs no output limit: Kaeso sends the model's own maximum. A Messages request without `max_tokens` gets 400, as it would from Anthropic. A request from another format that asks for more output than the model can write gets the model's maximum instead, and the reply's `kaeso-adapted` header names the field, such as `max_tokens`. Claude Code, for one, asks every model it doesn't know for 32,000 tokens.

## Guardrails

When the project uses [guardrails](../console/guardrails.md), Kaeso asks them about a request that carries text once, in their order, before the response cache and the first step of an alias route. A caller already over one of its request rates gets 429 first, without the guardrails being asked. A guardrail that blocks gets the app 400, and one that fails while it refuses requests on failure gets it 503; neither request reaches a provider, falls back or costs anything. A replacement goes on to the next guardrail and then to the provider. Guardrails that check replies see the reply before Kaeso writes it for the app, and a streamed one only when they hold streams.

## Limits

Kaeso checks every limit that applies in one step: the rates and budgets of the key, its member and the project, for all models or for this one.

| Situation | Result |
| --- | --- |
| Over a rate | 429 with `Retry-After` |
| Over a hard budget | 429. The message says when the budget resets |
| Under a spend budget, with a feature it can't price | 403, naming the feature ([features a spend budget can't price](limits.md#features-a-spend-budget-cant-price)) |
| Over a soft budget | The request passes. Soft budgets only alert |
| Valkey unreachable | 503 with `Retry-After: 5` (529 in the Anthropic format) for a request under a hard budget, logged as `overloaded`. Every other request passes unchecked |
| The project's limits can't be loaded | 503 for every request, since Kaeso can't tell which limits apply |

Apps in the OpenAI formats get these 503 answers as 500, which their SDKs retry. [Limits and budgets](../console/limits-and-budgets.md) explains how to set limits.

## The provider key

Kaeso uses the provider keys assigned to the project for the model's provider, or else the organization's default for that provider. Without either, the request gets 502, like a refused provider key, and the message asks for an organization admin. With several assigned keys, the ones with the lowest priority number go first. Among them, each caller keeps one key, drawn by the keys' weights. A key that is refused, out of credit or rate limited gives way to the next ([choose which key a project uses](../console/provider-keys.md#choose-which-key-a-project-uses)). Kaeso decrypts the key with the master key and keeps it in memory, reading it again at least every 30 seconds. Until 15 minutes after the project's last request, it reads it again in the background before the 30 seconds are up, so requests don't wait for it.

## Sending to the provider

KPP checks the request against the provider's format and encodes it. Kaeso refuses what that format can't express before anything reaches the provider ([format translation](format-translation.md)). For a Chat Completions or Gemini app served through another format, Kaeso first puts back the reasoning kept from earlier turns ([reasoning between turns](format-translation.md#reasoning-between-turns)).

In a project with the [response cache](../console/response-cache.md) on, a stored reply to the same request answers it without the provider. A request with `Cache-Control: only-if-cached` and no stored reply gets 504 ([control a single request](../console/response-cache.md#control-a-single-request)).

Kaeso calls each provider in its own API format, such as Messages for Anthropic and Chat Completions for Groq. [Supported providers](supported-providers.md) lists the formats of every provider.

Four timeouts limit the call: connecting, a whole request, the first byte of a stream, and the silence between two chunks. A model's own timeout in the catalogue replaces the request and first-byte timeouts, and the app's `kaeso-timeout` header can shorten them, never lengthen them ([timeouts](../api/model-api.md#timeouts)). A timeout gets 504, and a provider that can't be reached gets 502. [Configuration](../self-hosting/configuration.md) lists the settings and their defaults.

## The reply

KPP decodes the reply into the canonical format and encodes it in the app's format, event by event for a stream. Kaeso never refuses a reply for what it holds. What the app's format can't express doesn't reach the app. The request log keeps it when content logging is on.

A provider's error reaches an app in the same format exactly as the provider sent it. An app in another format gets the same meaning in its own format. A provider that refuses the project's provider key is the exception: every app gets a provider error, 502, that asks for an organization admin. [Errors](../api/errors.md) lists every error.

Replies carry the headers `kaeso-model` and `kaeso-provider`. A stream's headers go out once the provider sends its first output, or when the first keepalive is due. A provider error before that reaches the app with its status, as without a stream, and an alias route falls back ([fallbacks](alias-routes.md#fallbacks)). While a stream is open and silent, Kaeso writes keepalives that the app's SDK ignores.

## Failed streams

Once a stream's headers are sent, its status can't change. A stream that fails after that ends with an error event in the app's format, and the request log records the failure:

| Cause | Status logged | Error kind |
| --- | --- | --- |
| The provider sends an error event | The error's status, or else 502 | The error's kind |
| The connection to the provider breaks, or the stream ends early | 502 | `stream_interrupted` |
| The provider is silent for longer than the idle timeout | 504 | `timeout` |
| The stream reaches `KAESO_STREAMS_MAX_DURATION` or `KAESO_STREAMS_MAX_BYTES` | 502 | `stream_limit` |
| KPP can't encode an event for the app | The error's status, or else 500 | The error's kind |

After an error event from the provider, Kaeso stops reading and closes the provider request, so the provider stops generating.

A stream whose last event, such as `response.completed`, `message_stop` or `data: [DONE]`, has reached the app is finished. After that, nothing fails it: a broken provider connection, a silent provider, a stream limit or a shutdown only ends the stream, without an error event.

Usage counts such a stream as an error. The request log shows how far it got in `stream_progress`: the provider's events, the bytes and keepalives written to the app, the time to the first bytes, and the time Kaeso spent translating the events. The metric `kaeso_requests_total` still counts it as 200, the status that was sent ([health and metrics](../self-hosting/monitoring.md)).

An app that reads nothing of its stream for as long as `KAESO_UPSTREAM_STREAM_IDLE_TIMEOUT` counts as gone: Kaeso stops the provider request and logs it as 499 with the error kind `client_stalled`. The metric `kaeso_stream_failures_total` counts it under that kind.

Kaeso reads a stream from the provider only about 64 KiB ahead of what the app's connection has taken, and on Linux the connection keeps at most 128 KiB unsent. A stream whose app reads slowly or stops reading therefore holds little memory, typically a few hundred KiB, and other requests keep the room `KAESO_BODY_LIMITS_IN_FLIGHT` gives providers' answers.

## Disconnects

When an app closes the connection before a stream's last event has reached it, Kaeso stops the provider request at once, so the provider stops generating. Kaeso logs the request as 499 with the error kind `client_disconnected`.

Many apps, such as Codex, close the connection as soon as they have the last event. Kaeso logs such a stream as finished, with the status 200 and the usage the provider reported.

Kaeso charges such a request, and a stream that broke off, what the provider reported plus an estimate of the rest:

- the input from the provider's usage at the start of the stream, or else from its token-counting endpoint, or else from the size of the request;
- the output from the content received.

Kaeso charges a request that isn't streamed its input once it has sent the request to the provider and no answer comes: the app leaves, a timeout passes, or a person stops its session. It estimates the input from the request's text, with about 1,600 tokens for a picture or a PDF page. A reply that a guardrail blocks costs what the provider reported.

A provider that answers with an error costs nothing. When a route goes on after a step that timed out, the log entry and its cost are those of the step that answered; the provider of the first step may bill what it had started.

Some OpenAI-compatible providers leave usage out. When a reply or stream finishes without any usage from the provider, Kaeso estimates it the same way, with the output from the whole reply.

These log entries say `usage.estimated: true`, and costs and limits use the same numbers. Output estimates err low for reasoning that the provider doesn't stream. The metric `kaeso_usage_estimates_total` counts them by provider and reason ([health and metrics](../self-hosting/monitoring.md)).

## Shutdown

On a shutdown signal, the gateway takes no new connections. Open requests and streams get `KAESO_SHUTDOWN_GRACE`, 30 seconds by default, to finish.

A request still open after that gets the error "Kaeso is restarting and ended this request. Send it again." in the app's format: 503, or 500 in the OpenAI formats. A stream that started but hasn't finished ends with an error event instead.

Kaeso charges and logs both with the error kind `shutdown`, a stream with estimated usage. A second later, Kaeso closes the connections that are still open.

## Usage and logs

Kaeso charges the tokens at the model's prices at the time of the request, to the key, the member and the project, and counts them against their budgets. The request log keeps the metadata. It also keeps the request and the reply when content logging is on for both the organization and the project.

Logging never holds a request up: the reply goes out first. Under a hard budget or a token rate, Kaeso charges the request before its reply ends, so the app's next request already counts it. Entries wait in memory and go to ClickHouse in batches. When the buffer is full, Kaeso drops the oldest entries ([request logs](../console/request-logs.md)). Usage goes to PostgreSQL, so an install with [request logs off](../self-hosting/installation.md#choose-how-to-keep-request-logs) still charges and counts every request.
