# Fixtures: OrcaRouter (`orcarouter`) on `openai_responses`

`POST https://api.orcarouter.ai/v1/responses`, with `Authorization: Bearer`.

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
| `requests/recorded-free-basic.json`, `responses/recorded-free-basic.json` | a free model over Responses; its usage never carries `cost_usd` | live |
