# Fixtures: OrcaRouter (`orcarouter`) on `openai_chat`

`POST https://api.orcarouter.ai/v1/chat/completions`, with `Authorization: Bearer`.

The `recorded-` files were recorded live on 2026-12-28 with a key without credit, so only with free models; ids and request ids are zeroed, reasoning signatures replaced. The `doc-` files are built from OrcaRouter's documentation: no live answer was recorded for them.

## Sources (read 2026-12-28)

| Source | Address |
|---|---|
| Errors | https://docs.orcarouter.ai/operations/errors.md |
| Free models (their limits and refusals) | https://docs.orcarouter.ai/routing/free-models.md |
| Per-request cost (`X-OrcaRouter-Include-Cost`, `usage.cost_usd`) | https://docs.orcarouter.ai/operations/per-request-cost.md |
| Response headers (`X-Orca-Resolved-Model`) | https://docs.orcarouter.ai/routing/response-headers.md |

## Files

| File | What it covers | Provenance |
|---|---|---|
| `requests/recorded-free-basic.json`, `responses/recorded-free-basic.json` | `reasoning_content` beside the answer; `model` names the model at the provider behind OrcaRouter | live |
| `requests/recorded-free-reasoning.json`, `responses/recorded-free-reasoning.json` | `reasoning_effort` on a free DeepSeek model, `reasoning_tokens` | live |
| `requests/recorded-free-image.json`, `responses/recorded-free-image.json` | an image as a data URL | live |
| `requests/recorded-free-stream.json`, `streams/recorded-free-stream.sse` | a stream whose usage comes in the last chunk with a choice | live |
| `requests/recorded-free-tools-stream.json`, `streams/recorded-free-tools-stream.sse` | a streamed tool call | live |
| `requests/doc-cost-usd.json`, `responses/doc-cost-usd.json` | `usage.cost_usd` beside the tokens, as sent for `X-OrcaRouter-Include-Cost: true` | doc (per-request cost page's usage; the rest written around it) |
| `requests/doc-cost-usd-stream.json`, `streams/doc-cost-usd-stream.sse` | the same usage in the `choices: []` chunk of a stream | doc (as above) |
| `errors/recorded-invalid-api-key.json` | 401 for a made-up key | live |
| `errors/recorded-out-of-credits.json` | 402 `insufficient_user_quota`, an account without credit and a paid model | live |
| `errors/recorded-free-router-used-up.json` | 402 `free_quota_exhausted` for `orcarouter/free` | live |
| `errors/recorded-free-prompt-cap.json` | 400 `err_free_prompt_cap`, a prompt a free model doesn't take | live |
| `errors/recorded-unknown-model.json` | 404 for an unknown model | live |
| `errors/doc-no-channel-in-region.json` | 403 for a model that doesn't run in the workspace's region | doc (errors page's code and status; the message written for it) |
| `errors/doc-free-rate-limited.json` | 429 `err_free_rate` with `retry_after_seconds` | doc (free models page) |
