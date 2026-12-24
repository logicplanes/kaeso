# Fixtures: Hetzner (`hetzner`) on `openai_responses`

Hetzner Inference's Responses API, `POST https://inference.hetzner.com/v1/responses`, with `Authorization: Bearer` and an inference token. Source: https://docs.hetzner.com/ai/inference-api/api-usage/compatibility/, read 2026-12-23.

The `recorded-` files were recorded live on 2026-12-23 with an inference token, their ids and signatures zeroed and their times set to one value.

| File | What it covers | Provenance |
|---|---|---|
| `requests/recorded-reasoning.json`, `responses/recorded-reasoning.json` | a `reasoning` item with `content`, an empty `summary` and no `encrypted_content` | live |
| `requests/recorded-function-call.json`, `responses/recorded-function-call.json` | a function call | live |
| `requests/recorded-reasoning-stream.json`, `streams/recorded-reasoning-stream.sse` | streamed reasoning that uses up `max_output_tokens`, ending in `response.incomplete` | live |
| `errors/recorded-encrypted-reasoning.json` | 400 for a reasoning item with `encrypted_content` | live |
| `errors/recorded-previous-response.json` | 404 for `previous_response_id`: Hetzner stores no responses | live |
