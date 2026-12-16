# Fixtures: DigitalOcean (`digitalocean`) on `openai_chat`

DigitalOcean Inference's serverless Chat Completions, `POST https://inference.do-ai.run/v1/chat/completions`, with `Authorization: Bearer` and a model access key.

The `-doc` replies are the examples of DigitalOcean's own documentation; the `recorded-` files were recorded live on 2026-12-16 with a model access key, their ids zeroed; the key error was answered live, without a key and with a made-up one.

## Sources (read 2026-12-16)

| Source | Address |
|---|---|
| OpenAPI document (`chat_completion_request.yml`, `completion_usage.yml`, `inference_description.yml`), commit `18ce77514a9f2b66d65d659de2fb78c07e9f8afc` | https://github.com/digitalocean/openapi/tree/18ce77514a9f2b66d65d659de2fb78c07e9f8afc/specification/resources/inference |
| Prompt caching (the usage of Claude, OpenAI and DigitalOcean-hosted models) | https://docs.digitalocean.com/products/inference/how-to/use-prompt-caching/ |
| Reasoning (`reasoning_content`, `reasoning.effort`) | https://docs.digitalocean.com/products/inference/how-to/use-reasoning/ |
| Model access keys (a paused key's `403`) | https://docs.digitalocean.com/products/inference/how-to/manage-model-access-keys/ |

## Files

| File | What it covers | Provenance |
|---|---|---|
| `responses/reasoning-doc.json` | Claude Opus 4.5's reply to a request with `reasoning` in Anthropic's form (`effort` and `max_tokens` together, which a Chat app can't send through Kaeso, so the request isn't kept); `reasoning_content` beside the answer, an empty `id`, no usage | doc (reasoning page) |
| `requests/claude-cache-doc.json`, `responses/claude-cache-doc.json` | a Claude model's usage: `prompt_tokens` 14 beside `cache_read_input_tokens` 1043, `total_tokens` without the cache | doc (prompt caching page's usage; the request and the reply's text written around it) |
| `requests/openai-cache-doc.json`, `responses/openai-cache-doc.json` | an OpenAI model's usage: the 1,200 cache tokens inside `prompt_tokens`, written under `ephemeral_1h_input_tokens` | doc (prompt caching page) |
| `requests/hosted-cache-doc.json`, `responses/hosted-cache-doc.json` | a DigitalOcean-hosted model's usage: `cache_read_input_tokens` and `prompt_tokens_details.cached_tokens` inside `prompt_tokens` | doc (prompt caching page's usage; the reply's text written around it) |
| `requests/claude-cache-stream-doc.json`, `streams/claude-cache-stream-doc.sse` | the same Claude usage streamed with `include_usage`, in a `choices: []` chunk of its own and with `prompt_tokens_details.cached_tokens: 0` beside the top-level counts, as `recorded-stream-include-usage.sse` has them | doc (prompt caching page's usage, in the recorded stream's shape) |
| `requests/greeting-stream-doc.json`, `streams/greeting-stream-doc.sse` | a stream without usage, ending in `data: [DONE]` | doc (the API introduction) |
| `requests/recorded-reasoning-length.json`, `responses/recorded-reasoning-length.json` | `openai-gpt-oss-120b` with `max_completion_tokens: 16`: the reasoning used every token, so `content` is `null` beside `reasoning_content`, `finish_reason: "length"`; the usage's top-level cache fields and `speed: null`, without `prompt_tokens_details` | live |
| `requests/recorded-stream-include-usage.json`, `streams/recorded-stream-include-usage.sse` | `glm-5.3-flash` streamed with `include_usage`: `delta.reasoning_content`, then a `choices: []` chunk with the usage, both cache styles and `reasoning_tokens` | live |
| `errors/recorded-subscription-tier.json` | 403 `this model is not available for your subscription tier`, the answer for a commercial or third-party model above the account's tier, in an OpenAI-style `error` object beside `message` and `status_code` | live |
| `errors/recorded-unknown-model.json` | 404 `model not found`, `type: "not_found_error"` | live |
| `errors/recorded-context-length.json` | 400 `This model's maximum context length is …`, a prompt of 300,004 tokens to `mistral-3-14B` | live |
| `requests/invalid-api-key.json`, `errors/recorded-invalid-api-key.json` | 401 `{"id": "Unauthorized", "message": "Unable to authenticate you" }`, DigitalOcean's own error shape | live, without a key and with a made-up one |
| `errors/rate-limited-doc.json` | 429 `{"id": "too_many_requests", "message"}` | doc (OpenAPI document) |
| `errors/blocked-key-doc.json` | 403 for a key paused at its spend threshold | doc (model access keys page) |

The cross-format snapshots decode every file with the default Chat profile, so they show a Claude model's `prompt_tokens` 14 and no cache; apps get these replies through DigitalOcean's profile, which adds the cache to the prompt (the server tests in `provider_digitalocean.rs` check that).

## Where DigitalOcean differs from OpenAI Chat Completions

| Difference | How KPP carries it | Source |
|---|---|---|
| usage reports cache reads and writes in top-level `cache_read_input_tokens` and `cache_created_input_tokens`, with a 5-minute and 1-hour split in `cache_creation` | `top_level_cache(["anthropic-"])`: cache reads and writes; the split as a cache write breakdown for Claude models | prompt caching page |
| a Claude model's `prompt_tokens` leaves the cache out; every other model's includes it | the cache is added to a Claude model's prompt | prompt caching page |
| reasoning in `message.reasoning_content` and `delta.reasoning_content` | a reasoning block through `reasoning_fields(["reasoning_content"])` | OpenAPI document; reasoning page |
| `user`, no `safety_identifier` | `end_user_as_user()` | OpenAPI document |
| a refused key answers `{"id", "message"}`; other errors an OpenAI-style `error` object beside a top-level `message` and `status_code` | `KppError` of the kind of the status, with the message | OpenAPI document; live |
| a prompt beyond the context window is a 400 `This model's maximum context length is …` | `context_window_messages`: read as a context that's too long | live |
| fields DigitalOcean doesn't know are taken without a word | sent; Kaeso refuses only `dimensions` on embeddings, where it was seen ignored | live |
