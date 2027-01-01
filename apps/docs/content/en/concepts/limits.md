---
title: How limits work
description: What a running request holds against your budgets and rates, which features a spend budget refuses, and why.
order: 4
---

A hard budget or a token rate only works if Kaeso knows what a request may cost before it sends it. This page explains what a running request holds against your limits, and which features Kaeso refuses under a spend budget because it can't price them. [Limits and budgets](../console/limits-and-budgets.md) shows how to set limits.

## What a running request holds

While requests still running could use up a hard budget or a token rate, Kaeso refuses the next request with `Retry-After: 1` until they finish. Each running request holds what it can cost at most, at the prices the project pays for the model, its [own](currencies.md#project-prices) where it set them. That is its input, estimated from its size, and its output limit (`max_tokens` or `max_output_tokens`, or else the model's own). The input is at most the model's context window, or its input limit where the provider sets a smaller one, such as 272,000 tokens for GPT-5. A stream holds it for as long as it runs.

A request that names further models, such as a gateway's fallbacks, holds what the most expensive of them can cost. With Claude's `fallbacks` it holds what all of them can, since Anthropic bills each attempt. The limits of each model count the request while it runs; once it ends, its tokens and its cost count only as those of the model that answered.

A video or an image generation holds it from its start until it is billed or has failed, in the budget period it started in. Its cost counts in that period too. When videos still being made hold what a request needs, Kaeso refuses it with `Retry-After: 60` and says so.

A [realtime session](../api/realtime.md) holds one response at its worst while it runs: its model's output limit and the rest of its context window. After every response and every 30 seconds, what it used counts in its budgets, in the period it was used in, and a used-up hard budget ends it. So a session can pass a hard budget by its last response, and an [ElevenLabs session](../api/elevenlabs.md#realtime-sessions) by what it sent in the last 30 seconds.

A transcription, a translation or a voice change holds the longest its uploaded audio can last, at the model's highest price per second, minute or hour of audio; a model priced by the token holds the upload's size as input and the model's output limit. An uncompressed WAV file lasts exactly as long as its samples; any other file lasts at most as long as its headers state or as its size allows at 4 kbit/s, whichever is longer, so a large upload holds more than its header may claim ([audio](../api/audio.md#costs-and-logs)).

The input counts at the highest of the model's input and cache prices, at its long-context prices when the estimated input is longer than a tier's threshold. A web search, and the `context-1m-…` beta on a shorter window, hold the highest of all of them ([web searches and long context](#web-searches-and-long-context)). When a request asks for Anthropic's one-hour cache, that includes the one-hour cache write price ([models and aliases](../console/models-and-aliases.md#change-a-models-values)).

The limit of SpaceX's reasoning models before Grok 5 leaves reasoning out, so a request to one of them holds the model's own output limit. A ChatGPT account can't send an output limit, so a request through one holds the model's own too. Under a budget, a request holds at least what an average request cost in the period, or in the 30 days before.

Kaeso refuses a request that could cost more than what's left of a hard budget or a token rate, even with nothing else running. The message asks for fewer output tokens, or for shorter audio when audio sets the cost: a transcription, a translation, a voice change or a chat request billed by length. Under a token rate that has room for the request once older requests leave the minute, the message says when to retry instead. To run more requests side by side under a small budget, send a lower output limit.

Kaeso can't bound a request that sets no output limit, to a model with neither an output limit nor a context window. Nor can it bound audio it never reads: a link or a file id sent to a model priced by its length, or a chat request's part it can't read; nor an image sent as a link to a model priced per megapixel of input. Such a request passes when nothing else runs, so it can overrun a limit by itself. Under a hard budget with no finished request in its period or the 30 days before, it runs alone, though videos and image generations still being made don't stop it.

A hard budget can end somewhat above its amount, because the input a request holds is an estimate of 4 bytes a token. Code and languages such as Chinese take more tokens than that, and so does what the provider adds itself, such as the pages it reads for a search. Each request still running when the budget runs out can add that difference once; then the budget refuses the next ones. The pass that Claude makes for a compaction at a token threshold isn't held either.

Under a spend budget, a request that asks for Claude's fast mode or its US-only inference, or for Gemini's `priority` tier on Google AI Studio, holds the [dearer rate](currencies.md#project-prices). When an OpenAI project's own setting serves requests in a dearer tier, Kaeso learns that only from the reply and counts the list price.

## Features a spend budget can't price

Kaeso prices a request by its tokens, and by the web searches its provider reports when the model has a price per search. Some features bill per call or at a higher rate that Kaeso has no price or no count for. So while any spend budget applies to a request, hard or soft, Kaeso refuses it with status 403 before it reaches the provider when it uses:

- a tool the provider runs, other than a [web search it can price](#web-searches-and-long-context): Anthropic's `code_execution` or `web_fetch`, or OpenAI's `file_search`, `image_generation`, `code_interpreter` or `mcp`;
- a web search to a model without a price per search or a context window, and one without a cap on its searches when the project [sets no cap](#a-web-search-without-a-cap);
- OpenAI's `web_search` when Kaeso sends it to Claude, OpenAI's `web_search_preview` on a model without reasoning, which OpenAI bills at another price per search, a web search xAI runs, and any web search in a batch;
- `mcp_servers`, `web_search_options`, OpenRouter's `plugins` or xAI's `search_parameters`;
- a `service_tier` other than `auto`, `default`, `flex`, `on_demand` or `standard_only`, such as `priority`;
- the `anthropic-beta` `context-1m-…`, which bills long prompts at a higher rate, for a model with a context window under 1,000,000 tokens and no long-context prices;
- a model without an input or output price, unless the project set its [own price](currencies.md#project-prices) for it. A price of zero is a price: a free model passes. Embeddings and decisions need only an input price, and a decision's output is never billed.

Tools the app runs itself pass: functions and custom tools, Anthropic's `bash`, `text_editor`, `computer`, `memory` and `wait`, and OpenAI's `local_shell`, `apply_patch`, `computer_use_preview` and the `namespace` tools that group functions. Token budgets and rates don't refuse these features, and without a spend budget every feature passes.

To use such a feature, call it with a key that no spend budget covers: not the key's, its owner's or the project's. The error message names the feature and the budget's level, such as "This key has a spend budget that can't price `code_execution_20250825`; ask an admin." A web search that lacks only its cap, in a project that sets none, names the field to send instead, such as "This key has a spend budget, so a web search needs `max_uses`." One that lacks its price names where to set it: "This key has a spend budget, so a web search needs a price in Models › Prices."

### Web searches and long context

A web search passes under a spend budget when the model has a price per search and the request caps its searches. The price is KPMR's or the one you set as **Price per web search**, in the form of a custom model or under **Models** › **Prices** ([prices](../console/models-and-aliases.md#prices)).

| Request | Cap |
| --- | --- |
| Anthropic's `web_search` tool | `max_uses` on the tool |
| OpenAI Responses' `web_search` tool | `max_tool_calls` on the request |
| Anthropic's `web_search` tool sent to OpenAI Responses | `max_uses`, sent as `max_tool_calls` |

A ChatGPT account can't send a cap, so a web search through one stays refused. A reply that ends before the provider reports its usage, such as a stream the app stops, counts every search the cap allowed.

While the request runs, it holds the price per search for every search the cap allows. After a search the provider calls the model again, and each call can read and bill the whole context window, the first one too when the request links to a document. Claude's server-side loop calls the model up to 10 times a request, also after a search past `max_uses` fails, so a request to Claude holds ten context windows. OpenAI Responses ignores tool calls past `max_tool_calls` and calls the model once more after each search, so a request to OpenAI holds one window for each search and one more. Every window counts at the model's highest input price, of its own and its long-context prices. With `max_uses: 5`, a request to Claude Haiku 4.5, with a window of 200,000 tokens and $1.25 a million to write the cache, holds $2.50 for ten windows and $0.05 for five searches, besides its output. On a model with a window of 1,000,000 tokens, such as Claude Opus 5.5, the ten windows alone hold $50.

Afterwards the budget counts the searches the provider reported and the tokens it billed. A hard budget whose whole amount is less than the request holds refuses it with status 429, and the message asks to send it without a web search. Token budgets and rates hold only the request's estimated input and its output, so the tokens a web search adds can take a hard token budget past its amount.

The `anthropic-beta` `context-1m-…` passes for a model whose context window is already 1,000,000 tokens, such as Claude Opus 4.6, Claude Sonnet 4.6 and later models, because Anthropic ignores it there. For a model with a shorter window, it passes when the model has long-context prices, from the catalogue or set by hand. The request then holds its estimated input up to 1,000,000 tokens, at the highest of the model's and its long-context prices.

#### A web search without a cap

Some apps send a web search without a cap, such as Codex with OpenAI Responses' `web_search`. While a spend budget applies, Kaeso then sets the cap itself, on the request it sends to the provider, and holds what that many searches can cost, instead of refusing the request. The app's own cap always stays as it sent it.

- **How many.** 5 searches per request by default, as in Anthropic's examples: enough for an agent to look something up and check it, while a request to OpenAI holds no more than six context windows. Change it in the project's **Settings** › **Web searches under a spend budget**, from 1 to 50, on the Platform API at `…/projects/{project}/search-cap`, or set **Refuse the request** (0) to refuse such requests as before. Changing it needs **Manage limits** (`limits.manage`).
- **Where.** `max_uses` on Anthropic's `web_search` tool, also when Kaeso sends it to OpenAI Responses, and `max_tool_calls` on an OpenAI Responses request. A field sent as `null` counts as left out. OpenAI counts every built-in tool against `max_tool_calls`, so a request that also has one the app runs, such as `local_shell` or `apply_patch`, stays refused, as do formats without such a field: Chat Completions' `web_search_options`, a ChatGPT account and batches.
- **What it says.** The reply's [`kaeso-adapted`](../api/replies.md#kaeso-adapted) header names the field Kaeso set, and the request's log entry shows **Web searches: Capped by Kaeso at 5 searches for the spend budget** (`search_cap` on the Platform API).

Without a spend budget, Kaeso sends the request as the app sent it.

## Next steps

- [Limits and budgets](../console/limits-and-budgets.md): Add, change and copy limits, and see what an app gets when one refuses a request.
- [Errors](../api/errors.md): See how a refused request looks in each API format.
- [Request flow](request-flow.md): See where the limit check sits among the other checks of a request.
