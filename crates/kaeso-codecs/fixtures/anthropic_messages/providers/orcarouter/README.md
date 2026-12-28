# Fixtures: OrcaRouter (`orcarouter`) on `anthropic_messages`

`POST https://api.orcarouter.ai/v1/messages`, with `Authorization: Bearer`.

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
| `requests/recorded-free-basic.json`, `responses/recorded-free-basic.json` | a free GLM model over Messages, with a `thinking` block | live |
| `requests/recorded-free-tools-stream.json`, `streams/recorded-free-tools-stream.sse` | a streamed tool call | live |
| `requests/doc-cost-usd.json`, `responses/doc-cost-usd.json` | `usage.cost_usd` beside the tokens | doc (per-request cost page's usage; the rest written around it) |
| `requests/doc-cost-usd-stream.json`, `streams/doc-cost-usd-stream.sse` | the same usage in `message_delta` | doc (as above) |
| `errors/recorded-invalid-api-key.json` | 401 for a made-up key, in Anthropic's form | live |
| `errors/recorded-out-of-credits.json` | 402 for a Claude model and an account without credit; the code stands in `type` | live |
