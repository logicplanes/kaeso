---
title: Limits and budgets
description: Cap the requests, tokens and spending of the organization, a project, a member or a key.
order: 4
---

Limits cap the requests, tokens and spending of the organization, a project, a member or service account, or a key. A request must pass every limit that applies to it: its key's, its owner's, its project's and its organization's.

## Add a limit

1. On a project's **Limits** page, choose **Add limit**.
2. **Who does it apply to?** Choose the project, a member or service account, or a key.
3. **What's the limit?** Choose its kind, what it counts, its amount and its period. For a budget, also choose whether it's hard and when it alerts. **More options** sets its window and, for tokens, which tokens it counts. The sentence under **Counts requests to** reads the whole limit back, such as "Up to $200.00 a month for requests to Anthropic.", and once the limit can be saved, the dialog shows what it would have used so far in its window.
4. To give other providers the same kind of limit with amounts of their own, choose **Add another provider** for each. Saving adds one limit per provider.

The page lists every limit with what has been used. **All**, **Project**, **Members** and **Keys** show one level at a time, and **All providers** narrows the list to the limits that count one provider. A member's, service account's or key's limits are also in their sheet.

Seeing limits needs the right **View limits**, and changing them **Manage limits**.

## Organization limits

An organization's limit counts the requests of every project together, or of the projects you choose, such as $200 a month on Anthropic across all teams.

1. In the organization's settings, open **Limits** and choose **Add limit**.
2. Choose what it limits, what it counts and its amount, as for a project's limit. Its models are a provider's models, such as Claude Opus at Anthropic, whatever each project calls them.
3. Under **Counts requests in**, leave **All projects** to count every project, also those added later, or choose some.

Every limit in a project it counts stays within it: the project's, its members' and its keys'. A higher one is refused, and lowering the organization's limit below one asks you to lower that one first. A project's **Limits** page lists the organization's limits that count it under **Organization**.

Seeing the organization's limits needs **View organization limits**, and changing them **Manage organization limits**. Their alerts go to the organization's owners and admins.

## Kinds of limits

