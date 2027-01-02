---
title: Chat Completions model makers
description: What the model makers that serve their own models through Chat Completions add, and how the codec meets them.
order: 6
nav: Model makers
---

Model makers that serve their own models, such as DeepSeek, Moonshot and Cohere, speak [OpenAI Chat Completions](openai-chat.md) with differences of their own. Look up here what each one adds before you change its profile; their profiles are in the table of [provider profiles](openai-chat-providers.md#provider-profiles), and the other providers are on [Chat Completions providers](openai-chat-providers.md).

Their fixtures are in `fixtures/openai_chat/providers/<id>/` ([fixtures](fixtures.md)).

## DeepSeek

Sources: DeepSeek's [API reference](https://api-docs.deepseek.com/api/create-chat-completion), [thinking mode guide](https://api-docs.deepseek.com/guides/thinking_mode/) and [error codes](https://api-docs.deepseek.com/quick_start/error_codes), read 2026-10-19, and the live recordings in `fixtures/openai_chat/providers/deepseek/`.

| DeepSeek field | KPP | Notes |
|---|---|---|
| `thinking` (request) | extras | Refused when the request goes to another dialect, like other Chat-only fields. |
| `message.reasoning_content`, `delta.reasoning_content` | `Block::Reasoning` | Through the profile's `reasoning_fields`. Chat apps get them back unchanged, and an assistant turn of a Chat app that carries one sends it back to DeepSeek. Anthropic Messages apps get a `thinking` block and Responses apps a reasoning item; when they send it back, it returns to DeepSeek as `reasoning_content` ([reasoning](reasoning.md)), which its thinking mode expects on tool-call turns. |
| `usage.prompt_cache_hit_tokens`, `prompt_cache_miss_tokens` | `raw` usage | The hits equal `prompt_tokens_details.cached_tokens`, which is typed as a cache read. |

DeepSeek compiles every `pattern` of a tool's parameter schema when the model may call tools and refuses the request with 400 `Invalid schema for function '<name>': "<pattern>" is not a "regex"` when its engine can't read one; with `tool_choice: "none"` it doesn't look at them. Probed live through a Kaeso gateway on 2026-11-07, one pattern per request: it takes `\x00`, `\u0000`, `\u{41}`, `\cA`, `\p{L}`, `\p{Letter}`, lookahead and lookbehind, a numbered backreference to a group that exists, possessive `a++` and nested quantifiers; it refuses `\0` (Claude Code's Artifact tool sends `^[^\0]*$`), octal `\07`, `\1` without a group, `\Z`, `\x0`, an atomic group `(?>a)`, `[\b]`, `[]`, a bare `a{`, an unclosed group and `(?<x>a)\k<x>`. The profile's `tool_patterns(ToolPatterns::Compiled)` rewrites the ECMAScript escapes among them that keep their meaning (`\0` → `\x00`, `[\b]` → `[\x08]`) and leaves out a pattern with a named backreference or an empty class; the rest are invalid ECMAScript too and reach DeepSeek as sent ([provider profiles](openai-chat-providers.md#provider-profiles)).
| `: keep-alive` lines and empty lines while the server is busy | `Extra` | Same dialect only, like other SSE comments. |
| HTTP 402 | `Billing` | An empty balance, whatever the `code` says. |
| HTTP 422 for a `developer` message | `InvalidRequest` | DeepSeek doesn't know the role; the app gets DeepSeek's error. |
| extra model fields (`name`, `context_window`, `max_output_tokens`, `input_modalities`, `output_modalities`, `effort`, `api_capabilities`) | model extras | DeepSeek's listing has no `created`. |

## SpaceX

