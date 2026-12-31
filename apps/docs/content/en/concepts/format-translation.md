---
title: Format translation
description: Learn what carries across when an app calls another provider's model, and what Kaeso refuses.
order: 3
---

Your app can call any chat model in its own format, so the OpenAI SDK can call Claude and the Anthropic SDK an OpenAI model. This page tells you what carries across, what Kaeso refuses, and how reasoning settings map between providers.

```mermaid
flowchart TD
  accTitle: Format translation
  accDescr: An app using the OpenAI SDK sends Chat Completions. In the gateway, KPP's Chat Completions codec decodes the request into KPP's canonical request, and the Messages codec encodes it for Anthropic. The reply takes the same way back.
  app[Your app, with the OpenAI SDK]:::outside
  subgraph kpp [KPP, in the gateway]
    decode[Chat Completions codec]
    canonical[Canonical request]:::accent
    encode[Messages codec]
  end
  provider[Anthropic]:::outside
  app -- Chat Completions --> decode
  decode -- decode --> canonical
  canonical -- encode --> encode
  encode -- Messages --> provider
```

KPP, the Kaeso Provider Protocol, has a codec for each API format: OpenAI Chat Completions, Responses and Embeddings, Anthropic Messages, and Gemini with its embeddings. The reply takes the same way back, event by event for a stream. Embeddings go only to embeddings models, which only some [providers](supported-providers.md) have. Decisions in OpenAI's, TypeSafe's and Gemini's decision formats cross among themselves and go only to decision models ([Decisions API](../api/decisions.md)). [Model API](../api/model-api.md) lists the endpoints of each format.

## Three rules

