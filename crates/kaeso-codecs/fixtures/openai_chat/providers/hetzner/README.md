# Fixtures: Hetzner (`hetzner`) on `openai_chat`

Hetzner Inference's Chat Completions, `POST https://inference.hetzner.com/v1/chat/completions`, with `Authorization: Bearer` and an inference token (`hit_…`).

The `recorded-` files were recorded live on 2026-12-23 with an inference token, their ids and signatures zeroed and their times set to one value. The two `-doc` texts are the ones Hetzner's documentation gives; nobody waited for a rate limit or spent a month's cap to record them.

## Sources (read 2026-12-23)

| Source | Address |
|---|---|
| Compatibility with OpenAI and Anthropic (fields without effect, media, reasoning) | https://docs.hetzner.com/ai/inference-api/api-usage/compatibility/ |
| Error codes (plain text and JSON errors, both 429s) | https://docs.hetzner.com/ai/inference-api/troubleshooting/error-codes/ |
| Limits (output, request size and time, consumption cap) | https://docs.hetzner.com/ai/inference-api/api-usage/limits/ |
| Models and licenses (names, effort levels and their defaults) | https://docs.hetzner.com/ai/inference-api/models/models-and-licences/ |

## Files

| File | What it covers | Provenance |
|---|---|---|
| `requests/recorded-reasoning.json`, `responses/recorded-reasoning.json` | Qwen4 without an effort: `message.reasoning` beside the answer, `reasoning_tokens`, `created_cache_tokens` and vLLM's extra keys | live |
| `requests/recorded-developer.json`, `responses/recorded-developer.json` | a `developer` message and `max_completion_tokens`, neither documented: the message acts and counts as `system` | live |
| `requests/recorded-tool-call.json`, `responses/recorded-tool-call.json` | text and a tool call in one message, `finish_reason: "tool_calls"` | live |
| `requests/recorded-forced-tool.json`, `responses/recorded-forced-tool.json` | a named `tool_choice` on GLM 5.3 Flash: the call comes with `finish_reason: "stop"` | live |
| `requests/recorded-tool-result.json`, `responses/recorded-tool-result.json` | the turn after a tool call, with the earlier reasoning sent back as `reasoning` | live |
| `requests/recorded-json-schema.json`, `responses/recorded-json-schema.json` | a strict JSON schema on Bienenelfe | live |
| `requests/recorded-image.json`, `responses/recorded-image.json` | a PNG as a data URL, `multimodal_tokens.image` in the usage | live |
| `requests/recorded-video.json`, `responses/recorded-video.json` | an MP4 as a `video_url` data URL on Qwen4, `multimodal_tokens.video` | live |
| `requests/recorded-cached.json`, `responses/recorded-cached.json` | the second of two equal requests: 240 of 241 prompt tokens from the cache | live |
| `requests/recorded-reasoning-stream.json`, `streams/recorded-reasoning-stream.sse` | `delta.reasoning`, then text; `usage` in every chunk without `stream_options`, and a last chunk with `choices: []` | live |
| `requests/recorded-tool-call-stream.json`, `streams/recorded-tool-call-stream.sse` | a streamed tool call, its arguments in pieces | live |
| `errors/recorded-context-length.json` | 400 `This model's maximum context length is …` | live |
| `errors/recorded-effort.json` | 400 for an effort Qwen4 doesn't have | live |
| `errors/recorded-image-url.json` | 400 for an image by link | live |
| `errors/recorded-strict-tool.json`, `errors/recorded-forced-tool.json` | 400 for `strict: true` and for `tool_choice: "required"` on Bienenelfe | live |
| `errors/recorded-request-too-large.json` | 413 for a body above 32 MiB | live |
| `plain/recorded-refused-token-401.txt`, `plain/recorded-unknown-model-401.txt` | the two 401s, told apart only by their text | live |
| `plain/recorded-embedding-model-404.txt` | an embeddings model on this path | live |
| `plain/recorded-bad-json-400.txt` | a body cut off in the middle | live |
| `plain/recorded-effort-off-400.txt` | an effort level no model has | live |
| `plain/rate-limited-doc-429.txt`, `plain/consumption-cap-doc-429.txt` | the rate limit and the monthly consumption cap, both 429 with `Retry-After` | doc (error codes page) |
