# Fixtures: Hetzner (`hetzner`) on `anthropic_messages`

Hetzner Inference's Messages API, `POST https://inference.hetzner.com/v1/messages`, with `Authorization: Bearer` and an inference token; `x-api-key` isn't taken. Source: https://docs.hetzner.com/ai/inference-api/api-usage/anthropic/, read 2026-12-23.

The `recorded-` files were recorded live on 2026-12-23 with an inference token, their ids and signatures zeroed and their times set to one value.

| File | What it covers | Provenance |
|---|---|---|
| `requests/recorded-thinking.json`, `responses/recorded-thinking.json` | a `thinking` block with vLLM's random signature, and a Chat Completions id | live |
| `requests/recorded-tool-use.json`, `responses/recorded-tool-use.json` | a tool call with a `chatcmpl-tool-` id | live |
| `requests/recorded-image.json`, `responses/recorded-image.json` | a base64 image | live |
| `requests/recorded-cache-write.json`, `responses/recorded-cache-write.json`, `requests/recorded-cache-read.json`, `responses/recorded-cache-read.json` | the same request twice: `cache_creation_input_tokens`, then `cache_read_input_tokens`, both beside `input_tokens` | live |
| `requests/recorded-thinking-stream.json`, `streams/recorded-thinking-stream.sse` | streamed thinking that uses up `max_tokens` | live |
| `requests/recorded-tool-use-stream.json`, `streams/recorded-tool-use-stream.sse` | a streamed tool call | live |
| `errors/recorded-context-length.json` | vLLM's context-window message in Anthropic's shape | live |
| `errors/recorded-effort.json`, `errors/recorded-forced-tool.json` | 400s for an effort Qwen4 doesn't have and a forced tool on Bienenelfe | live |
| `errors/recorded-server-tool.json` | 400 for a tool without an `input_schema`, here `web_search_20250305` | live |
| `plain/recorded-refused-token-401.txt` | a refused token, as plain text on this path too | live |
| `errors/recorded-effort-none.json` | a validation error as JSON text inside `error.message` | live |