1. **Same format, no loss.** A request that reaches the provider in the format it came in arrives as it was sent. Only the model name becomes the provider's model id. A stream always asks for usage, but the app sees it only if it asked. There are five exceptions. For a tool whose schema the provider takes in no form, a union at the root of its parameters becomes one object, which the reply's `kaeso-adapted` header names, and a root without `type` gets `type: "object"` ([union tool schemas](../development/kpp/cross-format.md#union-tool-schemas)). An effort for a model without effort levels, and adaptive thinking for a model that doesn't reason, are left out ([models without effort levels](../development/kpp/reasoning.md#models-without-effort-levels)). Claude Opus 4.7 and later take only their default sampling, so Kaeso leaves out `temperature`, `top_p` and `top_k`, and a thinking budget becomes adaptive thinking. An Anthropic-format provider that ignores `top_k`, such as DeepSeek or MiniMax, doesn't get it ([top K](../development/kpp/sampling.md#top-k)). A JSON schema with an object root goes as JSON mode plus the schema in the system prompt to a model without structured output whose provider has a JSON mode ([structured output](../development/kpp/cross-format.md#structured-output)).
2. **Refuse, never drop.** When a request crosses formats, Kaeso refuses a field the target can't honor, with an error that names it. It leaves out only hints that don't change what the model writes, the few optional tools the target lacks, reasoning settings the model can't take, and settings sent at the value the API uses anyway, which the reply's `kaeso-left-out` header names ([tools left out](../development/kpp/cross-format.md#tools-left-out), [neutral values](../development/kpp/sampling.md#neutral-values)).
3. **Signed reasoning goes home only.** Kaeso sends encrypted or signed reasoning back only to the format and provider that issued it.

## What carries across

- **Conversations.** System instructions, user and assistant turns, text, images and documents, and audio and video where the target takes them ([audio and video](../development/kpp/media.md#audio-and-video)). A system message in the middle of an Anthropic conversation reaches OpenAI as a later system message, and one in the middle of an OpenAI conversation reaches Anthropic as text of the next user turn.
- **Tools.** Function tools, tool choice, parallel tool calls, tool calls and tool results. Images and files a tool returned reach a Chat Completions model in the user message after the results, because its tool messages hold only text ([media in tool results](../development/kpp/media.md#media-in-tool-results)).
- **Tool names and call ids.** When the target doesn't accept a name or id, Kaeso rewrites it in a fixed way and maps it back in the reply. Other characters become `_`, the name is cut to fit, and a hash of the original is added. OpenAI accepts up to 64 letters, digits, `_` and `-`, Anthropic up to 128.
- **Structured output.** JSON schemas, and JSON mode, which models without it, such as Claude, get as a sentence in the system prompt. A model without structured output, such as DeepSeek's, gets a schema as its provider's JSON mode plus the schema in the system prompt, where the provider has one: the reply is JSON, but the schema is instructed, not enforced ([structured output](../development/kpp/cross-format.md#structured-output)).
- **Sampling.** Temperature, top P, maximum tokens and stop sequences, where the target has them. A value keeps its meaning but is written as the target writes it, so `1` can arrive as `1.0`. For a model served through OpenAI Responses, such as Grok, Kaeso ends the reply itself at a stop sequence or at a limit below 16 tokens ([OpenAI Responses in the gateway](../development/kpp/sampling.md#openai-responses-in-the-gateway)).
- **The end user's id.** Anthropic's `metadata.user_id` and OpenAI's `safety_identifier`. OpenAI takes at most 128 characters and asks for a hash of the user's id, so a longer Anthropic id, such as Claude Code's, reaches it as its SHA-256 hash, which the reply's `kaeso-adapted` header names.
- **Reasoning.** Efforts and thinking budgets convert into each other ([reasoning](#reasoning)).
- **Streams.** Kaeso translates them event by event into the app's format.
- **Audio replies.** Between Chat Completions and Gemini: OpenAI's audio models answer Gemini apps, and Gemini's speech models Chat apps, when the voice and format exist on both sides ([audio and image replies](../development/kpp/media.md#audio-and-image-replies)).

## What Kaeso refuses

When a request crosses formats, Kaeso refuses these with an error that names the field. Each list holds for every provider Kaeso calls in that format, and some providers refuse more ([what differs between providers](providers.md#what-differs-between-providers)).

### Requests to Anthropic

- `seed`, frequency and presence penalties other than 0, and a temperature above 1
- a JSON schema that lists no keys
- refusals in the history
- images other than JPEG, PNG, GIF and WebP, and documents other than PDF and plain text
- audio, and video except for MiniMax
- audio and image output
- the `minimal` effort

### Requests to OpenAI Chat Completions

- more than four stop sequences
- text documents, document URLs, document titles, context and citations
- image file ids, and images, documents and audio outside user messages
- audio other than base64 WAV and MP3, and video, except for providers that document more
- image output, and a voice OpenAI doesn't list

### Requests to OpenAI Responses

- penalties other than 0
- text documents, document titles, context and citations
- audio and video, and audio and image output

### Requests to any provider

Kaeso refuses these in every format, even when the format stays the same:

- more than one choice (`n`)
- stored state: `conversation` and `background`, and `store: true` and `previous_response_id` except at a provider that keeps responses, in a project that allows it ([stored responses](../console/organizations-and-projects.md#stored-responses))

### Requests across formats

- fields of the app's format that KPP has no place for, such as Chat Completions' `logprobs`, `logit_bias` and `service_tier`, unless they hold the value the API uses when they are absent
- Chat Completions' deprecated function calling: `functions`, `function_call` and `function` messages
- another format's built-in tools, such as web search, and their results
- citations, and file ids from another provider

### Token counts

`/v1/messages/count_tokens`, `/v1/responses/input_tokens` and Gemini's `:countTokens` ask the model's provider for the count. When the provider has no endpoint for counting tokens, Kaeso checks the request as the model would take it and answers with its own estimate in the app's format, without sending anything. The answer carries `kaeso-adapted: count_estimated`, since an estimate never matches the provider's own count exactly. How the estimate counts text, tools, images and documents is under [token counts](providers.md). Audio and video, whose length Kaeso doesn't read, can't be estimated: such a request gets 400.

## Prompt caching

Kaeso keeps prompt caching working when a request changes format:

- Claude caches only what a request asks it to cache, and apps in OpenAI's formats, such as Codex, never ask. Kaeso asks for them: after the tools, after the system prompt and at the end of the conversation. Each turn then reads the earlier turns from Claude's cache at the cache price instead of paying full price for them again. An app that marks its own cache points keeps exactly those.
- When the app asks OpenAI to keep its cache for longer than five minutes, with `prompt_cache_retention` or `prompt_cache_options`, Claude keeps it for an hour.
- An app's `prompt_cache_key` goes along when a Chat Completions request goes to a Responses model or the other way round, so the provider keeps sending the session to the same cache.
- A [ChatGPT account](../console/provider-keys.md#sign-in-with-a-chatgpt-account) finds cached input by a session, not by `prompt_cache_key`. Kaeso sends it one for each conversation, derived from Codex's session, else from the app's `prompt_cache_key`, else from the session the app names, such as Claude Code's.

## What Kaeso leaves out

When the target has no place for them, Kaeso leaves out hints that don't change what the model writes:

- cache hints and prompt cache keys
- beta and version headers
- image detail and file names
- Anthropic's `thinking.display`, and Anthropic context management that only clears earlier thinking
- the error flag of a tool result, which OpenAI doesn't have; the result's text still says what failed
- `seed` for a model served through OpenAI Responses, which has no field for it
- settings sent at the value the API uses when they are absent, such as `frequency_penalty: 0`, `logprobs: false` or `store: false`, which chat apps such as NextChat send with every request; the reply's `kaeso-left-out` header names them ([neutral values](../development/kpp/sampling.md#neutral-values))
- the `name` of a Chat Completions message, which tells apart participants of one role and which no other format has; the reply's `kaeso-left-out` header names it ([participant names](../development/kpp/openai-chat.md#participant-names))

Requests translated into Responses carry `store: false`, so OpenAI keeps nothing.

## Reasoning

Kaeso converts reasoning settings like this:

| From the app | To | Becomes |
| --- | --- | --- |
| A thinking budget | OpenAI | An effort: below 4,096 tokens `low`, 4,096 to 16,383 `medium`, from 16,384 `high` |
| A thinking budget | Claude Opus 4.7 and later | Adaptive thinking with the effort the budget stands for, as for OpenAI |
| Thinking turned off | OpenAI | The effort `none` |
| An effort from `low` to `max` | Claude with adaptive thinking | Adaptive thinking with that effort |
| An effort from `low` to `max` | Claude without adaptive thinking | A budget: `low` 2,048, `medium` 8,192, and `high`, `xhigh` and `max` 24,576 tokens |
| The effort `none` | Claude | No thinking settings, so the model thinks only if it does by default |

- **Effort and budget.** An effort wins over a budget in the same request. A Claude model has no adaptive thinking when its catalogue entry says so. Claude 4.5 and earlier have none.
- **Fitting a budget.** Kaeso fits a budget to Anthropic's rules: at least 1,024 tokens, and less than `max_tokens`. When `max_tokens` is 1,024 or less, the budget is 1,024 and Kaeso raises `max_tokens` by 1,024, so the answer keeps its room.
- **Thinking and sampling.** When Kaeso turns Claude's thinking on for a request from another format, it leaves out `temperature`, `top_p` and `top_k`. Anthropic refuses them together with thinking. An Anthropic app's own settings go out as received, except to Claude Opus 4.7 and later, which take none of them: Kaeso leaves them out for every app and names them in `kaeso-left-out`.
- **Forced tool calls.** Anthropic refuses budget thinking together with a forced tool call (`required` or a named tool). Kaeso then sends the request without thinking. Adaptive thinking keeps the forced tool. DeepSeek refuses any thinking together with a forced tool call, so Kaeso turns DeepSeek's thinking off for such a request and names it in `kaeso-adapted`, unless the request sets DeepSeek's own `thinking` field.
- **Tool turns from elsewhere.** With budget thinking on, the last assistant turn's tool calls may hold no thinking that Claude can replay, for example because another provider made them. Kaeso then sends the request without thinking. Adaptive thinking stays on.
- **When reasoning turns on.** The catalogue says whether a model reasons (KPMR's `capabilities.reasoning`). For such a model, `reasoning: {summary: "auto"}` or OpenRouter's `reasoning: {enabled: true}` without an effort turns Claude's thinking on at its default depth: adaptive thinking, or the 8,192-token budget. An Anthropic app that turns thinking on without an effort gets OpenAI's encrypted reasoning back for the next turn. Kaeso never turns reasoning on for a model that doesn't reason or isn't known to. It leaves out an effort or adaptive thinking for such a model, and refuses `enabled` thinking or a budget.
- **OpenRouter's `reasoning` object.** Chat Completions and Responses apps can send OpenRouter's `reasoning` object (`effort`, `max_tokens`, `enabled`, `exclude`) to any model. `effort`, `max_tokens` and `enabled` translate across formats like the native settings above; conflicting combinations such as `effort` with `max_tokens` or `enabled: false` with a budget get 400. `exclude: true` hides reasoning from the reply while keeping `reasoning_tokens` in usage.

## Reasoning between turns

Reasoning from another provider comes back in the app's own format, with the original wrapped inside, so the app can send it back. A Responses app gets a reasoning item that holds it in `encrypted_content`. An Anthropic app gets a `thinking` block that holds it in `signature`.

When the app sends it back, KPP restores the original for the provider that wrote it. Translated requests with an effort other than `none` ask OpenAI for its encrypted reasoning, so that it can come back too.

### Chat Completions

Chat Completions has no field for reasoning. When Claude, or an OpenAI model through Responses, serves a Chat Completions app, the gateway keeps the reasoning that came before each tool call. It puts that reasoning back when the app sends the tool result, so the model keeps its train of thought through tool loops.

- The gateway keeps it in Valkey for `KAESO_CONTINUITY_REASONING_TTL`, 1 hour by default, and `0s` turns it off. It is encrypted under the master key, given back only to requests with the API key that made the request, and never logged.
- It keeps no reasoning after the last tool call, and none from a stream that failed.
- When the reasoning is gone, because it expired, another key sends the turn or Valkey is unreachable, the request goes on without it.

The metric `kaeso_reasoning_continuity_total` counts reasoning kept, restored, missing and unavailable ([health and metrics](../self-hosting/monitoring.md)).

### Gemini apps

A Gemini app gets no reasoning from another provider, because a thought part can't carry it: `google-genai` reads `thoughtSignature` as base64. When Claude, or an OpenAI model through Responses, serves a Gemini app, the gateway keeps the reasoning before each tool call by the call's id and puts it back, as for Chat Completions. When a Gemini model serves a Gemini app, its thought signatures reach the app and come back as Gemini wrote them.

### Responses apps that keep `store` on

A Responses app that leaves `store` on, as the Vercel AI SDK does by default, sends the reply's reasoning and messages back as `item_reference` items to their ids. Kaeso keeps no responses, so for such an app the gateway keeps what a tool loop points back to. That is the reasoning before each tool call, as for Chat Completions, and the text the model wrote right before the call, such as "I'll check the weather in Paris." It puts both where the references point. A reference to reasoning in a turn without tool calls, where no model needs it back, is left out and named in `kaeso-left-out`.

Both are kept encrypted under the master key, given back only to requests with the same API key, for `continuity.reasoning_ttl`, an hour by default ([reasoning continuity](../self-hosting/configuration.md#reasoning-continuity)). The text is kept only where the project allows responses stored at the provider; `0s` turns both off, for Chat Completions and Gemini apps too. With a guardrail that restores masked values in the reply, the kept text holds those values. Kaeso keeps no other text: a reference to a message outside a tool turn, such as an earlier answer in a chat, is refused with `400`. So is a reference whose reasoning or text is gone, because it expired, another key sends the turn or the app sent `store: false` before. The refusal asks for the items themselves, as SDKs send them with `store: false`. References to anything else stay refused ([stored responses](../console/organizations-and-projects.md#stored-responses)).

### Readable reasoning

What an app sees of the reasoning follows what it asks for in its own format:

- A Responses app that sets `reasoning.summary` gets Claude's thinking as reasoning summaries, streamed as `response.reasoning_summary_text.delta` events. The gateway asks Claude for summarized thinking, which Claude Opus 4.7 and later otherwise hide.
- An Anthropic app with thinking on gets an OpenAI model's reasoning summaries as thinking text. The gateway asks OpenAI for them unless the app set `thinking.display` to `omitted`. OpenAI may refuse summaries to organizations it hasn't verified, and Kaeso passes its error on.
- A Chat Completions app using OpenRouter's `reasoning` object without `exclude: true` gets readable reasoning in `message.reasoning` and streamed `delta.reasoning`. The gateway asks Claude for summarized thinking, OpenAI Responses for `summary: "auto"`, and Gemini for thoughts. With `exclude: true`, reasoning stays out of the reply. Other Chat Completions apps see no reasoning, and a Gemini app none from another provider.