| Kind | Counts | Period |
| --- | --- | --- |
| Spend budget | The organization's currency, at the model's prices; checked in US dollars at the latest rate ([currencies](../concepts/currencies.md#spend-budgets)) | An hour, a day, a week, a month, in total, or the last hours or days |
| Token budget | Tokens: all of them, or only input, output or cached tokens | The same |
| Request budget | Requests that succeed | The same |
| Request rate | Requests | A sliding minute |
| Token rate | Tokens: all of them, or only input, output or cached tokens | A sliding minute |
| Tool call rate | Calls to the project's tools through its MCP portal | A sliding minute |

A total never resets. A request the [response cache](response-cache.md) answers costs nothing, but counts its request and tokens.

A limit can't be higher than the same limit one level up that counts all of its requests. A key's spend budget stays within its owner's, a member's within the project's, and a project's within the organization's. A key's budget on Claude Opus stays within the project's budget on Anthropic, but not within one on OpenAI.

## Windows

A budget's hours, days, weeks and months are calendar periods in the organization's time zone. It is the instance's until an admin chooses another under **Time zone for limits** in the organization's **General** settings; changing it moves every limit's window. Under **More options**, a daily, weekly or monthly budget can start at another hour, a weekly one on another weekday, and a monthly one on another day from 1 to 28, such as Fridays at 09:00 or the 15th of each month.

An hourly or daily budget can also roll: under **More options**, choose **Rolling** and how many of the last hours (up to 720) or days (up to 90) it counts. It counts in whole UTC hours, the current one included, so what an hour used leaves the window once the window has moved past it. A used-up rolling budget says when its oldest use leaves, and its `Retry-After` is the seconds until then.

A new limit, and a counter Kaeso rebuilds, reads what was used from the usage it keeps by the quarter hour for 95 days. A window that reaches back further, or to before the release that keeps usage by the quarter hour, counts the whole days it covers instead.

A window, a start and which tokens a limit counts are set when the limit is added; to change them, remove the limit and add another.

## What a limit counts

A limit counts every request, or only the requests to the providers and models it names. Under **Counts requests to**, choose any mix of them, such as Anthropic and OpenAI, or Claude Opus and Claude Sonnet, or Anthropic plus `deepseek-flash` at DeepSeek. The sentence under the choice says what the limit counts.

A request counts when its model is named or the provider that serves it is. A provider is a built-in provider or one of the organization's [custom providers](custom-providers.md). The list shows the catalogue's and custom providers, and those with a key if you can see keys; search finds any other, such as ElevenLabs. Naming a provider covers all of its models, so its models leave the choice.

- **Alias routes.** Each step counts against the limits of its own model and provider. When a limit on one provider refuses a step, the route [falls back](../concepts/alias-routes.md) on `limited` to the next step. That step counts against its own provider's limits.
- **Every kind of request.** Chats, embeddings, images, videos, audio, batches and realtime sessions count by the model and provider that serve them. A [source's](../sources/index.md) requests count by the provider it reported.
- **Removed models.** When a model leaves the project, it leaves every limit that names it. A limit that named nothing else goes with it, as does one that named only a deleted custom provider.
- **Rolling updates.** While gateways of an earlier release still serve, they check a limit that names one model, or no model, as before, and leave a limit that names several models or a provider unchecked.

A tool call rate counts the project's tools, so it names no providers or models.

A token budget or rate counts all of a request's tokens, or under **More options** only its **Input tokens**, its **Output tokens** or its **Cached tokens**, those read from and written to the provider's cache. While a request runs, an output limit holds its output limit, and an input or cache limit what its input may be. A request budget counts the requests that succeed and holds one for each request still running, and a batch's lines while it runs; a video or image generation counts when it starts.

To send requests elsewhere once a limit is used up, have apps call an [alias](../concepts/alias-routes.md) whose later steps use other models: a step a limit refuses falls back on `limited`.

## Hard and soft budgets

A rate always refuses requests above it, and never alerts. A budget is hard while **Refuse requests when used up** is on, as it is for a new limit. A hard budget refuses requests until its period resets. A soft budget lets requests through and only alerts.

Requests that [sources](../sources/index.md) report count toward budgets and alerts like the gateway's own, and a budget shows how much of its use they make up. Kaeso can't refuse them, because they never pass through it, but a hard budget they use up refuses the requests that do.

A budget alerts at up to 10 percentages of its amount, by default at 50, 80 and 100 percent. At each, Kaeso emails the organization's owners and admins and the project's admins. For a key's budget, it also emails the key's owner. Each email names the organization, the project, what the budget applies to, its amount, what was used and when it resets; a hard budget that is used up sends the same facts under **Limit reached**. Anyone can turn the alerts off under **Budget alerts** in their account.

## Features a spend budget can't price

Kaeso prices a request by its tokens, and by the web searches its provider reports when the model has a price per search. Some features bill per call or at a higher rate that Kaeso has no price or no count for. So while any spend budget applies to a request, hard or soft, Kaeso refuses it with status 403 before it reaches the provider when it uses:

- a tool the provider runs, other than a [web search it can price](#web-searches-and-long-context): Anthropic's `code_execution` or `web_fetch`, or OpenAI's `file_search`, `image_generation`, `code_interpreter` or `mcp`;
- a web search without a cap on its searches, or to a model without a price per search or a context window;
- OpenAI's `web_search` when Kaeso sends it to Claude, OpenAI's `web_search_preview` on a model without reasoning, which OpenAI bills at another price per search, a web search xAI runs, and any web search in a batch;
- `mcp_servers`, `web_search_options`, OpenRouter's `plugins` or xAI's `search_parameters`;
- a `service_tier` other than `auto`, `default`, `flex`, `on_demand` or `standard_only`, such as `priority`;
- the `anthropic-beta` `context-1m-…`, which bills long prompts at a higher rate, for a model with a context window under 1,000,000 tokens and no long-context prices;
- a model without an input or output price, or with a price of zero, unless an admin set that price on the model by hand. Embeddings and decisions need only an input price, and a decision's output is never billed.

Tools the app runs itself pass: functions and custom tools, Anthropic's `bash`, `text_editor`, `computer` and `memory`, and OpenAI's `local_shell`, `apply_patch`, `computer_use_preview` and the `namespace` tools that group functions. Token budgets and rates don't refuse these features, and without a spend budget every feature passes.

To use such a feature, call it with a key that no spend budget covers: not the key's, its owner's or the project's. The error message names the feature and the budget's level, such as "This key has a spend budget that can't price `code_execution_20250825`; ask an admin." A web search that lacks only its cap names the field to send instead, such as "This key has a spend budget, so a web search needs `max_uses`."

### Web searches and long context

A web search passes under a spend budget when the model has a price per search and the request caps its searches. The price comes from the catalogue or from the model's prices per unit, set by hand ([models and aliases](models-and-aliases.md#change-a-models-values)).

| Request | Cap |
| --- | --- |
| Anthropic's `web_search` tool | `max_uses` on the tool |
| OpenAI Responses' `web_search` tool | `max_tool_calls` on the request |
| Anthropic's `web_search` tool sent to OpenAI Responses | `max_uses`, sent as `max_tool_calls` |

A ChatGPT account can't send a cap, so a web search through one stays refused. A reply that ends before the provider reports its usage, such as a stream the app stops, counts every search the cap allowed.

While the request runs, it holds the price per search for every search the cap allows. After a search the provider calls the model again, and each call can read and bill the whole context window, the first one too when the request links to a document. Claude's server-side loop calls the model up to 10 times a request, also after a search past `max_uses` fails, so a request to Claude holds ten context windows. OpenAI Responses ignores tool calls past `max_tool_calls` and calls the model once more after each search, so a request to OpenAI holds one window for each search and one more. Every window counts at the model's highest input price, of its own and its long-context prices. With `max_uses: 5`, a request to Claude Haiku 4.5, with a window of 200,000 tokens and $1.25 a million to write the cache, holds $2.50 for ten windows and $0.05 for five searches, besides its output. On a model with a window of 1,000,000 tokens, such as Claude Opus 5.5, the ten windows alone hold $50.

Afterwards the budget counts the searches the provider reported and the tokens it billed. A hard budget whose whole amount is less than the request holds refuses it with status 429, and the message asks to send it without a web search. Token budgets and rates hold only the request's estimated input and its output, so the tokens a web search adds can take a hard token budget past its amount.

The `anthropic-beta` `context-1m-…` passes for a model whose context window is already 1,000,000 tokens, such as Claude Opus 4.6, Claude Sonnet 4.6 and later models, because Anthropic ignores it there. For a model with a shorter window, it passes when the model has long-context prices, from the catalogue or set by hand. The request then holds its estimated input up to 1,000,000 tokens, at the highest of the model's and its long-context prices.

## Change a limit

Editing a limit changes its amount, what it counts and, for a budget, its alerts and whether it's hard. A budget whose providers or models change counts again what its new choice used in the current period. To change its kind, period or window, remove it and add another.

If someone else changed the limit after the page loaded, saving says so and loads the current limit. Make your change again on top of it.

**Copy to…** in the menu of a member's or key's limit makes the same limit for another member, service account or key: you only choose whom, and the kind, amount, period, providers, models and alerts come from the limit you copy. Those that already have a limit of that kind and period for the same providers and models aren't offered, because each may have only one.

**Sort** orders each level by **Level**, the default, or by **Most used**, the fullest limit first and those whose use isn't known last. The page's address keeps the order.

## What an app sees

Kaeso answers a refused request with status 429, in the app's own API format, with a message that names the limit. A limit on a provider names the provider, such as "Budget used up: the project's monthly spend budget of 200 USD for Anthropic; it resets at …":

- Over a rate, the message says when to retry, and the `Retry-After` header gives the seconds.
- With a budget used up, the message says when the budget resets, or for a rolling budget when its oldest use leaves the window.
- Over a tool call rate, an MCP client gets status 429 with `Retry-After` and a JSON-RPC error that says when to retry.

Apps don't have to wait for a 429. Every model API answer carries `kaeso-limits` with how much of each rate and hard budget is left and when it frees up, so a batch job can slow down near a token rate and an agent can stop before a budget runs out, such as `"key.requests.minute";limit=60;remaining=41;reset=17`. An organization's limit reads `org`, such as `"org.spend.month"`. A request budget reads `requests` with its period, such as `"project.requests.day"`, a token limit that counts only some tokens `input_tokens`, `output_tokens` or `cached_tokens`, and a rolling window its length, such as `"key.tokens.24h"` or `"org.spend.7d"`. A limit that names models carries `model`, and one that names providers `provider`. A 429 from Kaeso carries the limit that refused it with `remaining=0`. It is sent only when the key's owner may see the project's limits, and spend only with the right to see costs ([response headers](../api/model-api.md)).

While requests still running could use up a hard budget or a token rate, Kaeso refuses the next request with `Retry-After: 1` until they finish. Each running request holds what it can cost at most, at the model's prices. That is its input, estimated from its size, and its output limit (`max_tokens` or `max_output_tokens`, or else the model's own). A stream holds it for as long as it runs.

A video or an image generation holds it from its start until it is billed or has failed, in the budget period it started in. Its cost counts in that period too. When videos still being made hold what a request needs, Kaeso refuses it with `Retry-After: 60` and says so.

A [realtime session](../api/model-api.md#realtime-sessions) holds one response at its worst while it runs: its model's output limit and the rest of its context window. After every response and every 30 seconds, what it used counts in its budgets, in the period it was used in, and a used-up hard budget ends it. So a session can pass a hard budget by its last response, and an [ElevenLabs session](../api/elevenlabs.md#realtime-sessions) by what it sent in the last 30 seconds.

A transcription, a translation or a voice change holds the longest its uploaded audio can last, at the model's highest price per second, minute or hour of audio; a model priced by the token holds the upload's size as input and the model's output limit. An uncompressed WAV file lasts exactly as long as its samples; any other file lasts at most as long as its headers state or as its size allows at 4 kbit/s, whichever is longer, so a large upload holds more than its header may claim ([audio](../api/audio.md#costs-and-logs)).

The input counts at the highest of the model's input and cache prices, at its long-context prices when the estimated input is longer than a tier's threshold. A web search, and the `context-1m-…` beta on a shorter window, hold the highest of all of them ([web searches and long context](#web-searches-and-long-context)). When a request asks for Anthropic's one-hour cache, that includes the one-hour cache write price ([models and aliases](models-and-aliases.md#change-a-models-values)).

SpaceX's limit leaves reasoning out, so a request to a SpaceX reasoning model holds the model's own output limit. A ChatGPT account can't send an output limit, so a request through one holds the model's own too. Under a budget, a request holds at least what an average request cost in the period, or in the 30 days before.

Kaeso refuses a request that could cost more than what's left of a hard budget or a token rate, even with nothing else running. The message asks for fewer output tokens, or for shorter audio when audio sets the cost: a transcription, a translation, a voice change or a chat request billed by length. Under a token rate that has room for the request once older requests leave the minute, the message says when to retry instead. To run more requests side by side under a small budget, send a lower output limit.

Kaeso can't bound a request that sets no output limit, to a model with neither an output limit nor a context window. Nor can it bound audio it never reads: a link or a file id sent to a model priced by its length, or a chat request's part it can't read. Such a request passes when nothing else runs, so it can overrun a limit by itself. Under a hard budget with no finished request in its period or the 30 days before, it runs alone, though videos and image generations still being made don't stop it.

> [!NOTE]
> Kaeso counts limits in Valkey. While Valkey can't be reached, rates and soft budgets let requests through, and hard budgets refuse them with status 503 and `Retry-After: 5`, or 529 in the Anthropic format. The request log shows them as `overloaded`, Kaeso's own refusal, not the provider's error.

## Next steps

- [API keys](api-keys.md): Give each app its own key, so its limits are its own.
- [Request logs](request-logs.md): Find the requests a limit refused.
- [Errors](../api/errors.md): See how a refused request looks in each API format.