Sources: xAI's [Chat Completions reference](https://docs.x.ai/developers/rest-api-reference/inference/chat-completions) and [models reference](https://docs.x.ai/developers/rest-api-reference/inference/models), read 2026-10-19, and the live recordings in `fixtures/openai_chat/providers/xai/`. SpaceX's own format is [OpenAI Responses](openai-responses.md#providers-that-use-this-format); a model reaches Chat Completions through its `egress_dialect`.

| SpaceX field | KPP | Notes |
|---|---|---|
| `message.reasoning_content`, `delta.reasoning_content` | `Block::Reasoning` | Through the profile's `reasoning_fields`. Chat apps get them back unchanged; Anthropic Messages apps get a `thinking` block and Responses apps a reasoning item ([reasoning](reasoning.md)). |
| `citations`, `system_fingerprint`, `service_tier` | extras | Left out towards other dialects. |
| `max_completion_tokens` (request) | `sampling.max_output_tokens` | SpaceX applies it only to visible output, not to reasoning tokens (Chat Completions reference; `responses/recorded-max-completion-tokens-reasoning`: 20 asked, 18 visible and 271 reasoning tokens). Usage counts both, so the output can exceed the limit; the gateway reserves the model's own output limit for a SpaceX reasoning model before Grok 5 (`reasoning_beyond_output_limit` in `PROVIDERS`) under hard budgets and token rates ([limits and budgets](../../console/limits-and-budgets.md)). |
| `usage.num_sources_used`, `cost_in_usd_ticks`, `prompt_tokens_details.text_tokens` and `image_tokens` | `raw` usage | The token counts are typed as above. SpaceX leaves reasoning out of `completion_tokens` and counts it in `total_tokens`, so the output is `completion_tokens` plus `reasoning_tokens`. |
| `{"error": "<message>"}`, with `"code": "invalid-argument"` on a 400 | `KppError` | The string is the message, and apps get it in the OpenAI error shape with SpaceX's status. A wrong key is a 400 whose message starts with `Incorrect API key provided`; SpaceX's `refused_key_messages` names it, so the gateway reports a refused key. |
| `presence_penalty` for a reasoning model, `reasoning_effort` for a model without reasoning | | SpaceX answers 400, which reaches the app as its error. The gateway leaves out an effort for a model the catalogue lists without reasoning ([models without effort levels](reasoning.md#models-without-effort-levels)). |
| `search_parameters` (request) | extras | SpaceX answers 410 because live search is deprecated; the app gets the 410. |
| extra model fields (`aliases`, prices in USD cents per 100 million tokens, `capabilities.reasoning_effort`, image `pricing`) | model extras | |

## Moonshot

Sources: Moonshot's [Chat Completions](https://platform.kimi.ai/docs/api/chat), [model parameter](https://platform.kimi.ai/docs/api/models-overview), [thinking](https://platform.kimi.ai/docs/guide/use-thinking-models), [Partial Mode](https://platform.kimi.ai/docs/guide/use-partial-mode-feature-of-kimi-api) and [error](https://platform.kimi.ai/docs/api/errors) pages, read 2026-10-30, and the live recordings in `fixtures/openai_chat/providers/moonshotai/`, made with `kimi-k2.6` and `kimi-k3`.

| Moonshot field | KPP | Notes |
|---|---|---|
| `message.reasoning_content`, `delta.reasoning_content` | `Block::Reasoning` | Through the profile's `reasoning_fields`, as for DeepSeek. With thinking off, Moonshot sends `reasoning_content: ""`, which stays an extra. Thinking that an app in another format sends back reaches Moonshot as `reasoning_content` on the assistant turn, as Moonshot asks for its thinking models. |
| `thinking: {type}` (request) | extras | `kimi-k2.6`'s switch; `kimi-k2.7-code` takes only `enabled` (400 otherwise). Sent as written by Chat apps, refused when the request goes to another dialect, like other Chat-only fields. |
| `reasoning_effort` | `reasoning.effort` | The K3 models document `low`, `high` and `max`, as does KPMR, so Kaeso refuses other levels before sending. Moonshot itself also answers `none`, turning their thinking off (`responses/recorded-reasoning-effort-none`). `kimi-k2.6` turns thinking off at `none`; `kimi-k2.7-code` always thinks and answers `none` with 400. |
| `temperature`, `top_p`, `n`, `frequency_penalty`, `presence_penalty` | `sampling` | Each model takes one value only: `temperature` 1 (0.6 for `kimi-k2.6` with thinking off), `top_p` 0.95, `n` 1, penalties 0. Other values get 400 `invalid temperature: only 1 is allowed for this model` (`errors/recorded-temperature`, `errors/recorded-top-p`). The catalogue marks the models as taking no `temperature`, so Kaeso leaves out one other than 1 and names it in `kaeso-left-out`; other values reach Moonshot as sent. |
| `max_tokens`, `max_completion_tokens` | `max_output_tokens` | Both are honoured (`responses/recorded-max-tokens-honoured`, `responses/recorded-max-completion-tokens-honoured`); thinking counts toward the limit. |
| `partial: true` on the last assistant message | message extras | Partial Mode: the reply continues the message and leaves the prefill out. `partial_prefill()` adds it for apps in other formats; without it Moonshot answers anew and repeats the prefill (`responses/recorded-prefill-without-partial`). |
| the `developer` role | `Role::System` | Refused with 400; `system_role()` sends `system`. |
| `usage.cached_tokens` beside `usage.prompt_tokens_details.cached_tokens`, and `prompt_tokens_details.cache_write_tokens` | `Usage` | The cached count is read from `prompt_tokens_details`; the top-level copy stays in the raw usage. |
| `logprobs`, `top_logprobs`, `stop`, `seed`, `response_format`, `tool_choice`, `prediction`, `user`, `safety_identifier`, `prompt_cache_key`, `name` on messages | sent | Moonshot takes them. It answers `tool_choice: "required"` with 400 while a model thinks (`errors/recorded-tool-choice-required-thinking`). |
| `logit_bias`, `functions`, an assistant `refusal` part | sent | Moonshot answers 400, which reaches the app in its own format (`errors/recorded-logit-bias-refused`). |
| `audio`, `metadata`, `modalities`, `parallel_tool_calls`, `service_tier`, `store`, `verbosity`, `web_search_options` | refused | Moonshot answers 200 and ignores them; the profile refuses them before sending. `parallel_tool_calls: true` is left out instead ([provider profiles](openai-chat-providers.md#provider-profiles)). |
| errors in OpenAI's envelope with Moonshot's `type`, such as `invalid_authentication_error`, `resource_not_found_error` or `rate_limit_reached_error` | `KppError` | The kind follows the status; `exceeded_current_quota_error` (429 for an empty balance) is a billing refusal and `engine_overloaded_error` (429) an overload, from Moonshot's error page (`errors/exceeded-current-quota`, `errors/engine-overloaded`). The rate limit message names the account's organization and key id (`ak-…`); the gateway takes both out of every provider error message. |
| `GET /v1/models`: OpenAI's list with `owned_by: "moonshot"`, and `context_length`, `supports_reasoning`, `reasoning`, `modalities` and other fields per model | `ModelList`, extras | A wrong key gets 401, so a model check spots it. |

## Perplexity

Sources: Perplexity's [OpenAPI document](https://docs.perplexity.ai/openapi.json) (`POST /v1/sonar`), its [migration guide](https://docs.perplexity.ai/docs/agent-api/migrate-from-sonar/how-to.md) and [rate limits](https://docs.perplexity.ai/docs/admin/rate-limits-usage-tiers.md) pages, and the types of its [Python SDK](https://github.com/perplexityai/perplexity-py) at commit `1a79c5d`, read 2026-11-12. No key was available, so the fixtures in `fixtures/openai_chat/providers/perplexity/` are built from these sources, not recorded. Perplexity ended support for Sonar chat completions on 2026-09-27; it still answers them, through its Agent API.

| Perplexity field | KPP | Notes |
|---|---|---|
| `POST /v1/sonar` | `ChatProfile::at_path` | Perplexity has no `/v1/chat/completions`. |
| `search_mode`, `search_domain_filter`, `search_language_filter`, `search_recency_filter`, the date filters, `return_images`, `return_related_questions`, `enable_search_classifier`, `disable_search`, `language_preference`, `web_search_options` | extras | Sent as written for Chat apps; `Unsupported` from other formats, which have no such fields. |
| `citations`, `search_results`, `images`, `related_questions` | extras | Returned as sent to Chat apps; left out towards other dialects, whose apps get the text with its `[1]` markers. |
| `usage.cost`, `citation_tokens`, `num_search_queries`, `search_context_size` | `raw` usage | Kaeso records costs at the catalogue's token prices; `cost.request_cost`, the fee for the searches, isn't in them. |
| `delta` beside `message` in a reply's choice | extras | Round-trips for Chat apps. |
| stream chunks with the `delta`, the message so far, the citations, a running `usage`, `status` and `type`, and no `[DONE]` | events, `Usage` | The text comes from `delta`; the last usage counts. `stream_mode: "concise"` is refused. |
| 429 `{"error": {"type": "request_rate_limit_exceeded", "code": 429}}` with `Retry-After` | `KppError` of kind `RateLimited` | `token_rate_limit_exceeded` names the window, `TPM` or `TPH`. |
| 422 `{"detail": [{"loc", "msg", "type"}]}` | `KppError` of kind `InvalidRequest` | The first entry gives the message and the field. |
| `GET /v1/models` | `ModelList` | Lists the Agent API's models, such as `perplexity/sonar` and `anthropic/claude-opus-5`, not the ids `/v1/sonar` takes, so the provider's listing is partial. |

## Cohere

Sources: Cohere's [Compatibility API](https://docs.cohere.com/docs/compatibility-api) page, read 2026-10-30, and the live recordings in `fixtures/openai_chat/providers/cohere/`, made with `command-a-03-2025`, `command-a-reasoning-08-2025` and `command-a-vision-07-2025`. Kaeso's base URL is `https://api.cohere.ai/compatibility`, which takes `Authorization: Bearer`.

| Cohere field | KPP | Notes |
|---|---|---|
| `developer` messages, `max_completion_tokens`, `seed`, `tool_choice` (`auto`, `none`, `required`, a named function), strict tools, `response_format` with a JSON schema, `image_url` parts on vision models | as OpenAI's | Recorded in `responses/`. A `developer` message works as a `system` message. |
| `message.reasoning_content`, `delta.reasoning_content` | `Block::Reasoning` | Through the profile's `reasoning_fields`; `completion_tokens_details.reasoning_tokens` counts it. |
| `reasoning_effort` | `reasoning.effort` | Only `none` and `high`; the catalogue gives Cohere's reasoning models these two levels, so Kaeso refuses or maps the others before sending. Cohere answers `medium` and `low` with 422 (`errors/recorded-reasoning-effort-medium`). |
| fields Cohere doesn't declare | — | Cohere answers 200 and ignores them, so the profile refuses the ones an app relies on, such as `functions` and `web_search_options`. |
| `usage`, with the zero `audio_tokens` and prediction token details | `Usage`, `raw` usage | A stream sends usage only with `stream_options.include_usage`, which the gateway sets, in a last chunk with `choices: []` (`streams/recorded-stream`; `streams/recorded-stream-no-options` has none). |
| errors: `{"id", "message"}`, sometimes with `error_type` | `KppError` | No OpenAI `error` object. The kind follows the status: 401 for a wrong key, 404 for an unknown model, 400 and 422 for a request Cohere refuses. Apps get an OpenAI error with Cohere's message, ``The provider returned an error (HTTP 404): model '…' not found, …``; `openai_chat::tests::cohere_error_bodies_reach_apps_with_cohere_message_and_status` checks every recorded body instead of the round trip. Some values are refused only by Cohere, after sending: `frequency_penalty` together with `presence_penalty`, `logprobs` on most models, `max_tokens` above the model's output limit, images to a model without vision, and `file` and `input_audio` parts. |
| `GET /v1/models`, `GET /v1/models/{model}` | `ModelList`, `ModelInfo` | OpenAI's shape with `owned_by: "cohere"`; both refuse a wrong key with 401 (`errors/list-invalid-api-key`). |

Cohere's own Chat API fields (`documents`, `citation_options`, `connectors`) and rerank aren't reachable through the Compatibility API. While recording, Cohere sometimes streamed tokens that didn't answer the prompt and once answered 422 `NO_VALID_RESPONSE_GENERATED` (`errors/recorded-no-valid-response`); both passed on the next try.

## QwenCloud

Sources: the [OpenAI compatibility](https://www.alibabacloud.com/help/en/model-studio/compatibility-of-openai-with-dashscope), [deep thinking](https://www.alibabacloud.com/help/en/model-studio/deep-thinking) and [API key](https://www.alibabacloud.com/help/en/model-studio/get-api-key) pages of Alibaba Cloud Model Studio, now QwenCloud, read 2026-10-30, and the live recordings in `fixtures/openai_chat/providers/alibaba/`, made in the international (Singapore) region with `qwen3.7-flash`, `qwen3.8-flash`, `qwen-flash` and `qwen3-vl-plus`. Kaeso's base URL is QwenCloud's `https://ap-southeast-1.maas.qwencloudapi.com/compatible-mode`, which takes `Authorization: Bearer`. The recordings were made at Model Studio's `https://dashscope-intl.aliyuncs.com/compatible-mode`, which serves the same API with the same keys.

| QwenCloud field | KPP | Notes |
|---|---|---|
| `max_completion_tokens`, `seed`, `stop`, both penalties, `logprobs`, `tool_choice` (`auto`, `none`, `required`, a named function), `parallel_tool_calls`, `response_format` with a JSON schema, legacy `functions`, an assistant prefill, `image_url` parts on vision models | as OpenAI's | Recorded in `responses/`. A named `tool_choice` is answered with `finish_reason: "tool_calls"`; `tool_choice` `allowed_tools` gets 400 (`errors/recorded-allowed-tools`). |
| `enable_thinking`, `thinking_budget` (request) | `reasoning.mode`, `reasoning.budget_tokens` | Through the profile's `thinking_switch`. QwenCloud refuses a budget of 0 or above 131072, a budget not below `max_completion_tokens`, and `thinking_budget` on `kimi-k3` with 400 (`errors/recorded-thinking-budget-*`), and `enable_thinking: false` on models that only think (`errors/recorded-thinking-only-model-off`). |
| `reasoning_effort` | `reasoning.effort` | Sent with `enable_thinking: true` to models whose catalogue entry lists effort levels, such as `qwen3.8-max` and `kimi-k3`; for the others, the gateway leaves the effort out ([models without effort levels](reasoning.md#models-without-effort-levels)). QwenCloud checks the value itself (`errors/recorded-reasoning-effort-max`). |
| `message.reasoning_content`, `delta.reasoning_content` | `Block::Reasoning` | Through the profile's `reasoning_fields`. Thinking chunks carry `content: ""` beside it, which opens no text block. Thinking that an app sends back reaches QwenCloud as `reasoning_content` on the assistant turn, which it accepts (`responses/recorded-reasoning-sent-back`). |
| `max_tokens` | `max_output_tokens` | Limits only the answer: `max_tokens: 50` with thinking gave 453 completion tokens (`responses/recorded-max-tokens-beyond-reasoning`), while `max_completion_tokens` limits both (`responses/recorded-max-completion-tokens-thinking`). Kaeso sends `max_completion_tokens` unless a Chat app wrote `max_tokens`, and counts on the model's output limit for thinking models when it reserves spend. |
| `usage.prompt_tokens_details.text_tokens`, `image_tokens`, `completion_tokens_details.text_tokens` | `raw` usage | QwenCloud's own token details. |
| `system_fingerprint`, top-level `request_id` on errors | extras | Left out towards other dialects. |
| a stream's argument chunks with `id: ""`, then `id: null` | `Delta::ToolCall` | They continue the call that the first chunk opened (`streams/recorded-tools-stream`). |
| fields QwenCloud doesn't declare | — | It answers 200 and ignores them, so the profile refuses the ones an app relies on, such as `logit_bias`, `store` and `web_search_options`. |
| errors in OpenAI's envelope with `code` such as `invalid_api_key`, `model_not_found` or `invalid_parameter_error` | `KppError` | The kind follows the status: 401 for a wrong key, 403 when a free-tier account has used up a model's free quota (`errors/recorded-free-tier-exhausted`), 404 for an unknown model, 400 for the rest, among them a model that only answers streamed requests (`errors/recorded-stream-only-model`). |
| `GET /v1/models`, `GET /v1/models/{model}` | `ModelList`, `ModelInfo` | OpenAI's shape with `owned_by: "system"`, every model in one page with `first_id` `model-id-0`; both refuse a wrong key with 401 (`errors/list-invalid-api-key`). |

QwenCloud also answers OpenAI Responses at `/compatible-mode/v1/responses` and Anthropic Messages at `/apps/anthropic/v1/messages` in this region; only Chat Completions and Embeddings are recorded and listed. A key works only in its own region: the China (Beijing) region is `https://dashscope.aliyuncs.com/compatible-mode`, with its own keys.

## Upstage

Sources: Upstage's [API reference](https://console.upstage.ai/api/chat) and its [reasoning](https://console.upstage.ai/docs/capabilities/generate/reasoning), [structured outputs](https://console.upstage.ai/docs/capabilities/generate/structured-outputs), [tool calling](https://console.upstage.ai/docs/capabilities/generate/tool-calling) and [error codes](https://console.upstage.ai/docs/resources/error-codes) pages, read 2026-11-14. Not tested with a successful call: the replies and the stream in `fixtures/openai_chat/providers/upstage/` are the examples of the reference and the guides, and the error was answered live, without a valid key. Upstage's guides write the base URL as `https://api.upstage.ai/v1`, so Kaeso's base URL is `https://api.upstage.ai`, which takes `Authorization: Bearer`; the older `/v1/solar/…` paths still answer. The Korea region is the host `kr.api.upstage.ai`, with the same paths.

| Upstage field | KPP | Notes |
|---|---|---|
| `message.reasoning`, `delta.reasoning` | `Block::Reasoning` | Through the profile's `reasoning_fields`. Thinking is off unless `reasoning_effort` is `low` to `max`; `none` and `minimal` turn it off. |
| `max_completion_tokens` | `max_tokens` | The reference has only `max_tokens` (`max_tokens()`). |
| the `developer` role | `Role::System` | The reference lists `system`, `user`, `assistant` and `tool`, so `system_role()` sends `system`. |
| an end user's id | left out | The reference has no `user` or `safety_identifier` (`without_end_user()`). |
| `stop`, `seed`, `logprobs`, `logit_bias`, `metadata`, `store` and the other fields the reference leaves out | refused | The docs don't say whether Upstage refuses or drops an undeclared field, so the profile refuses them. |
| `id` as a bare UUID, `system_fingerprint: null`, `logprobs: null`, the `model` of a dated snapshot | round-trip | `responses/greeting-doc`. |
| 401 `invalid_api_key` with `param: ""` | `KppError` | A refused key; a missing key gets the same body (`errors/recorded-invalid-api-key`). |
| `GET /v1/models` | `ModelList` | Needs a key and isn't in the reference, so the listing is partial; there is no `GET /v1/models/{model}` (404 `text/plain`). |

Upstage also serves a stateless Responses API and an Anthropic Messages endpoint, which Kaeso doesn't use: Responses and Anthropic apps reach Upstage through Chat Completions. It has no token count, so Kaeso estimates token counts itself. Its embeddings use OpenAI's form ([OpenAI Embeddings](openai-embeddings.md#upstage)); its document parsing and OCR APIs aren't OpenAI formats.

## StepFun

Sources: StepFun's [Chat Completions reference](https://platform.stepfun.ai/docs/en/api-reference/chat/chat-completion-create), its [reasoning](https://platform.stepfun.ai/docs/en/guides/developer/reasoning), [prompt cache](https://platform.stepfun.ai/docs/en/guides/developer/prompt-cache), [tool call](https://platform.stepfun.ai/docs/en/guides/developer/tool-call) and [video](https://platform.stepfun.ai/docs/en/guides/developer/video-chat) guides and its [error codes](https://platform.stepfun.ai/docs/en/api-reference/error-codes), and the [reference](https://platform.stepfun.com/docs/zh/api-reference/chat/chat-completion-create) and [error codes](https://platform.stepfun.com/docs/zh/api-reference/error-codes) of its China service, read 2026-11-14. No key was available: the replies and the text stream in `fixtures/openai_chat/providers/stepfun-ai/` are the reference's and the guides' examples, the replies and the stream with reasoning are built from the reference, and the key errors were answered live, without a valid key. Kaeso's base URL is `https://api.stepfun.ai` (`https://api.stepfun.com` for the China service), which takes `Authorization: Bearer`.

| StepFun field | KPP | Notes |
|---|---|---|
| `message.reasoning`, `delta.reasoning`, and `reasoning_content` with `reasoning_format: "deepseek-style"` | `Block::Reasoning` | Through the profile's `reasoning_fields`. The China service's reference sends both fields with the same text: the first is read and the other stays an extra (`responses/both-reasoning-fields-schema`). |
| `reasoning_format` (request) | extras | Refused when the request goes to another dialect, like other Chat-only fields. |
| `usage.cached_tokens` beside the counts | `cache_read_tokens` | Read when `prompt_tokens_details.cached_tokens`, which the China service's reference names, is absent (`responses/cached-doc`); `prompt_tokens` includes the cached tokens. |
| `max_completion_tokens`, the `developer` role | `max_tokens`, `Role::System` | The reference has only `max_tokens` and the roles `system`, `user`, `assistant` and `tool` (`max_tokens()`, `system_role()`). |
| `video_url` parts | `Block::Video` | `with_video_url()`. |
| `user`, `safety_identifier`, a Responses app's `prompt_cache_key` | left out | The reference has no end-user or cache-key field, and StepFun caches prompts by itself (`without_end_user()`, `without_cache_key()`). |
| `stream_options` | left out | Every chunk carries the running usage without being asked (`without_stream_options()`, `streams/text-doc`). |
| `presence_penalty`, `seed`, `logprobs`, `logit_bias`, `parallel_tool_calls`, `prompt_cache_key`, `store` and the other fields the reference leaves out | refused | Whether StepFun refuses or drops undeclared fields isn't documented, so the profile refuses them before sending; `parallel_tool_calls: true` only allows parallel calls and is left out, as are a [neutral value](sampling.md#neutral-values) such as `store: false` and `name` on messages ([participant names](openai-chat.md#participant-names)). `tool_choice`, which StepFun's guides send, is sent. |
| `finish_reason: ""` and `role: ""` before the last chunk | none | Read as no value, as for other providers. |
| a tool call with `finish_reason: "stop"` | `StopReason::EndTurn` | Both documented tool-call replies end this way (`responses/tools-doc`). An Anthropic app gets the `tool_use` block with `stop_reason: "tool_use"` ([replies](anthropic-messages.md#replies)). |
| errors as `{"error": {"message", "type"}}` without `code` | `KppError` | The kind follows the status, and StepFun's identifier is in `type`. The China service's 429s `project_credit_limit_exceeded` and `member_project_credit_limit_exceeded` are billing refusals, not rate limits. |
| `GET /v1/models` | `ModelList` | Needs a key and lists chat and speech models alike (`models/list-doc`), so a model check spots a wrong key. |

StepFun's Anthropic Messages endpoint, its Responses API and its token count (`/v1/token/count`) aren't used: every app reaches StepFun through Chat Completions, and Kaeso estimates token counts itself. `input_audio` takes a data URL without `format`, for StepFun's audio chat models, which KPMR doesn't list; its speech, transcription and realtime APIs aren't used either.

## Volcengine Ark

Sources: Ark's [base URL and authentication](https://docs.volcengine.com/docs/zh/ark/base-url-and-authentication.md) page, its [Chat API](https://docs.volcengine.com/docs/zh/ark/chat-api.md) reference (updated 2026-11-12), its [deep thinking](https://docs.volcengine.com/docs/zh/ark/deep-thinking.md) guide, its [model listing](https://docs.volcengine.com/docs/zh/ark/models-api.md) and [error codes](https://docs.volcengine.com/docs/zh/ark/error-codes.md), read 2026-11-14. Not tested with a successful call: the replies, the stream and the listing in `fixtures/openai_chat/providers/volcengine/` are the reference's and the guide's samples, one stream was published in another project's issue, and the key errors were answered live, without a valid key. Kaeso's base URL is `https://ark.cn-beijing.volces.com/api/v3`, with `Authorization: Bearer`.

| Volcengine Ark field | KPP | Notes |
|---|---|---|
| `<base>/chat/completions`, `<base>/models` | the provider's API root | Ark's API sits at `/api/v3`, not `/v1`; the base URL ends there and the root is empty ([API roots](openai-chat-inference-clouds.md#api-roots)). |
| `thinking: {"type": "enabled" \| "disabled"}` | `reasoning` | `thinking_type()`: the models think by default, and `minimal` turns Seed's thinking off but is `low` on DeepSeek V4.1 Flash, so thinking turned off goes as the switch alone. |
| `reasoning_effort` (`none` to `max`) | `reasoning.effort` | Every model that grades thinking takes all seven values and maps them to its own levels. |
| `message.reasoning_content`, `delta.reasoning_content` | `Block::Reasoning` | Through the profile's `reasoning_fields`; assistant messages take it back. |
| `message.encrypted_content`, `delta.encrypted_content` | extras, and an opaque of the reasoning block | `encrypted_reasoning_field`: a Chat app gets and sends it as written; other apps carry it in their reasoning carrier, and Kaeso writes it back on the assistant message, as Ark requires in multi-turn tool calls (`responses/tools-encrypted-content-doc`, `requests/tools-encrypted-content-replay-doc`). |
| `max_completion_tokens`, `max_tokens` | `max_output_tokens` | `max_completion_tokens` counts thinking and answer, up to 65536; `max_tokens` only the answer on most models. Sent as the app wrote them, Kaeso's own limit as `max_completion_tokens`; the provider has `reasoning_beyond_output_limit`. |
| an end user's id | left out | No `user` or `safety_identifier` (`without_end_user()`). |
| `service_tier` (`auto`, `default`, `fast`, `flex`) | extras | Sent as written; OpenAI's `priority` and `scale` are refused (`refusing_values`). |
| `web_search_options` | extras | Doubao Search only; `{}` turns it on. `search_context_size` and `user_location` have no effect and are refused. Replies carry `url_citation` annotations without offsets and `usage.tool_usage.web_search` (`responses/web-search-doc`). |
| `seed`, `n`, `metadata`, `store`, `modalities`, `audio`, `prediction`, `prompt_cache_retention`, `functions`, `function_call` | refused | Not in the schema, and Ark doesn't document whether it refuses undeclared fields. |
| `prompt_cache_key`, `video_url` parts, `logprobs`, `logit_bias`, `parallel_tool_calls` | sent as written | In the schema; reasoning models refuse some of them themselves. |
| ids without `chatcmpl-`, `service_tier` on replies, `usage.prompt_tokens_details.audio_tokens` | extras and raw usage | Round-trip for Chat apps. |
| errors in OpenAI's envelope with Ark's `code` and an HTTP-like `type`, the request id at the end of the message | `KppError` | The kind follows the status: 401 is a refused key (`errors/recorded-*-api-key`). |
| `GET /models` with Ark's `name`, `version`, `domain`, `token_limits`, `modalities` and `features`, no `owned_by` | `ModelList` | Needs a key. It lists base model versions, not the account's endpoints (`ep-…`), so the listing is partial (`models/list-doc`). |

Ark's embeddings serve only `/embeddings/multimodal`, which returns one vector for the whole input, so the provider has no embeddings dialect. Its Responses and Anthropic Messages endpoints aren't used, and there are no token counts. BytePlus ModelArk serves the same API at `https://ark.ap-southeast.bytepluses.com/api/v3`, with its own keys and model ids, through the base URL.
